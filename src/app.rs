// SPDX-License-Identifier: AGPL-3.0-only
//! The program that stays beside the clock: one hidden window, one message loop.
use crate::{
    alerts::{Alerts, Stage},
    board::Board,
    forecast,
    known::Devices,
    lang::Lang,
    panel::{self, Action, Notice, Panel},
    phrase::{self, due, Clock, Device, Status},
    settings::{self, Key, Settings, Startup},
    themes::{Theme, THEMES},
    tray::{self, Look, Tray},
    update::{Update, Updater},
    view::{summary, Low, Model},
    wide,
    worker::Worker,
    Handle,
};
use std::{
    fs,
    mem::zeroed,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::*, Threading::CreateMutexW},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const CLASS: &str = if cfg!(feature = "demo") { "Volti.Demo" } else { "Volti.Clock" };
/// The same as in Volti 1.x: the two never run together.
const MUTEX: &str = if cfg!(feature = "demo") { r"Local\Volti.Demo" } else { r"Local\Volti.App" };
const FOLDER: &str = if cfg!(feature = "demo") { "Volti Demo" } else { "Volti" };
/// Where to tell about a device that does not show up.
const MISSING: &str = "https://github.com/TutsGita/Volti/issues/new/choose";
// Messages of the hidden window. The procedure only posts them back to the loop.
const NEWS: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const TRAY_EVENT: u32 = WM_APP + 3;
const OPEN: u32 = WM_APP + 4;
const LOOKS: u32 = WM_APP + 5;
const UPDATE: u32 = WM_APP + 6;
/// Missing in windows-sys: Enter or Space on a tray icon.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
// Timers.
const SCAN: usize = 1;
const TICK: usize = 2;
const NOTICE: usize = 3;
const SEARCHED: usize = 4;

static EXPLORER_BACK: AtomicU32 = AtomicU32::new(0);
/// The taskbar is new and has no icons. Kept apart from the messages, which an open menu loses.
static NEW_TASKBAR: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn hidden_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        TRAY => {
            PostMessageW(h, TRAY_EVENT, w, l);
        }
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
            PostMessageW(h, LOOKS, 0, 0);
        }
        // DBT_DEVNODES_CHANGED: something was plugged in or out. Waits for the drivers.
        WM_DEVICECHANGE => {
            if w == 7 {
                SetTimer(h, SCAN, 750, None);
            }
            return 1;
        }
        // PBT_APMRESUMEAUTOMATIC: the PC woke up.
        WM_POWERBROADCAST => {
            if w == 18 {
                SetTimer(h, SCAN, 3000, None);
            }
            return 1;
        }
        WM_CLOSE => PostQuitMessage(0),
        WM_ENDSESSION if w != 0 => PostQuitMessage(0),
        _ if m != 0 && m == EXPLORER_BACK.load(Relaxed) => {
            NEW_TASKBAR.store(true, Relaxed);
            PostMessageW(h, LOOKS, 0, 0);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

fn folder(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(name)
}

pub fn windows_light(name: &str) -> bool {
    let key = Key(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    key.number(name) == Some(1)
}

fn cursor() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    p
}

/// A full-screen game, video or presentation is on.
fn busy() -> bool {
    let mut state = 0;
    let ok = unsafe { SHQueryUserNotificationState(&mut state) } == 0;
    ok && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

fn open_page(address: &str) {
    let (verb, address) = (wide("open"), wide(address));
    let show = SW_SHOWNORMAL;
    unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), address.as_ptr(), null(), null(), show) };
}

struct App {
    window: HWND,
    exe: String,
    settings: Settings,
    windows_lang: Lang,
    devices: Devices,
    alerts: Alerts,
    board: Arc<Board>,
    worker: Option<Worker>,
    tray: Tray,
    panel: Option<Panel>,
    /// Order of the devices while the window is open: no row moves under the pointer.
    order: Vec<Device>,
    notice: Option<Notice>,
    updater: Updater,
    /// Copy of what the updater last said, for the window.
    update: Update,
    startup: Startup,
    startup_failed: bool,
    searching: bool,
    /// When and where a mouse press closed the panel. If that press was on the tray icon, the
    /// click it announces next must not open the panel again.
    closed_by_press: Option<(Instant, POINT)>,
    /// What changed and was not saved yet. The window may close in the middle of a drag.
    unsaved: Option<Option<Device>>,
}

impl App {
    fn lang(&self) -> Lang {
        self.settings.lang.unwrap_or(self.windows_lang)
    }

    fn clock(&self) -> Clock {
        Clock { now: crate::seconds() / 60, offset: crate::utc_offset(), lang: self.lang() }
    }

    fn theme(&self) -> Theme {
        let accent = Key(r"Software\Microsoft\Windows\DWM").number("AccentColor");
        THEMES[self.settings.theme(windows_light("AppsUseLightTheme"))]
            .with_accent(accent.map(|c| c.swap_bytes() >> 8))
    }

    /// In the order of the screen: the one the window opened with, and then what came later.
    fn status(&self, clock: &Clock) -> Vec<Status> {
        let mut all = self.devices.status(clock.now, clock.lang);
        phrase::order(&mut all, clock);
        let place = |d| self.order.iter().position(|o| *o == d).unwrap_or(usize::MAX);
        all.sort_by_key(|s| place(s.device));
        all
    }

    fn model(&self) -> Model<'_> {
        let clock = self.clock();
        Model {
            settings: &self.settings,
            status: self.status(&clock),
            clock,
            searching: self.searching || !self.board.ready(),
            startup: self.startup,
            startup_failed: self.startup_failed,
            theme: self.theme(),
            update: &self.update,
        }
    }

    /// Takes in what the readers found and brings icons, warnings and window up to date.
    fn update(&mut self) {
        self.devices.update(self.board.all(), &Key(settings::ROOT), crate::seconds());
        self.show_icons();
        self.warn();
        self.redraw();
    }

    fn show_icons(&mut self) {
        if NEW_TASKBAR.swap(false, Relaxed) {
            self.tray.forget();
        }
        let clock = self.clock();
        let light = windows_light("SystemUsesLightTheme");
        let mut all = self.devices.status(clock.now, clock.lang);
        phrase::order(&mut all, &clock);
        let mut looks: Vec<Look> = all
            .iter()
            .filter_map(|s| {
                let known = self.devices.get(s.device).filter(|k| k.in_tray())?;
                Some(Look {
                    icon: known.icon,
                    kind: Some(s.kind),
                    reading: s.last.map(|(reading, _)| reading),
                    number: self.settings.number,
                    color: tray::color(light, s.live, due(s, &clock)),
                    tip: summary(s, &clock),
                })
            })
            .collect();
        if self.settings.lowest {
            looks.truncate(1);
            looks.iter_mut().for_each(|look| look.icon = tray::LOWEST);
        }
        if looks.is_empty() {
            let tips: Vec<String> = all.iter().take(3).map(|s| summary(s, &clock)).collect();
            let tip = if tips.is_empty() { "Volti".into() } else { tips.join("\n") };
            let icon = tray::SYMBOL;
            looks.push(Look { icon, kind: None, reading: None, number: false, color: 0, tip });
        }
        self.tray.show(looks);
    }

    fn warn(&mut self) {
        let live: Vec<_> = self
            .devices
            .iter()
            .filter(|k| k.live)
            .filter_map(|k| Some((k.device, k.last?.0, k.prefs.limit)))
            .collect();
        let busy = busy();
        let notices = self.alerts.update(&live, self.settings.alerts, busy);
        let Some(first) = notices.first().copied() else { return };
        let (clock, lang) = (self.clock(), self.lang());
        let low: Vec<Low> = notices
            .iter()
            .filter_map(|n| {
                let k = self.devices.get(n.device)?;
                Some(Low { kind: k.kind, name: k.name(lang), reading: n.reading })
            })
            .collect();
        let Some(known) = self.devices.get(first.device) else { return };
        let (title, text) = if notices.len() == 1 {
            let when = known.ends.map(|e| forecast::when(e, clock.now, clock.offset));
            let text = match first.stage {
                Stage::Critical => lang.words().charge_now.into(),
                _ => lang.lasts(when),
            };
            (lang.low(&low[0].name, first.reading), text)
        } else {
            let each = low.iter().map(|d| format!("{}: {}", d.name, lang.level(d.reading)));
            (lang.many_low(low.len()), each.collect::<Vec<_>>().join("\n"))
        };
        let near = if self.settings.lowest { tray::LOWEST } else { known.icon };
        if !self.tray.notify(&title, &text, near, (known.kind, first.reading)) {
            for n in &notices {
                self.alerts.not_shown(n.device);
            }
            return;
        }
        if busy && first.stage == Stage::Critical {
            self.notice = Notice::open(&low, &self.theme(), lang);
            unsafe { SetTimer(self.window, NOTICE, 8000, None) };
        }
    }

    fn redraw(&mut self) {
        if let Some(mut p) = self.panel.take() {
            p.render(&self.model());
            self.panel = Some(p);
        }
    }

    fn open(&mut self, keyboard: bool) {
        if let Some(p) = &self.panel {
            unsafe { SetForegroundWindow(p.window) };
            return;
        }
        self.startup = settings::startup(&self.exe);
        self.startup_failed = false;
        if !cfg!(feature = "demo") {
            self.updater.daily(crate::seconds() / 60);
            self.update = self.updater.state();
        }
        self.update();
        self.order.clear();
        self.order = self.status(&self.clock()).iter().map(|s| s.device).collect();
        self.panel = Panel::open(&self.model(), self.tray.place(), keyboard);
    }

    fn scan(&mut self) {
        if let Some(worker) = &self.worker {
            worker.scan();
        }
        self.searching = true;
        unsafe { SetTimer(self.window, SEARCHED, 1500, None) };
        self.redraw();
    }

    /// `None` saves the general settings and `Some` the ones of a device.
    fn save(&mut self, what: Option<Device>) {
        let key = Key(settings::ROOT);
        let saved = match what {
            None => self.settings.save(&key),
            Some(d) => self.devices.get(d).is_none_or(|k| k.save_prefs(&key)),
        };
        self.unsaved = (!saved).then_some(what);
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Close => {
                let held = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } < 0;
                self.closed_by_press = held.then(|| (Instant::now(), cursor()));
                self.panel = None;
                self.order.clear();
                if let Some(what) = self.unsaved.take() {
                    self.save(what);
                }
                return;
            }
            Action::Scan => return self.scan(),
            Action::Limit(d, value, done) => {
                let Some(k) = self.devices.get_mut(d) else { return };
                k.prefs.limit = value;
                if let Some((reading, _)) = k.last.filter(|_| k.live) {
                    self.alerts.seen(d, reading, value);
                }
                if done {
                    self.save(Some(d));
                } else {
                    self.unsaved = Some(Some(d));
                }
            }
            Action::InTray(d, on) => {
                let Some(k) = self.devices.get_mut(d) else { return };
                k.prefs.tray = on;
                self.save(Some(d));
            }
            Action::Name(d, name) => {
                let lang = self.lang();
                let Some(k) = self.devices.get_mut(d) else { return };
                k.prefs.name = if name == k.own_name(lang) { String::new() } else { name };
                self.save(Some(d));
            }
            Action::Startup(on) => {
                self.startup_failed = !settings::set_startup(on, &self.exe);
                self.startup = settings::startup(&self.exe);
            }
            Action::Missing => open_page(MISSING),
            Action::Update => {
                self.updater.press();
                self.update = self.updater.state();
            }
            Action::Refresh => {}
            Action::Alerts(_)
            | Action::Follow
            | Action::Icon(_)
            | Action::Theme(_)
            | Action::Language(_) => {
                let s = &mut self.settings;
                match action {
                    Action::Alerts(on) => s.alerts = on,
                    Action::Follow => s.follow = true,
                    Action::Icon(2) => s.lowest = true,
                    Action::Icon(i) => (s.lowest, s.number) = (false, i == 1),
                    Action::Theme(i) => s.pick_theme(i),
                    Action::Language(lang) => s.lang = lang,
                    _ => {}
                }
                self.save(None);
            }
        }
        self.update();
    }

    fn menu(&mut self, x: i32, y: i32) {
        panel::menu_colors(1);
        let words = self.lang().words();
        unsafe {
            let menu = CreatePopupMenu();
            AppendMenuW(menu, MF_STRING, 1, wide(words.open).as_ptr());
            AppendMenuW(menu, MF_STRING, 2, wide(&format!("{}\tF5", words.search)).as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 3, wide(words.quit).as_ptr());
            SetMenuDefaultItem(menu, 1, 0);
            SetForegroundWindow(self.window);
            let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let chosen = TrackPopupMenu(menu, flags, x, y, 0, self.window, null());
            DestroyMenu(menu);
            // Without this the next menu may not close when clicking outside.
            PostMessageW(self.window, WM_NULL, 0, 0);
            match chosen {
                1 => self.open(false),
                2 => self.scan(),
                3 => PostQuitMessage(0),
                _ => {}
            }
        }
        // Messages that arrived while the menu was open were lost.
        self.update();
    }

    fn message(&mut self, msg: &MSG) {
        match msg.message {
            NEWS => self.update(),
            UPDATE => {
                self.update = self.updater.state();
                if self.update == Update::Started {
                    unsafe { PostQuitMessage(0) };
                }
                self.redraw();
            }
            LOOKS => self.update(),
            OPEN => self.open(false),
            TRAY_EVENT => match msg.lParam as u32 & 0xFFFF {
                NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => {
                    let same_click = self.closed_by_press.take().is_some_and(|(when, p)| {
                        let now = cursor();
                        let still = (now.x - p.x).abs() <= 8 && (now.y - p.y).abs() <= 8;
                        still && when.elapsed() < Duration::from_millis(1500)
                    });
                    if same_click {
                        return;
                    }
                    self.open(msg.lParam as u32 & 0xFFFF == NIN_KEYSELECT);
                }
                WM_CONTEXTMENU => {
                    self.menu(msg.wParam as i16 as i32, (msg.wParam >> 16) as i16 as i32)
                }
                _ => {}
            },
            WM_TIMER => {
                match msg.wParam {
                    TICK => {}
                    id => unsafe {
                        KillTimer(self.window, id);
                    },
                }
                match msg.wParam {
                    SCAN => {
                        if let Some(worker) = &self.worker {
                            worker.scan();
                        }
                    }
                    NOTICE => self.notice = None,
                    SEARCHED => {
                        self.searching = false;
                        self.redraw();
                    }
                    _ => self.update(),
                }
            }
            _ => {}
        }
    }
}

/// The window of a Volti that is already running.
fn running() -> HWND {
    unsafe { FindWindowW(wide(CLASS).as_ptr(), null()) }
}

/// Takes the place of the only Volti. None when another one keeps it.
fn take_place(wait: Duration) -> Option<Handle> {
    let start = Instant::now();
    loop {
        unsafe {
            let mutex = Handle(CreateMutexW(null(), 1, wide(MUTEX).as_ptr()));
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return Some(mutex);
            }
        }
        // Volti 1.x may still be closing, in an update.
        if start.elapsed() >= wait || !running().is_null() {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Closes the Volti that is running and waits for it. Used by the uninstaller.
fn quit() {
    unsafe { PostMessageW(running(), WM_CLOSE, 0, 0) };
    let start = Instant::now();
    while !running().is_null() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn run() {
    let has = |name: &str| std::env::args().any(|a| a == name);
    let background = has("--background");
    if has("--quit") {
        return quit();
    }
    let settings = Settings::load(&Key(settings::ROOT));
    let windows_lang = Lang::of_windows();
    let Some(_place) = take_place(Duration::from_secs(5)) else {
        unsafe {
            let first = running();
            if !background && !first.is_null() {
                let mut process = 0;
                GetWindowThreadProcessId(first, &mut process);
                AllowSetForegroundWindow(process);
                PostMessageW(first, OPEN, 0, 0);
            } else if !background {
                let text = settings.lang.unwrap_or(windows_lang).words().other_version;
                MessageBoxW(
                    null_mut(),
                    wide(text).as_ptr(),
                    wide("Volti").as_ptr(),
                    MB_ICONINFORMATION,
                );
            }
        }
        return;
    };
    unsafe {
        let class = wide(CLASS);
        let mut c: WNDCLASSW = zeroed();
        c.hInstance = GetModuleHandleW(null());
        c.lpfnWndProc = Some(hidden_proc);
        c.lpszClassName = class.as_ptr();
        if RegisterClassW(&c) == 0 || !panel::register() {
            return;
        }
        EXPLORER_BACK.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Relaxed);
        // A normal hidden window: message-only windows do not hear about devices or power.
        let name = wide("Volti");
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            c.hInstance,
            null(),
        );
        if window.is_null() {
            return;
        }
        let (key, now) = (Key(settings::ROOT), crate::seconds() / 60);
        let folder = folder(FOLDER);
        let places = folder.join("devices");
        #[cfg(feature = "demo")]
        crate::demo::write(&places, now);
        let first_time = !places.exists();
        let mut devices = Devices::load(places, &key, now);
        if first_time {
            let old = fs::read_to_string(folder.join("battery-log.json")).unwrap_or_default();
            devices.import(&old, &key);
        }
        let board = Arc::new(Board::new(window, NEWS));
        #[cfg(feature = "demo")]
        crate::demo::start(&board);
        let worker = if cfg!(feature = "demo") { None } else { Worker::start(&board) };
        let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
        let mut app = App {
            window,
            startup: settings::startup(&exe),
            exe,
            settings,
            windows_lang,
            devices,
            alerts: Alerts::default(),
            board,
            worker,
            tray: Tray::new(window, TRAY),
            panel: None,
            order: vec![],
            notice: None,
            updater: Updater::new(window, UPDATE, folder.join("update")),
            update: Update::Unknown,
            startup_failed: false,
            searching: false,
            closed_by_press: None,
            unsaved: None,
        };
        app.update();
        SetTimer(window, TICK, 30_000, None);
        if !background {
            app.open(false);
        }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd == window {
                app.message(&msg);
            } else if let Some(mut p) = app.panel.take() {
                let (used, action) = p.message(&msg, &app.model());
                app.panel = Some(p);
                if let Some(action) = action {
                    app.act(action);
                }
                if used {
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Windows first, then the icons, then the reader threads.
        app.panel = None;
        app.notice = None;
        DestroyWindow(window);
    }
}
