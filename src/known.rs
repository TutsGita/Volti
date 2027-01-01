// SPDX-License-Identifier: AGPL-3.0-only
//! The devices of this PC: what the readers say now joined with what was remembered.
use crate::{
    battery::{Kind, Reading},
    board::{Link, Seen},
    forecast,
    history::{self, Point},
    lang::Lang,
    names,
    phrase::{Device, Status},
    settings::{self, Key, Prefs},
    store::{self, Record},
    tray,
};
use std::path::{Path, PathBuf};

/// A device that left still shows in the window for this long.
const REMEMBER_MINUTES: i64 = 7 * 1440;
/// Controllers have no identity of their own, only the place where they are connected.
const NAMELESS: &str = "xinput:";

pub struct Known {
    pub device: Device,
    pub id: String,
    hash: String,
    pub prefs: Prefs,
    /// Empty until the device tells it.
    model: String,
    pub kind: Kind,
    pub icon: u32,
    link: Link,
    pub last: Option<(Reading, i64)>,
    pub live: bool,
    points: Vec<Point>,
    pub ends: Option<i64>,
    /// The file could not be read: nothing is written over it until it can.
    locked: bool,
}

pub struct Devices {
    list: Vec<Known>,
    folder: PathBuf,
}

impl Devices {
    pub fn load(folder: PathBuf, key: &Key, now: i64) -> Self {
        let mut me = Self { list: vec![], folder };
        for record in store::load_all(&me.folder, now) {
            me.add(record, key, false);
        }
        me
    }

    /// The first time, takes the history of Volti 1.x. Reads only.
    pub fn import(&mut self, old_log: &str, key: &Key) {
        for (id, points) in history::from_old_log(old_log) {
            if id.starts_with(NAMELESS) || self.list.iter().any(|k| k.id == id) {
                continue;
            }
            let (name, kind) = match id.as_str() {
                "mouse" => ("DELUX M800 Mini", Kind::Mouse),
                "headset" => ("JBL Quantum 650", Kind::Headset),
                _ => ("", Kind::Other),
            };
            self.add(Record { id, name: name.into(), kind, icon: 0, points }, key, false);
            if let Some(k) = self.list.last() {
                let _ = store::save(&store::file(&self.folder, &k.hash), &k.record());
            }
        }
    }

    fn add(&mut self, record: Record, key: &Key, locked: bool) -> usize {
        let Record { id, name, kind, icon, points } = record;
        let taken = |icon: u32| self.list.iter().any(|k| k.icon == icon);
        let slot = id.strip_prefix(NAMELESS).and_then(|n| n.parse::<u32>().ok());
        let icon = match slot {
            Some(slot) => 1000 + slot,
            None if icon >= tray::FIRST && !taken(icon) => icon,
            None => (tray::FIRST..).find(|i| !taken(*i)).unwrap_or(tray::FIRST),
        };
        let hash = settings::hash(id.as_bytes());
        self.list.push(Known {
            device: Device(self.list.len() as u16),
            prefs: Prefs::load(key, &id, &hash),
            id,
            hash,
            model: name,
            kind,
            icon,
            link: Link::Absent,
            last: points.last().map(|p| (Reading::Percent(p.level), p.minute as i64)),
            live: false,
            points,
            ends: None,
            locked,
        });
        self.list.len() - 1
    }

    /// Takes in what the readers found. `now` in Unix seconds.
    pub fn update(&mut self, board: Vec<Seen>, key: &Key, now: i64) {
        for k in &mut self.list {
            if !board.iter().any(|s| s.id == k.id) {
                (k.link, k.live) = (Link::Absent, false);
            }
        }
        for seen in board {
            let i = match self.list.iter().position(|k| k.id == seen.id) {
                Some(i) => i,
                None => {
                    // Forgotten files are not loaded at the start, and a locked one may be there.
                    let path = store::file(&self.folder, &settings::hash(seen.id.as_bytes()));
                    let saved = store::load(&path);
                    let locked = saved.is_err();
                    let record = saved.ok().flatten().filter(|r| r.id == seen.id);
                    let new = Record {
                        id: seen.id.clone(),
                        name: String::new(),
                        kind: seen.kind,
                        icon: 0,
                        points: vec![],
                    };
                    self.add(record.unwrap_or(new), key, locked)
                }
            };
            let folder = &self.folder;
            self.list[i].update(seen, folder, now);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Known> {
        self.list.iter()
    }
    pub fn get(&self, d: Device) -> Option<&Known> {
        self.list.get(d.0 as usize)
    }
    pub fn get_mut(&mut self, d: Device) -> Option<&mut Known> {
        self.list.get_mut(d.0 as usize)
    }

    /// Devices for the window, each with a name of its own. `now` in Unix minutes.
    pub fn status(&self, now: i64, lang: Lang) -> Vec<Status> {
        let mut all: Vec<Status> = vec![];
        for k in self.list.iter().filter(|k| self.shows(k, now)) {
            let plain = k.name(lang);
            let mut name = plain.clone();
            let mut n = 1;
            while k.prefs.name.is_empty() && all.iter().any(|s| s.name == name) {
                n += 1;
                name = format!("{plain} {n}");
            }
            all.push(Status {
                device: k.device,
                kind: k.kind,
                name,
                last: k.last,
                live: k.live,
                mute: k.link == Link::Mute,
                limit: k.prefs.limit,
                tray: k.prefs.tray,
                ends: k.ends.filter(|_| k.live),
            });
        }
        all
    }

    fn shows(&self, k: &Known, now: i64) -> bool {
        if k.link != Link::Absent {
            return true;
        }
        let recent = k.last.is_some_and(|(_, at)| now - at <= REMEMBER_MINUTES);
        // The same receiver in another USB port is another device for Windows.
        let moved = |o: &Known| {
            o.link != Link::Absent && o.kind == k.kind && !o.model.is_empty() && o.model == k.model
        };
        recent && !k.model.is_empty() && !k.id.starts_with(NAMELESS) && !self.list.iter().any(moved)
    }
}

impl Known {
    fn record(&self) -> Record {
        Record {
            id: self.id.clone(),
            name: self.model.clone(),
            kind: self.kind,
            icon: self.icon,
            points: self.points.clone(),
        }
    }

    fn update(&mut self, seen: Seen, folder: &Path, now: i64) {
        let path = store::file(folder, &self.hash);
        if self.locked {
            let Ok(saved) = store::load(&path) else { return };
            self.locked = false;
            if let Some(saved) = saved.filter(|r| r.id == self.id) {
                (self.points, self.model, self.kind) = (saved.points, saved.name, saved.kind);
            }
        }
        let mut save = !seen.name.is_empty() && seen.name != self.model && !self.points.is_empty();
        if !seen.name.is_empty() {
            (self.model, self.kind) = (seen.name, seen.kind);
        }
        self.link = seen.link;
        self.live = false;
        if let Some((reading, seconds)) = seen.reading {
            let minute = seconds / 60;
            self.last = Some((reading, minute));
            self.live = seen.link == Link::Answering && now - seconds <= seen.source.fresh();
            if let Some(level) = reading.level() {
                save |= history::record(&mut self.points, minute, level);
                self.ends = forecast::ends_at(&self.points, Point { minute: minute as u32, level });
            }
        }
        if save {
            let _ = store::save(&path, &self.record());
        }
    }

    pub fn save_prefs(&self, key: &Key) -> bool {
        self.prefs.save(key, &self.id, &self.hash)
    }

    /// Name without the one its owner may have given.
    pub fn own_name(&self, lang: Lang) -> String {
        match self.model.as_str() {
            "" => lang.kind(self.kind).into(),
            model => names::short(model),
        }
    }

    pub fn name(&self, lang: Lang) -> String {
        match self.prefs.name.as_str() {
            "" => self.own_name(lang),
            name => name.into(),
        }
    }

    /// It has a level and is connected: it can have an icon beside the clock.
    pub fn in_tray(&self) -> bool {
        self.prefs.tray && self.last.is_some() && !matches!(self.link, Link::Absent | Link::Mute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        battery::{Level, Step},
        board::Source,
        settings::tests::Temp,
    };

    const NOW: i64 = 1_798_580_460;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("volti-known-{}-{name}", std::process::id())))
        }
        fn load(&self, key: &Temp) -> Devices {
            Devices::load(self.0.clone(), &key.key(), NOW / 60)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn seen(id: &str, name: &str, kind: Kind, percent: u8) -> Seen {
        let level = Level { percent, charging: false };
        Seen {
            id: id.into(),
            name: name.into(),
            kind,
            source: Source::Logitech,
            link: Link::Answering,
            reading: Some((Reading::Percent(level), NOW)),
        }
    }
    fn names(d: &Devices, now: i64) -> Vec<String> {
        d.status(now / 60, Lang::Pt).into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn remembers_devices_between_two_starts() {
        let (key, folder) = (Temp::new("known-a"), Folder::new("a"));
        let mut d = folder.load(&key);
        assert!(names(&d, NOW).is_empty());
        d.update(vec![seen("a", "Logitech MX Master 3", Kind::Mouse, 40)], &key.key(), NOW);
        assert_eq!(names(&d, NOW), ["MX Master 3"]);
        let icon = d.iter().next().unwrap().icon;

        let d = folder.load(&key);
        let s = &d.status(NOW / 60, Lang::Pt)[0];
        assert_eq!((s.name.as_str(), s.live, s.kind), ("MX Master 3", false, Kind::Mouse));
        assert_eq!(s.last.unwrap().0.percent(), 40);
        assert_eq!(d.iter().next().unwrap().icon, icon);
        assert!(!d.iter().next().unwrap().in_tray(), "it is not connected");
        assert!(names(&d, NOW + 8 * 86400).is_empty(), "a week later it is gone from the window");
    }

    #[test]
    fn two_equal_devices_have_different_names() {
        let (key, folder) = (Temp::new("known-b"), Folder::new("b"));
        let mut d = folder.load(&key);
        let board = vec![
            seen("a", "Logitech MX Master 3", Kind::Mouse, 40),
            seen("b", "Logitech MX Master 3", Kind::Mouse, 50),
        ];
        d.update(board, &key.key(), NOW);
        assert_eq!(names(&d, NOW), ["MX Master 3", "MX Master 3 2"]);
        d.get_mut(Device(1)).unwrap().prefs.name = "Trabalho".into();
        assert_eq!(names(&d, NOW), ["MX Master 3", "Trabalho"]);
        let icons: Vec<u32> = d.iter().map(|k| k.icon).collect();
        assert_ne!(icons[0], icons[1]);
    }

    #[test]
    fn the_same_receiver_in_another_port_replaces_the_old_one() {
        let (key, folder) = (Temp::new("known-c"), Folder::new("c"));
        let mut d = folder.load(&key);
        d.update(vec![seen("port1", "Rapoo MT760", Kind::Mouse, 40)], &key.key(), NOW);
        d.update(vec![], &key.key(), NOW);
        assert_eq!(names(&d, NOW), ["MT760"]);
        d.update(vec![seen("port2", "Rapoo MT760", Kind::Mouse, 39)], &key.key(), NOW);
        assert_eq!(names(&d, NOW), ["MT760"]);
        assert!(d.status(NOW / 60, Lang::Pt)[0].live);
    }

    #[test]
    fn old_readings_are_not_current() {
        let (key, folder) = (Temp::new("known-d"), Folder::new("d"));
        let mut d = folder.load(&key);
        let board = vec![seen("a", "MX Master 3", Kind::Mouse, 40)];
        d.update(board.clone(), &key.key(), NOW + 299);
        assert!(d.iter().next().unwrap().live);
        d.update(board, &key.key(), NOW + 301);
        assert!(!d.iter().next().unwrap().live);
    }

    #[test]
    fn controllers_disappear_when_they_leave() {
        let (key, folder) = (Temp::new("known-e"), Folder::new("e"));
        let mut d = folder.load(&key);
        let mut pad = seen("xinput:1", "", Kind::Controller, 0);
        pad.reading = Some((Reading::About(Step::Medium), NOW));
        d.update(vec![pad], &key.key(), NOW);
        assert_eq!(names(&d, NOW), ["Controle"]);
        d.update(vec![], &key.key(), NOW);
        assert!(names(&d, NOW).is_empty());
        assert!(names(&folder.load(&key), NOW).is_empty());
    }

    #[test]
    fn the_history_of_the_first_version_comes_along() {
        let (key, folder) = (Temp::new("known-f"), Folder::new("f"));
        let minute = NOW / 60 - 100;
        let old = format!(
            r#"{{"mouse":"{minute}:57","receiver:X":"{minute}:30","xinput:1":"{minute}:50"}}"#
        );
        let mut d = folder.load(&key);
        d.import(&old, &key.key());
        // Nobody knows the name of the second one until it shows up.
        assert_eq!(names(&d, NOW), ["M800 Mini"]);
        let mut d = folder.load(&key);
        assert_eq!(d.iter().count(), 2);
        d.update(vec![seen("receiver:X", "Logitech G502", Kind::Mouse, 29)], &key.key(), NOW);
        let k = d.iter().find(|k| k.id == "receiver:X").unwrap();
        assert_eq!((k.points.len(), k.name(Lang::Pt).as_str()), (2, "G502"));
    }
}
