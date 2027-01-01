// SPDX-License-Identifier: AGPL-3.0-only
//! What is remembered about each device between two starts: one small text file for each.
use crate::{
    battery::Kind,
    history::{self, Point},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, PartialEq, Debug)]
pub struct Record {
    pub id: String,
    /// Model. Empty until the device tells it.
    pub name: String,
    pub kind: Kind,
    /// Number of its tray icon. Windows remembers by it where the icon was put.
    pub icon: u32,
    pub points: Vec<Point>,
}

/// The name of the file does not tell what the device is.
pub fn file(folder: &Path, hash: &str) -> PathBuf {
    folder.join(format!("{}.txt", &hash[..24.min(hash.len())]))
}

fn encode(r: &Record) -> String {
    let line = |text: &str| text.replace(['\r', '\n'], " ");
    format!(
        "id={}\nname={}\nkind={}\nicon={}\nlevels={}\n",
        line(&r.id),
        line(&r.name),
        r.kind.word(),
        r.icon,
        history::encode(&r.points)
    )
}

fn parse(text: &str) -> Option<Record> {
    let field = |key: &str| {
        text.lines().find_map(|l| l.split_once('=').filter(|(k, _)| *k == key)).map(|(_, v)| v)
    };
    Some(Record {
        id: field("id").filter(|id| !id.is_empty())?.into(),
        name: field("name").unwrap_or_default().into(),
        kind: Kind::from_word(field("kind").unwrap_or_default()),
        icon: field("icon").and_then(|n| n.parse().ok()).unwrap_or(0),
        points: history::parse(field("levels").unwrap_or_default()),
    })
}

/// None when there is no such file, or only a damaged one. An error means that there is a file
/// but it cannot be read now: do not write over it.
pub fn load(path: &Path) -> io::Result<Option<Record>> {
    for path in [path, &path.with_extension("bak")] {
        match fs::read(path) {
            Ok(bytes) => {
                if let Some(record) = parse(&String::from_utf8_lossy(&bytes)) {
                    return Ok(Some(record));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

pub fn save(path: &Path, record: &Record) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // On disk for real before it takes the place of the old one, which stays as a copy.
    let temp = path.with_extension("tmp");
    let mut file = fs::File::create(&temp)?;
    file.write_all(encode(record).as_bytes())?;
    file.sync_all()?;
    drop(file);
    let _ = fs::rename(path, path.with_extension("bak"));
    fs::rename(temp, path)
}

/// Every device in the folder. Those not seen in the last three months are forgotten.
pub fn load_all(folder: &Path, now: i64) -> Vec<Record> {
    let mut names: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().with_extension("txt"))
        .collect();
    names.sort();
    names.dedup();
    let mut all = vec![];
    for path in names {
        let Ok(Some(record)) = load(&path) else { continue };
        let last = record.points.last().map_or(0, |p| p.minute as i64);
        if last < now - history::KEEP_MINUTES {
            for end in ["txt", "bak", "tmp"] {
                let _ = fs::remove_file(path.with_extension(end));
            }
            continue;
        }
        all.push(record);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battery::Level;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("volti-test-{}-{name}", std::process::id())))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn record(id: &str, minutes: &[u32]) -> Record {
        let level = Level { percent: 59, charging: false };
        Record {
            id: id.into(),
            name: "MX Master 3".into(),
            kind: Kind::Mouse,
            icon: 4,
            points: minutes.iter().map(|m| Point { minute: *m, level }).collect(),
        }
    }

    #[test]
    fn round_trip() {
        let t = Temp::new("round");
        let path = file(&t.0, "ABCDEF");
        let r = record(r"receiver:\\?\HID#VID_046D=1", &[29968023, 29976341]);
        assert_eq!(load(&path).unwrap(), None);
        save(&path, &r).unwrap();
        save(&path, &r).unwrap();
        assert_eq!(load(&path).unwrap(), Some(r));
    }

    #[test]
    fn a_name_with_a_line_break_does_not_break_the_file() {
        let mut r = record("a", &[1]);
        r.name = "MX\nid=b".into();
        let back = parse(&encode(&r)).unwrap();
        assert_eq!((back.id.as_str(), back.name.as_str()), ("a", "MX id=b"));
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_copy_and_a_locked_one_is_reported() {
        let t = Temp::new("copy");
        let path = file(&t.0, "ABCDEF");
        let (old, new) = (record("a", &[29968023]), record("a", &[29968023, 29976341]));
        save(&path, &old).unwrap();
        save(&path, &new).unwrap();
        // The power went out: Windows left zeros in the file.
        fs::write(&path, [0u8; 40]).unwrap();
        assert_eq!(load(&path).unwrap(), Some(old.clone()));
        // Or it stopped between the two renames.
        fs::remove_file(&path).unwrap();
        assert_eq!(load(&path).unwrap(), Some(old));
        // Something there that cannot be read is not an empty history.
        fs::create_dir(&path).unwrap();
        assert!(load(&path).is_err());
    }

    #[test]
    fn devices_not_seen_for_months_are_forgotten() {
        let t = Temp::new("all");
        let now = 29_976_341;
        save(&file(&t.0, "A"), &record("recent", &[29_970_000])).unwrap();
        save(&file(&t.0, "B"), &record("old", &[1000])).unwrap();
        save(&file(&t.0, "B"), &record("old", &[1000])).unwrap();
        fs::write(t.0.join("note.txt"), "not ours").unwrap();
        let ids: Vec<String> = load_all(&t.0, now).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["recent"]);
        assert!(!file(&t.0, "B").exists() && !file(&t.0, "B").with_extension("bak").exists());
        assert!(t.0.join("note.txt").exists());
        assert!(load_all(&t.0.join("nothing"), now).is_empty());
    }
}
