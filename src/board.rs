// SPDX-License-Identifier: AGPL-3.0-only
//! The list the readers fill in and the window shows. A change wakes the program.
use crate::battery::{Kind, Reading};
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    Mutex,
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::PostMessageW};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    Answering,
    /// The receiver is there, but the device is off, asleep or has not said anything yet.
    Quiet,
    /// It was found, but nobody knows yet how to read its battery.
    Mute,
    Absent,
}

/// Who found it. Each reader only takes back what it found itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Receiver,
    Logitech,
    HyperX,
    Bluetooth,
    Controller,
    Razer,
}

impl Source {
    /// Seconds a reading stays current without news. A mouse that reports by itself only talks
    /// while it moves.
    pub fn fresh(self) -> i64 {
        match self {
            Self::Receiver => 30 * 60,
            Self::Logitech => 5 * 60,
            _ => 3 * 60,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Seen {
    pub id: String,
    /// Empty while only the kind of device is known.
    pub name: String,
    pub kind: Kind,
    pub source: Source,
    pub link: Link,
    /// With the Unix second it was read.
    pub reading: Option<(Reading, i64)>,
}

/// Puts a device in the list, or brings it up to date. True when there is something new to show.
fn merge(list: &mut Vec<Seen>, new: Seen) -> bool {
    let Some(old) = list.iter_mut().find(|s| s.id == new.id) else {
        list.push(new);
        return true;
    };
    let before = (old.link, old.kind, old.reading.map(|(r, _)| r), old.name.clone());
    if !new.name.is_empty() {
        old.name = new.name;
        old.kind = new.kind;
    }
    old.link = new.link;
    old.reading = new.reading.or(old.reading);
    before != (old.link, old.kind, old.reading.map(|(r, _)| r), old.name.clone())
}

/// Takes the whole result of one reader. What it found before and not now gets the state that
/// `missing` tells.
fn sweep(
    list: &mut Vec<Seen>,
    source: Source,
    found: Vec<Seen>,
    missing: &dyn Fn(&Seen) -> Link,
) -> bool {
    let mut news = false;
    for old in list.iter_mut().filter(|s| s.source == source) {
        if !found.iter().any(|f| f.id == old.id) {
            let link = missing(old);
            news |= old.link != link;
            old.link = link;
        }
    }
    for new in found {
        news |= merge(list, new);
    }
    news
}

pub struct Board {
    list: Mutex<Vec<Seen>>,
    /// One bit for each reader that looked everywhere at least once.
    finished: AtomicU32,
    window: usize,
    message: u32,
}

impl Board {
    /// `message` is posted to `window` whenever there is something new.
    pub fn new(window: HWND, message: u32) -> Self {
        Self {
            list: Mutex::new(vec![]),
            finished: AtomicU32::new(0),
            window: window as usize,
            message,
        }
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<Seen>) -> bool) {
        let news = self.list.lock().is_ok_and(|mut list| edit(&mut list));
        if news {
            self.wake();
        }
    }

    fn wake(&self) {
        unsafe { PostMessageW(self.window as HWND, self.message, 0, 0) };
    }

    pub fn report(&self, seen: Seen) {
        self.change(|list| merge(list, seen));
    }

    pub fn sweep(&self, source: Source, found: Vec<Seen>, missing: &dyn Fn(&Seen) -> Link) {
        self.change(|list| sweep(list, source, found, missing));
    }

    pub fn link(&self, id: &str, link: Link) {
        self.change(|list| {
            let Some(s) = list.iter_mut().find(|s| s.id == id && s.link != link) else {
                return false;
            };
            s.link = link;
            true
        });
    }

    /// It turned out to be something else.
    pub fn remove(&self, id: &str) {
        self.change(|list| {
            let before = list.len();
            list.retain(|s| s.id != id);
            list.len() != before
        });
    }

    pub fn finish(&self, reader: u32) {
        let bit = 1 << reader;
        if self.finished.fetch_or(bit, Relaxed) & bit == 0 {
            self.wake();
        }
    }

    /// Both readers looked everywhere at least once.
    pub fn ready(&self) -> bool {
        self.finished.load(Relaxed) == 3
    }

    pub fn all(&self) -> Vec<Seen> {
        self.list.lock().map(|list| list.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battery::Level;

    fn percent(percent: u8) -> Option<(Reading, i64)> {
        Some((Reading::Percent(Level { percent, charging: false }), 1000))
    }
    fn seen(id: &str, source: Source, reading: Option<(Reading, i64)>) -> Seen {
        let link = if reading.is_some() { Link::Answering } else { Link::Quiet };
        Seen { id: id.into(), name: id.to_uppercase(), kind: Kind::Mouse, source, link, reading }
    }

    #[test]
    fn a_silent_device_keeps_its_last_level() {
        let mut list = vec![];
        assert!(merge(&mut list, seen("a", Source::Receiver, percent(40))));
        assert!(merge(&mut list, seen("a", Source::Receiver, None)));
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].link, list[0].reading), (Link::Quiet, percent(40)));
    }

    #[test]
    fn the_same_level_again_is_not_news() {
        let mut list = vec![seen("a", Source::Receiver, percent(40))];
        let mut again = seen("a", Source::Receiver, percent(40));
        again.reading = again.reading.map(|(r, _)| (r, 2000));
        assert!(!merge(&mut list, again));
        assert_eq!(list[0].reading.unwrap().1, 2000);
        assert!(merge(&mut list, seen("a", Source::Receiver, percent(39))));
    }

    #[test]
    fn an_unknown_name_does_not_erase_a_known_one() {
        let mut list = vec![seen("a", Source::Receiver, percent(40))];
        let mut nameless = seen("a", Source::Receiver, percent(40));
        (nameless.name, nameless.kind) = (String::new(), Kind::Other);
        assert!(!merge(&mut list, nameless));
        assert_eq!((list[0].name.as_str(), list[0].kind), ("A", Kind::Mouse));
    }

    #[test]
    fn a_reader_only_takes_back_what_it_found() {
        let mut list = vec![
            seen("mouse", Source::Receiver, percent(40)),
            seen("fones", Source::Bluetooth, percent(70)),
            seen("teclado", Source::Bluetooth, percent(20)),
        ];
        let found = vec![seen("teclado", Source::Bluetooth, percent(20))];
        assert!(sweep(&mut list, Source::Bluetooth, found.clone(), &|_| Link::Absent));
        assert_eq!(list[0].link, Link::Answering);
        assert_eq!((list[1].link, list[1].reading), (Link::Absent, percent(70)));
        assert_eq!(list[2].link, Link::Answering);
        assert!(!sweep(&mut list, Source::Bluetooth, found, &|_| Link::Absent));
    }
}
