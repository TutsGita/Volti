// SPDX-License-Identifier: AGPL-3.0-only
//! Background thread for receivers that report by themselves, and for the Quantum 650, which is
//! asked once a minute through a port that stays open.
use crate::{
    battery::{Kind, Level, Reading},
    board::{Board, Link, Seen, Source},
    hid::{Hid, Move, Port, Shape},
    pnp,
    reports::{self, Shared, SharedMouse, Sony},
    Handle,
};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, System::Threading::*};

const ASK_EVERY: Duration = Duration::from_secs(60);
const REPLY_WITHIN: Duration = Duration::from_secs(2);
const ASK_AGAIN: Duration = Duration::from_secs(4);
const OPEN_AGAIN: Duration = Duration::from_secs(10);
/// A port that failed this many times in a row is tried once a minute.
const PATIENCE: u32 = 3;
/// Controllers send hundreds of reports a second. One every few seconds is plenty.
const REST: Duration = Duration::from_secs(5);
/// Windows waits for at most 64 things at once.
const MOST: usize = 60;

/// What to open and how to understand it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Talk {
    /// True for the interface of the DELUX receiver.
    Mouse(bool),
    Quantum650,
    Quantum910,
    Rapoo,
    Sony(Sony, &'static str),
}

/// True when the path belongs to a whole vendor and product pair.
fn has(path: &str, id: &str) -> bool {
    path.split_once(id).is_some_and(|(_, rest)| rest.starts_with(['&', '#']))
}

fn talk(path: &str) -> Option<Talk> {
    if path.contains(reports::DELUX) {
        Some(Talk::Mouse(true))
    } else if has(path, reports::SHARED_MOUSE) {
        Some(Talk::Mouse(false))
    } else if path.contains(reports::JBL_650) {
        Some(Talk::Quantum650)
    } else if has(path, reports::JBL_910) {
        Some(Talk::Quantum910)
    } else if has(path, reports::RAPOO) {
        Some(Talk::Rapoo)
    } else {
        reports::sony_model(path).map(|(model, name)| Talk::Sony(model, name))
    }
}

impl Talk {
    /// Some receivers have several interfaces and only one of them talks about the battery.
    fn fits(self, s: Shape) -> bool {
        match self {
            Talk::Mouse(true) | Talk::Quantum650 => true,
            Talk::Mouse(false) => s.page == 0x000A && s.input == 5,
            Talk::Rapoo => (s.page, s.usage, s.input) == (0xFF00, 2, 7),
            Talk::Quantum910 => (s.page, s.usage) == (0xFF13, 1),
            Talk::Sony(..) => (s.page, s.usage) == (1, 5),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Talk::Mouse(_) => "",
            Talk::Quantum650 => "JBL Quantum 650",
            Talk::Quantum910 => "JBL Quantum 910",
            Talk::Rapoo => "Rapoo MT760 Mini",
            Talk::Sony(_, name) => name,
        }
    }
    fn kind(self) -> Kind {
        match self {
            Talk::Mouse(_) | Talk::Rapoo => Kind::Mouse,
            Talk::Quantum650 | Talk::Quantum910 => Kind::Headset,
            Talk::Sony(..) => Kind::Controller,
        }
    }
    /// The two first devices of Volti keep the ids they always had.
    fn id(self, path: &str) -> String {
        match self {
            Talk::Mouse(true) => "mouse".into(),
            Talk::Quantum650 => "headset".into(),
            _ => receiver(path),
        }
    }
    fn seen(self, id: String, level: Option<Level>) -> Seen {
        Seen {
            id,
            name: self.name().into(),
            kind: self.kind(),
            source: Source::Receiver,
            link: if level.is_some() { Link::Answering } else { Link::Quiet },
            reading: level.map(|l| (Reading::Percent(l), crate::seconds())),
        }
    }
}

fn receiver(path: &str) -> String {
    format!("receiver:{path}")
}

/// Whether the receiver behind an id of this reader is still plugged in.
fn plugged(id: &str, paths: &[String]) -> bool {
    match id.strip_prefix("receiver:") {
        Some(path) => paths.iter().any(|p| p == path),
        None => paths.iter().any(|p| talk(p).is_some_and(|t| t.id(p) == id)),
    }
}

/// When to ask the Quantum 650 and how long to wait for it.
struct Ask {
    at: Instant,
    asked: Option<Instant>,
    reply_by: Option<Instant>,
    misses: u32,
}

struct Listener {
    path: String,
    id: String,
    talk: Talk,
    port: Port,
    ask: Option<Ask>,
    pairs: SharedMouse,
    /// A different model is talking through the DELUX receiver.
    other: bool,
    rest_until: Option<Instant>,
}

impl Listener {
    fn new(path: &str, talk: Talk, port: Port) -> Self {
        let ask = Ask { at: Instant::now(), asked: None, reply_by: None, misses: 0 };
        Self {
            path: path.into(),
            id: talk.id(path),
            talk,
            port,
            ask: (talk == Talk::Quantum650).then_some(ask),
            pairs: SharedMouse::default(),
            other: false,
            rest_until: None,
        }
    }

    /// Does what is due and tells when to come back. None when the port went stale.
    fn work(&mut self, board: &Board, stop: HANDLE) -> Option<Option<Instant>> {
        let now = Instant::now();
        if let Some(until) = self.rest_until {
            if now < until {
                return Some(Some(until));
            }
            self.rest_until = None;
            self.port.listen_from_now().then_some(())?;
        }
        let Some(ask) = &mut self.ask else { return Some(None) };
        if ask.reply_by.is_some_and(|t| now >= t) {
            ask.reply_by = None;
            ask.misses += 1;
            if ask.misses == 1 {
                ask.at = now + ASK_AGAIN;
            } else {
                board.link(&self.id, Link::Quiet);
            }
        }
        if now >= ask.at {
            let sent = self.port.hid.send(Move::SetFeature, &reports::JBL_650_REQUEST, 400, stop);
            let now = Instant::now();
            ask.asked = Some(now);
            (ask.reply_by, ask.at) = (Some(now + REPLY_WITHIN), now + ASK_EVERY);
            if !sent && ask.misses > 0 {
                // Twice in a row nothing left the PC: the port went stale, maybe asleep.
                return None;
            }
        }
        Some(Some(ask.reply_by.map_or(ask.at, |t| t.min(ask.at))))
    }

    /// Reads the report that arrived. None when the device is gone.
    fn hear(&mut self, board: &Board) -> Option<()> {
        let report = self.port.take()?;
        let level = match self.talk {
            Talk::Mouse(delux) => {
                if let Some((who, level)) = self.pairs.take(report, delux) {
                    let other = receiver(&self.path);
                    let mut seen = self.talk.seen(self.id.clone(), Some(level));
                    match who {
                        Shared::M800 => {
                            seen.name = "DELUX M800 Mini".into();
                            if std::mem::take(&mut self.other) {
                                board.remove(&other);
                            }
                        }
                        Shared::Model(name) => {
                            seen.name = name.into();
                            if delux && !std::mem::replace(&mut self.other, true) {
                                board.remove(&self.id);
                            }
                            seen.id = other;
                        }
                    }
                    board.report(seen);
                }
                None
            }
            Talk::Quantum650 => reports::jbl_650(report),
            Talk::Quantum910 => reports::jbl_910(report),
            Talk::Rapoo => reports::rapoo(report),
            Talk::Sony(model, _) => reports::sony(model, report),
        };
        if let Some(ask) = &mut self.ask {
            if level.is_some() {
                (ask.reply_by, ask.misses) = (None, 0);
            } else if ask.misses > 1 && !ask.asked.is_some_and(|t| t.elapsed() < ASK_AGAIN) {
                // It said something else after a silence: probably just switched on.
                ask.at = Instant::now();
            }
        }
        if level.is_some() {
            board.report(self.talk.seen(self.id.clone(), level));
        }
        if matches!(self.talk, Talk::Sony(..)) {
            unsafe { ResetEvent(self.port.ready.0) };
            self.rest_until = Some(Instant::now() + REST);
            return Some(());
        }
        self.port.listen().then_some(())
    }

    fn lost(&self, board: &Board, link: Link) {
        board.link(&self.id, link);
        if self.other {
            board.link(&receiver(&self.path), link);
        }
    }
}

/// Opens what was just plugged in. True when something could not be opened now.
fn open(listeners: &mut Vec<Listener>, refused: &mut HashSet<String>, board: &Board) -> bool {
    let paths = pnp::hid_paths();
    refused.retain(|p| paths.contains(p));
    board.sweep(Source::Receiver, vec![], &|s| match plugged(&s.id, &paths) {
        true => s.link,
        false => Link::Absent,
    });
    let is_delux = |p: &&String| talk(p) == Some(Talk::Mouse(true));
    let delux: Vec<u128> =
        paths.iter().filter(is_delux).map(|p| pnp::container_of(p)).filter(|c| *c != 0).collect();
    let mut failed = false;
    for path in &paths {
        let Some(talk) = talk(path) else { continue };
        if refused.contains(path) || listeners.iter().any(|l| l.path == *path) {
            continue;
        }
        // The other interfaces of the DELUX receiver repeat what the first one says.
        if talk == Talk::Mouse(false) && delux.contains(&pnp::container_of(path)) {
            continue;
        }
        let waits = matches!(talk, Talk::Mouse(true) | Talk::Quantum650);
        let mut listener = None;
        if listeners.len() < MOST {
            if let Some(hid) = Hid::open(path, talk == Talk::Quantum650) {
                if !talk.fits(hid.shape) {
                    refused.insert(path.clone());
                    continue;
                }
                listener = Port::new(hid).map(|port| Listener::new(path, talk, port));
            }
        }
        // Just plugged in, or another program holds it.
        failed |= listener.is_none();
        let Some(mut listener) = listener else {
            if waits {
                board.report(talk.seen(talk.id(path), None));
            }
            continue;
        };
        if listeners.iter().any(|l| l.id == listener.id) {
            listener.id = receiver(path);
        }
        if waits {
            // The search ends here: a mouse at rest says nothing for hours.
            board.report(talk.seen(listener.id.clone(), None));
        }
        listeners.push(listener);
    }
    failed
}

pub fn run(board: &Board, stop: Handle, scan: Handle) {
    let mut listeners: Vec<Listener> = vec![];
    let mut refused = HashSet::new();
    let mut open_at = Some(Instant::now());
    let mut failures = 0;
    loop {
        if open_at.is_some_and(|t| Instant::now() >= t) {
            let failed = open(&mut listeners, &mut refused, board);
            failures = if failed { failures + 1 } else { 0 };
            let again = if failures > PATIENCE { ASK_EVERY } else { OPEN_AGAIN };
            open_at = failed.then(|| Instant::now() + again);
            board.finish(0);
        }
        let mut next = open_at;
        listeners.retain_mut(|l| match l.work(board, stop.0) {
            Some(at) => {
                next = [next, at].into_iter().flatten().min();
                true
            }
            None => {
                l.lost(board, Link::Quiet);
                let again = Instant::now() + OPEN_AGAIN;
                open_at = Some(open_at.map_or(again, |t| t.min(again)));
                next = Some(next.map_or(again, |t| t.min(again)));
                false
            }
        });
        let timeout = next.map_or(INFINITE, |t| {
            t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1
        });
        let mut handles = vec![stop.0, scan.0];
        let mut owners = vec![];
        for (i, l) in listeners.iter().enumerate().filter(|(_, l)| l.port.listening()) {
            handles.push(l.port.ready.0);
            owners.push(i);
        }
        let n = handles.len() as u32;
        match unsafe { WaitForMultipleObjects(n, handles.as_ptr(), 0, timeout) } {
            WAIT_OBJECT_0 | WAIT_FAILED => return,
            WAIT_TIMEOUT => {}
            1 => {
                (open_at, failures) = (Some(Instant::now()), 0);
                for ask in listeners.iter_mut().filter_map(|l| l.ask.as_mut()) {
                    ask.at = Instant::now();
                    ask.misses = ask.misses.min(1);
                }
            }
            k => {
                let Some(&i) = owners.get(k as usize - 2) else { continue };
                if listeners[i].hear(board).is_none() {
                    listeners.swap_remove(i).lost(board, Link::Absent);
                    open_at = Some(Instant::now() + Duration::from_secs(1));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_receiver_taken_out_is_noticed() {
        let sony = r"\\?\HID#VID_054C&PID_0CE6&MI_03#7&1#{4D1E}".to_string();
        let delux = r"\\?\HID#VID_1D57&PID_FA60&MI_02&COL03#7&1#{4D1E}".to_string();
        let jbl = r"\\?\HID#VID_0ECB&PID_2125&MI_05&COL04#7&1#{4D1E}".to_string();
        let (pad, other) = (receiver(&sony), receiver(&delux));
        let all = [sony, delux, jbl];
        for id in ["mouse", "headset", &pad, &other] {
            assert!(plugged(id, &all), "{id}");
            assert!(!plugged(id, &[]), "{id}");
        }
        assert!(!plugged("mouse", &all[2..]));
        assert!(!plugged("headset", &all[..2]));
        assert!(!plugged(&pad, &all[1..]));
    }

    #[test]
    fn paths() {
        for (path, expected) in [
            (r"\\?\HID#VID_1D57&PID_FA60&MI_02&COL03#7&1#{4D1E}", Some(Talk::Mouse(true))),
            (r"\\?\HID#VID_1D57&PID_FA60&MI_01&COL02#7&1#{4D1E}", Some(Talk::Mouse(false))),
            (r"\\?\HID#VID_1D57&PID_FA60#7&1#{4D1E}", Some(Talk::Mouse(false))),
            (r"\\?\HID#VID_1D57&PID_FA601#7&1#{4D1E}", None),
            (r"\\?\HID#VID_0ECB&PID_2125&MI_05&COL04#7&1#{4D1E}", Some(Talk::Quantum650)),
            (r"\\?\HID#VID_0ECB&PID_2125&MI_05&COL01#7&1#{4D1E}", None),
            (r"\\?\HID#VID_0ECB&PID_2088&MI_03#7&1#{4D1E}", Some(Talk::Quantum910)),
            (r"\\?\HID#VID_24AE&PID_1871&MI_01&COL05#7&1#{4D1E}", Some(Talk::Rapoo)),
            (
                r"\\?\HID#VID_054C&PID_0CE6&MI_03#7&1#{4D1E}",
                Some(Talk::Sony(Sony::DualSense, "DualSense")),
            ),
            (r"\\?\HID#VID_046D&PID_C52B&MI_02&COL02#7&1#{4D1E}", None),
        ] {
            assert_eq!(talk(path), expected, "{path}");
        }
    }

    #[test]
    fn only_the_interface_that_tells_the_battery() {
        let shape = |page, usage, input| Shape { page, usage, input, output: 0, feature: 0 };
        assert!(Talk::Mouse(false).fits(shape(0x000A, 1, 5)));
        assert!(!Talk::Mouse(false).fits(shape(0x0001, 2, 5)));
        assert!(!Talk::Mouse(false).fits(shape(0x000A, 1, 8)));
        assert!(Talk::Rapoo.fits(shape(0xFF00, 2, 7)));
        assert!(!Talk::Rapoo.fits(shape(0xFF00, 1, 7)));
        assert!(Talk::Quantum910.fits(shape(0xFF13, 1, 64)));
        assert!(!Talk::Quantum910.fits(shape(0xFF13, 2, 64)));
        assert!(Talk::Sony(Sony::DualSense, "").fits(shape(1, 5, 64)));
        assert!(!Talk::Sony(Sony::DualSense, "").fits(shape(1, 2, 64)));
    }

    #[test]
    fn first_devices_keep_their_old_ids() {
        assert_eq!(Talk::Mouse(true).id("X"), "mouse");
        assert_eq!(Talk::Quantum650.id("X"), "headset");
        assert_eq!(Talk::Rapoo.id("X"), "receiver:X");
    }
}
