// SPDX-License-Identifier: AGPL-3.0-only
//! Newer versions of Volti. The latest release on GitHub is the only thing Volti looks for on the
//! internet, and nothing is installed without a click and a matching SHA-256.
use crate::{
    json::Json,
    settings::{self, Key},
    wide,
};
use std::{
    fs,
    io::{Read, Write},
    mem::{transmute, zeroed},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::{Arc, Mutex, PoisonError},
};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HWND},
    Networking::WinHttp::*,
    Storage::FileSystem::FILE_SHARE_READ,
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    UI::WindowsAndMessaging::PostMessageW,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/TutsGita/Volti/releases/latest";
const DOWNLOADS: &str = "https://github.com/TutsGita/Volti/releases/download/";
const SUMS: &str = "SHA256SUMS.txt";
/// Where the installer registers Volti, the same place since the first version.
const INSTALLED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{C09F5E69-BD13-420C-AAB7-79630B2658CF}_is1";
/// Value with the minute of the last search.
const SEARCHED: &str = "UpdateSearched";
const DAY: i64 = 1440;

#[derive(Clone, PartialEq, Debug)]
pub enum Update {
    /// Nobody looked yet.
    Unknown,
    Checking,
    Latest,
    /// This version can be installed.
    Ready(String),
    Downloading,
    Failed,
    /// The installer is running: Volti has to leave.
    Started,
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|n| {
        let plain = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        n.parse::<u32>().ok().filter(|_| plain)
    });
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

fn setup(version: &str) -> String {
    format!("Volti-{version}-Setup.exe")
}

/// Version in the answer of GitHub, when it is newer and has an installer.
fn newer(answer: &str, current: &str) -> Option<String> {
    let release = Json::parse(answer)?;
    let [a, b, c] = numbers(release.get("tag_name")?.text()?.strip_prefix('v')?)?;
    if [a, b, c] <= numbers(current)? {
        return None;
    }
    let version = format!("{a}.{b}.{c}");
    let url = format!("{DOWNLOADS}v{version}/{}", setup(&version));
    let assets = release.get("assets")?.list();
    let listed =
        |asset: &Json| asset.get("browser_download_url").and_then(Json::text) == Some(&url);
    assets.iter().any(listed).then_some(version)
}

/// Line of `file` in the list of SHA-256, in capitals.
fn expected(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.trim().split_once([' ', '\t'])?;
        let name = name.trim_start();
        let right = name.strip_prefix('*').unwrap_or(name) == file
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit());
        right.then(|| hash.to_ascii_uppercase())
    })
}

/// A day went by since the last search. A clock that went back does not stop the searches.
fn is_time(last: Option<i64>, now: i64) -> bool {
    last.is_none_or(|last| !(0..DAY).contains(&(now - last)))
}

/// Nothing is going on and no new version is waiting.
fn idle(state: &Update) -> bool {
    matches!(state, Update::Unknown | Update::Latest | Update::Failed)
}

/// What the installer is told. Volti 1.x says the same.
fn arguments(folder: &str, installed: bool) -> String {
    let silent = "/SILENT /CLOSEAPPLICATIONS /NORESTART /SUPPRESSMSGBOXES /VOLTIUPDATE";
    let portable = if installed { "" } else { " /PORTABLEUPDATE" };
    format!("{silent} /DIR=\"{folder}\"{portable}")
}

/// The installer put this copy here. Otherwise somebody just unpacked it.
fn installed(folder: &str) -> bool {
    let plain = |s: &str| s.trim_end_matches('\\').to_lowercase();
    Key(INSTALLED).text("InstallLocation").is_some_and(|l| plain(&l) == plain(folder))
}

pub struct Updater {
    /// As numbers: the threads only post a message to the window.
    window: isize,
    message: u32,
    state: Arc<Mutex<Update>>,
    /// The installer waits here. Nothing else is kept in this folder.
    folder: PathBuf,
}

impl Updater {
    pub fn new(window: HWND, message: u32, folder: PathBuf) -> Self {
        // What the last update left. It may still be in use, and then the next start takes it.
        if folder.exists() {
            let _ = fs::remove_dir_all(&folder);
        }
        let state = Arc::new(Mutex::new(Update::Unknown));
        Self { window: window as isize, message, state, folder }
    }

    pub fn state(&self) -> Update {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn work(&self, during: Update, work: impl FnOnce() -> Update + Send + 'static) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = during;
        let (state, window, message) = (self.state.clone(), self.window, self.message);
        std::thread::spawn(move || {
            let after = work();
            *state.lock().unwrap_or_else(PoisonError::into_inner) = after;
            unsafe { PostMessageW(window as HWND, message, 0, 0) };
        });
    }

    /// Once a day, when the window opens. `now` in Unix minutes.
    pub fn daily(&self, now: i64) {
        let key = Key(settings::ROOT);
        let last = key.number(SEARCHED).map(|n| n as i64);
        if idle(&self.state()) && is_time(last, now) {
            key.set_number(SEARCHED, now as u32);
            // Nobody asked, so nobody hears about a missing connection.
            self.work(Update::Checking, || search(VERSION).unwrap_or(Update::Unknown));
        }
    }

    /// Somebody pressed the line of the version.
    pub fn press(&self) {
        match self.state() {
            Update::Checking | Update::Downloading | Update::Started => {}
            Update::Ready(version) => {
                let folder = self.folder.clone();
                self.work(Update::Downloading, move || {
                    let here = std::env::current_exe().ok();
                    let here = here.as_deref().and_then(Path::parent);
                    let started = here.and_then(|here| {
                        let (package, _open) = download(&version, &folder)?;
                        let here = here.to_string_lossy();
                        let arguments = arguments(&here, installed(&here));
                        Command::new(package).raw_arg(arguments).spawn().ok()
                    });
                    started.map_or(Update::Failed, |_| Update::Started)
                });
            }
            _ => self.work(Update::Checking, || search(VERSION).unwrap_or(Update::Failed)),
        }
    }
}

fn search(current: &str) -> Option<Update> {
    let http = Http::load()?;
    let answer = String::from_utf8(http.get(LATEST, 2 << 20)?).ok()?;
    Json::parse(&answer)?.get("tag_name")?;
    Some(newer(&answer, current).map_or(Update::Latest, Update::Ready))
}

/// Downloads the installer and checks it. Nobody can change the file while the returned handle is
/// open.
fn download(version: &str, folder: &Path) -> Option<(PathBuf, fs::File)> {
    let http = Http::load()?;
    let (file, place) = (setup(version), format!("{DOWNLOADS}v{version}/"));
    let sums = String::from_utf8(http.get(&format!("{place}{SUMS}"), 64 << 10)?).ok()?;
    let expected = expected(&sums, &file)?;
    let data = http.get(&format!("{place}{file}"), 64 << 20)?;
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder).ok()?;
    let path = folder.join(file);
    fs::File::create(&path).and_then(|mut f| f.write_all(&data)).ok()?;
    // From here on the file can be read and run, but not written.
    let mut open =
        fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path).ok()?;
    let mut saved = Vec::with_capacity(data.len());
    open.read_to_end(&mut saved).ok()?;
    if settings::sha256(&saved)? != expected {
        drop(open);
        let _ = fs::remove_dir_all(folder);
        return None;
    }
    Some((path, open))
}

type Any = *mut core::ffi::c_void;

/// WinHTTP, loaded only while it is used.
struct Http {
    library: Any,
    session: Any,
    connect: unsafe extern "system" fn(Any, *const u16, u16, u32) -> Any,
    request: RequestFn,
    send: unsafe extern "system" fn(Any, *const u16, u32, Any, u32, u32, usize) -> i32,
    receive: unsafe extern "system" fn(Any, Any) -> i32,
    headers: unsafe extern "system" fn(Any, u32, *const u16, Any, *mut u32, *mut u32) -> i32,
    read: unsafe extern "system" fn(Any, Any, u32, *mut u32) -> i32,
    close: unsafe extern "system" fn(Any) -> i32,
}
type RequestFn = unsafe extern "system" fn(
    Any,
    *const u16,
    *const u16,
    *const u16,
    *const u16,
    *const *const u16,
    u32,
) -> Any;
type OpenFn = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> Any;
type TimesFn = unsafe extern "system" fn(Any, i32, i32, i32, i32) -> i32;

/// Closes a handle of WinHTTP.
struct Open<'a>(&'a Http, Any);
impl Drop for Open<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.close)(self.1) };
    }
}

impl Http {
    fn load() -> Option<Self> {
        unsafe {
            let library = LoadLibraryExW(
                wide("winhttp.dll").as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if library.is_null() {
                return None;
            }
            let http = Self::find(library);
            if http.is_none() {
                FreeLibrary(library);
            }
            http
        }
    }

    unsafe fn find(library: Any) -> Option<Self> {
        let find = |name: &core::ffi::CStr| GetProcAddress(library, name.as_ptr().cast());
        let open: OpenFn = transmute(find(c"WinHttpOpen")?);
        let times: TimesFn = transmute(find(c"WinHttpSetTimeouts")?);
        let mut http = Self {
            library,
            session: null_mut(),
            connect: transmute(find(c"WinHttpConnect")?),
            request: transmute(find(c"WinHttpOpenRequest")?),
            send: transmute(find(c"WinHttpSendRequest")?),
            receive: transmute(find(c"WinHttpReceiveResponse")?),
            headers: transmute(find(c"WinHttpQueryHeaders")?),
            read: transmute(find(c"WinHttpReadData")?),
            close: transmute(find(c"WinHttpCloseHandle")?),
        };
        let agent = wide("Volti-Updater");
        let proxy = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
        http.session = open(agent.as_ptr(), proxy, null(), null(), 0);
        if http.session.is_null() {
            std::mem::forget(http);
            return None;
        }
        times(http.session, 10_000, 10_000, 15_000, 15_000);
        Some(http)
    }

    /// Everything at an https address, when it has at most `limit` bytes. Windows checks the
    /// certificate and never follows to an address without https.
    fn get(&self, url: &str, limit: usize) -> Option<Vec<u8>> {
        let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
        let (host, path) = (wide(host), wide(&format!("/{path}")));
        let verb = wide("GET");
        unsafe {
            let connection = (self.connect)(self.session, host.as_ptr(), 443, 0);
            if connection.is_null() {
                return None;
            }
            let connection = Open(self, connection);
            let request = (self.request)(
                connection.1,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            );
            if request.is_null() {
                return None;
            }
            let request = Open(self, request);
            let sent = (self.send)(request.1, null(), 0, null_mut(), 0, 0, 0) != 0
                && (self.receive)(request.1, null_mut()) != 0;
            let (mut status, mut size): (u32, u32) = (0, 4);
            let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
            let to = (&raw mut status).cast();
            let told =
                sent && (self.headers)(request.1, what, null(), to, &mut size, null_mut()) != 0;
            if !told || status != 200 {
                return None;
            }
            let (mut all, mut part): (Vec<u8>, [u8; 16384]) = (vec![], zeroed());
            loop {
                let mut n = 0;
                let to = part.as_mut_ptr().cast();
                if (self.read)(request.1, to, part.len() as u32, &mut n) == 0 {
                    return None;
                }
                if n == 0 {
                    return Some(all);
                }
                all.extend(&part[..n as usize]);
                if all.len() > limit {
                    return None;
                }
            }
        }
    }
}

impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.session);
            FreeLibrary(self.library);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, file: &str) -> String {
        format!(
            r###"{{"tag_name":"{tag}","body":"## Notes\n- One","assets":[{{"browser_download_url":"https://github.com/TutsGita/Volti/releases/download/{tag}/{file}"}}]}}"###
        )
    }

    #[test]
    fn finds_a_newer_version_with_an_installer() {
        let good = answer("v9.1.0", "Volti-9.1.0-Setup.exe");
        assert_eq!(newer(&good, "2.0.0").as_deref(), Some("9.1.0"));
        assert_eq!(newer(&good, "9.1.0"), None, "the same version");
        assert_eq!(newer(&good, "10.0.0"), None, "numbers, not letters");
        assert_eq!(newer(&answer("v9.1.0", "Volti-9.1.0-Other.exe"), "2.0.0"), None);
        for tag in ["v9.1.0-beta", "9.1.0", "v9.1", "v9.1.0.1", "v9.+1.0", "v9..0"] {
            let file = format!("Volti-{}-Setup.exe", tag.trim_start_matches('v'));
            assert_eq!(newer(&answer(tag, &file), "2.0.0"), None, "{tag}");
        }
        let elsewhere = good.replace("github.com/TutsGita", "github.com/Other");
        assert_eq!(newer(&elsewhere, "2.0.0"), None);
        assert_eq!(newer("<html>", "2.0.0"), None);
    }

    #[test]
    fn finds_the_sum_of_the_right_file() {
        let (good, other) = ("ab".repeat(32), "cd".repeat(32));
        let file = "Volti-9.1.0-Setup.exe";
        let find = |text: String| expected(&text, file);
        let sum = Some(good.to_uppercase());
        assert_eq!(find(format!("{other}  other.zip\n{good}  {file}\n")), sum);
        assert_eq!(find(format!("{good} *{file}\r\n")), sum);
        assert_eq!(find(format!("{good}  {file}.sig\n{}  {file}", "zz".repeat(32))), None);
        assert_eq!(find(format!("{}  {file}", &good[2..])), None);
    }

    #[test]
    fn looks_once_a_day() {
        assert!(is_time(None, 1000));
        assert!(!is_time(Some(1000), 1000 + DAY - 1));
        assert!(is_time(Some(1000), 1000 + DAY));
        assert!(is_time(Some(1000), 900), "the clock went back");
    }

    #[test]
    fn a_program_that_stays_open_searches_again() {
        for state in [Update::Unknown, Update::Latest, Update::Failed] {
            assert!(idle(&state), "{state:?}");
        }
        for state in
            [Update::Checking, Update::Ready("3.0.0".into()), Update::Downloading, Update::Started]
        {
            assert!(!idle(&state), "{state:?}");
        }
    }

    #[test]
    fn tells_the_installer_where_to_go() {
        let text = arguments(r"C:\Some folder\Volti", true);
        assert!(text.ends_with(r#"/VOLTIUPDATE /DIR="C:\Some folder\Volti""#), "{text}");
        assert!(arguments("C:\\Volti", false).ends_with(" /PORTABLEUPDATE"));
        assert!(!installed(r"C:\Nobody installs here"));
    }

    /// Uses the internet: `cargo test -- --ignored the_real_release`.
    #[test]
    #[ignore]
    fn the_real_release() {
        let Some(Update::Ready(version)) = search("0.0.1") else { panic!("nothing found") };
        assert_eq!(search("999.0.0"), Some(Update::Latest));
        let folder = std::env::temp_dir().join(format!("volti-update-{}", std::process::id()));
        let (path, open) = download(&version, &folder).expect("download");
        println!("{} with {} bytes", path.display(), open.metadata().unwrap().len());
        assert!(fs::write(&path, b"x").is_err(), "nobody can change it now");
        assert!(Http::load().unwrap().get(LATEST, 10).is_none(), "the limit works");
        assert!(Http::load().unwrap().get("http://api.github.com/", 99999).is_none());
        drop(open);
        fs::remove_dir_all(folder).unwrap();
    }
}
