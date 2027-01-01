// SPDX-License-Identifier: AGPL-3.0-only
//! Background thread that goes around once a minute asking what does not talk by itself:
//! Bluetooth, controllers, Razer, HyperX and Logitech.
use crate::{
    battery::{Kind, Level, Reading},
    bluetooth,
    board::{Board, Link, Seen, Source},
    controller::{self, XInput},
    hid::{Hid, Move},
    hyperx::{self, Model},
    logitech, pnp, razer, Handle,
};
use std::{
    path::PathBuf,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, System::Threading::*};

const ROUND: u32 = 60_000;
/// Logitech devices are asked every other round, to let them sleep.
const LOGITECH_EVERY: Duration = Duration::from_secs(115);
const FIRST_STINGER: &str = "receiver:HYPERX-STINGER-0951-16DA";

fn found(source: Source, id: String, name: &str, kind: Kind, reading: Reading) -> Seen {
    let reading = Some((reading, crate::seconds()));
    Seen { id, name: name.into(), kind, source, link: Link::Answering, reading }
}

/// A device that missed one question is not off yet.
fn silent(s: &Seen, present: bool) -> Link {
    let recent = s.reading.is_some_and(|(_, at)| crate::seconds() - at <= s.source.fresh());
    match present {
        true if recent => s.link,
        true => Link::Quiet,
        false => Link::Absent,
    }
}

/// Waits for the report that `read` understands.
fn answer<T>(hid: &Hid, wait: u64, stop: HANDLE, read: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let limit = Instant::now() + Duration::from_millis(wait);
    let mut report = vec![0; hid.shape.input as usize];
    loop {
        let left = limit.checked_duration_since(Instant::now())?.as_millis() as u32;
        let n = hid.transfer(Move::Read, &mut report, left.max(1), stop)?;
        if let Some(value) = read(&report[..n]) {
            return Some(value);
        }
    }
}

// ---- Logitech ----

fn ask_logitech(path: &str, stop: HANDLE) -> Option<Vec<logitech::Found>> {
    let hid = Hid::open(path, true)?;
    let s = hid.shape;
    let size = logitech::SIZE as u16;
    if (s.page, s.usage, s.input, s.output) != (0xFF00, 2, size, size) {
        return None;
    }
    Some(logitech::query(&mut |request| {
        hid.send(Move::Write, request, 500, stop).then_some(())?;
        answer(&hid, 700, stop, |reply| match logitech::matches(request, reply) {
            logitech::Match::Answer => Some(reply.try_into().ok()),
            logitech::Match::Error => Some(None),
            logitech::Match::Unrelated => None,
        })?
    }))
}

fn logitech_id(path: &str, device: &logitech::Found) -> String {
    let kind = match device.kind {
        Some(kind) => kind.word(),
        None => "device",
    };
    format!("receiver:{path}#hidpp{:02X}-{kind}", device.index).to_uppercase().replacen(
        "RECEIVER:",
        "receiver:",
        1,
    )
}

/// A device almost asleep may not tell its type. It is still the one seen in the same place.
fn settle(mut new: Seen, list: &[Seen]) -> Seen {
    let Some(place) = new.id.strip_suffix("DEVICE") else { return new };
    if let Some(old) = list.iter().find(|s| s.id != new.id && s.id.starts_with(place)) {
        (new.id, new.name, new.kind) = (old.id.clone(), old.name.clone(), old.kind);
    }
    new
}

/// Something else answers now from the place of this device.
fn replaced(id: &str, found: &[String]) -> bool {
    let place = |id: &str| id.rsplit_once('-').map(|(place, _)| place.to_string());
    found.iter().any(|f| f != id && place(f) == place(id))
}

fn logitech(paths: &[String], board: &Board, stop: HANDLE) {
    let mut all = vec![];
    let before = board.all();
    for path in paths.iter().filter(|p| logitech::is_logitech(p)) {
        for device in ask_logitech(path, stop).unwrap_or_default() {
            let kind = device.kind.unwrap_or_else(|| crate::names::kind(&device.name));
            let id = logitech_id(path, &device);
            let reading = Reading::Percent(device.level);
            all.push(settle(found(Source::Logitech, id, &device.name, kind, reading), &before));
        }
    }
    let ids: Vec<String> = all.iter().map(|s| s.id.clone()).collect();
    board.sweep(Source::Logitech, all, &|s| {
        silent(s, paths.iter().any(|p| s.id.contains(p.as_str())) && !replaced(&s.id, &ids))
    });
}

// ---- HyperX ----

fn ask_hyperx(path: &str, model: Model, stop: HANDLE) -> Option<u8> {
    let hid = Hid::open(path, true)?;
    let s = hid.shape;
    if s.page < 0xFF00 {
        return None;
    }
    match model {
        Model::Haste2 => {
            if (s.page, s.usage, s.input, s.output) != (0xFF00, 1, 64, 64) {
                return None;
            }
            let ask = |command, subcommand| {
                hid.send(Move::Write, &[command, subcommand], 400, stop).then_some(())?;
                answer(&hid, 600, stop, |r| hyperx::haste_2(r, command, subcommand))
            };
            // The mouse itself has to be connected to the receiver.
            ask(0x52, 1).filter(|v| *v == 1)?;
            sleep(Duration::from_millis(10));
            ask(0x50, 2).filter(|percent| *percent <= 100)
        }
        Model::Stinger2 => {
            if !(8..=512).contains(&s.input) {
                return None;
            }
            hid.send(Move::Write, &hyperx::STINGER_2_REQUEST, 400, stop).then_some(())?;
            answer(&hid, 600, stop, hyperx::stinger_2)
        }
        Model::Core { strict } => {
            if !(32..=512).contains(&s.feature) {
                return None;
            }
            let read = || {
                sleep(Duration::from_millis(20));
                let mut reply = vec![0; s.feature as usize];
                reply[0] = 0xFF;
                hid.transfer(Move::GetFeature, &mut reply, 400, stop)?;
                Some(reply)
            };
            let send = |request| hid.send(Move::SetFeature, request, 400, stop).then_some(());
            send(&hyperx::CORE_CONNECTION)?;
            read().filter(|reply| reply[11] == 1)?;
            send(&hyperx::CORE_REQUEST)?;
            (0..if strict { 10 } else { 1 })
                .map_while(|_| read())
                .find_map(|reply| hyperx::core(&reply, strict))
        }
    }
}

fn hyperx(paths: &[String], board: &Board, stop: HANDLE) {
    let mut all = vec![];
    for path in paths {
        if hyperx::is_first_stinger(path) {
            all.push(Seen {
                id: FIRST_STINGER.into(),
                name: "HyperX Cloud Stinger".into(),
                kind: Kind::Headset,
                source: Source::HyperX,
                link: Link::Mute,
                reading: None,
            });
        }
        let Some((model, name)) = hyperx::model(path) else { continue };
        let Some(percent) = ask_hyperx(path, model, stop) else { continue };
        let kind = if model == Model::Haste2 { Kind::Mouse } else { Kind::Headset };
        let reading = Reading::Percent(Level { percent, charging: false });
        all.push(found(Source::HyperX, format!("receiver:{path}"), name, kind, reading));
    }
    board.sweep(Source::HyperX, all, &|s| {
        silent(s, paths.iter().any(|p| s.id.ends_with(p.as_str())))
    });
}

// ---- What needs no conversation ----

fn bluetooth_and_controllers(paths: &[String], board: &Board, xinput: &mut XInput) {
    let devices = bluetooth::scan();
    let gamepads = devices.iter().filter(|d| d.kind == Kind::Controller).count();
    let all = devices
        .into_iter()
        .map(|d| {
            let reading = Reading::Percent(Level { percent: d.percent, charging: false });
            found(Source::Bluetooth, d.id, &d.name, d.kind, reading)
        })
        .collect();
    board.sweep(Source::Bluetooth, all, &|_| Link::Absent);

    let mut steps = xinput.scan(paths);
    if controller::repeated(steps.len(), gamepads) {
        steps.clear();
    }
    let all = steps
        .into_iter()
        .map(|(slot, step)| {
            let id = format!("xinput:{slot}");
            found(Source::Controller, id, "", Kind::Controller, Reading::About(step))
        })
        .collect();
    board.sweep(Source::Controller, all, &|_| Link::Absent);
}

fn razer(board: &Board) {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Razer");
    let mut all = vec![];
    if root.is_dir() {
        for d in razer::scan(&root, crate::seconds(), crate::utc_offset()) {
            let kind = crate::names::kind(&d.name);
            all.push(found(Source::Razer, d.id, &d.name, kind, Reading::Percent(d.level)));
        }
    }
    board.sweep(Source::Razer, all, &|_| Link::Absent);
}

pub fn run(board: &Board, stop: Handle, scan: Handle) {
    let mut xinput = XInput::default();
    let mut logitech_at = Instant::now();
    loop {
        let paths = pnp::hid_paths();
        bluetooth_and_controllers(&paths, board, &mut xinput);
        razer(board);
        hyperx(&paths, board, stop.0);
        if Instant::now() >= logitech_at {
            logitech(&paths, board, stop.0);
            logitech_at = Instant::now() + LOGITECH_EVERY;
        }
        board.finish(1);
        match unsafe { WaitForMultipleObjects(2, [stop.0, scan.0].as_ptr(), 0, ROUND) } {
            WAIT_TIMEOUT => {}
            1 => logitech_at = Instant::now(),
            _ => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logitech_ids_are_those_of_the_first_version() {
        let level = Level { percent: 50, charging: false };
        let mut device =
            logitech::Found { index: 2, name: "MX".into(), kind: Some(Kind::Mouse), level };
        let path = r"\\?\HID#VID_046D&PID_C52B";
        assert_eq!(logitech_id(path, &device), r"receiver:\\?\HID#VID_046D&PID_C52B#HIDPP02-MOUSE");
        (device.index, device.kind) = (0xFF, None);
        assert_eq!(
            logitech_id(path, &device),
            r"receiver:\\?\HID#VID_046D&PID_C52B#HIDPPFF-DEVICE"
        );
    }

    #[test]
    fn a_device_that_hides_its_type_once_is_the_same() {
        let level = Reading::Percent(Level { percent: 50, charging: false });
        let seen =
            |id: &str, name: &str, kind| found(Source::Logitech, id.into(), name, kind, level);
        let mouse = seen("receiver:A#HIDPP02-MOUSE", "MX Master 3S", Kind::Mouse);
        let list = [seen("receiver:A#HIDPP01-KEYBOARD", "G915", Kind::Keyboard), mouse.clone()];
        let nameless = seen("receiver:A#HIDPP02-DEVICE", "Logitech 2", Kind::Other);
        let same = settle(nameless.clone(), &list);
        assert_eq!(
            (same.id, same.name, same.kind),
            (mouse.id.clone(), mouse.name.clone(), mouse.kind)
        );
        // Another place, another receiver or another type is another device.
        for id in
            ["receiver:A#HIDPP03-DEVICE", "receiver:B#HIDPP02-DEVICE", "receiver:A#HIDPP02-HEADSET"]
        {
            assert_eq!(settle(seen(id, "X", Kind::Other), &list).id, id);
        }
        assert_eq!(settle(nameless.clone(), &[]).id, nameless.id);
    }

    #[test]
    fn a_place_holds_one_device() {
        let found = ["receiver:A-B#HIDPP02-MOUSE".to_string()];
        assert!(replaced("receiver:A-B#HIDPP02-DEVICE", &found));
        assert!(!replaced("receiver:A-B#HIDPP02-MOUSE", &found));
        assert!(!replaced("receiver:A-B#HIDPP01-DEVICE", &found));
        assert!(!replaced("receiver:A-B#HIDPP02-DEVICE", &[]));
    }

    #[test]
    fn one_missed_question_is_forgiven() {
        let level = Reading::Percent(Level { percent: 50, charging: false });
        let mut s = found(Source::HyperX, "a".into(), "A", Kind::Headset, level);
        assert_eq!(silent(&s, true), Link::Answering);
        assert_eq!(silent(&s, false), Link::Absent);
        s.reading = Some((level, crate::seconds() - 181));
        assert_eq!(silent(&s, true), Link::Quiet);
    }
}
