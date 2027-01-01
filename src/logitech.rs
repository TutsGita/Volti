// SPDX-License-Identifier: AGPL-3.0-only
//! Logitech HID++ 2.0 over the long (20 byte) vendor collection of Unifying, Bolt and Lightspeed
//! receivers, and of devices connected by cable or Bluetooth. Battery features as documented by
//! the Solaar project. See THIRD_PARTY_NOTICES.md.
use crate::battery::{level, Kind, Level};

pub const SIZE: usize = 20;
const LONG: u8 = 0x11;
/// Marks our requests among those of other programs.
const ME: u8 = 0x0B;
const DEVICE_NAME: u16 = 0x0005;
const BATTERY_STATUS: u16 = 0x1000;
const UNIFIED_BATTERY: u16 = 0x1004;
pub type Report = [u8; SIZE];

/// Expects the path in capitals. Bluetooth paths spell the vendor differently.
pub fn is_logitech(path: &str) -> bool {
    path.contains("VID_046D") || path.contains("VID&02046D")
}

pub fn request(device: u8, feature: u8, function: u8, parameters: &[u8]) -> Report {
    let mut report = [0; SIZE];
    report[..4].copy_from_slice(&[LONG, device, feature, function << 4 | ME]);
    report[4..4 + parameters.len()].copy_from_slice(parameters);
    report
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Match {
    Answer,
    /// The device refused the request.
    Error,
    Unrelated,
}

pub fn matches(request: &Report, reply: &[u8]) -> Match {
    if reply.len() < 7 || reply[..2] != request[..2] {
        Match::Unrelated
    } else if reply[2] == 0xFF && reply[3..5] == request[2..4] {
        Match::Error
    } else if reply[2..4] == request[2..4] {
        Match::Answer
    } else {
        Match::Unrelated
    }
}

/// Unified Battery (0x1004) get_status: percentage, level flags, charging status.
fn unified(reply: &[u8]) -> Option<Level> {
    let [percent, flags, state] = *reply.get(4..7)? else { return None };
    let percent = match (state, percent) {
        (4.., _) => return None,
        (3, _) => 100,
        (_, 1..=100) => percent,
        // Devices without a percentage tell only a level: full, good, low or critical.
        _ if flags & 8 != 0 => 100,
        _ if flags & 4 != 0 => 60,
        _ if flags & 2 != 0 => 20,
        _ if flags & 1 != 0 => 5,
        _ => return None,
    };
    level(percent, matches!(state, 1 | 2))
}

/// Battery Status (0x1000) get_level_status: level, next level, status.
fn status(reply: &[u8]) -> Option<Level> {
    let [percent, _, state] = *reply.get(4..7)? else { return None };
    match state {
        3 => level(100, false),
        0..=4 if percent > 0 => level(percent, matches!(state, 1 | 2 | 4)),
        _ => None,
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    /// 0xFF for a device connected directly, 1 to 6 for a place in a receiver.
    pub index: u8,
    pub name: String,
    pub kind: Option<Kind>,
    pub level: Level,
}

/// Asks every device behind the collection for its battery. `transfer` sends a request and
/// returns the matching reply, or None on error or timeout.
pub fn query(transfer: &mut dyn FnMut(&Report) -> Option<Report>) -> Vec<Found> {
    let mut found = vec![];
    for index in [0xFF, 1, 2, 3, 4, 5, 6] {
        if let Some(device) = (Device { index, transfer }).read() {
            found.push(device);
            if index == 0xFF {
                break;
            }
        }
    }
    found
}

struct Device<'a> {
    index: u8,
    transfer: &'a mut dyn FnMut(&Report) -> Option<Report>,
}

impl Device<'_> {
    fn ask(&mut self, feature: u8, function: u8, parameters: &[u8]) -> Option<Report> {
        (self.transfer)(&request(self.index, feature, function, parameters))
    }

    /// Where this device keeps a feature. None when it has no such feature or does not answer.
    fn feature(&mut self, id: u16) -> Option<u8> {
        self.ask(0, 0, &id.to_be_bytes()).map(|r| r[4]).filter(|at| *at != 0)
    }

    fn read(&mut self) -> Option<Found> {
        let level = if let Some(at) = self.feature(UNIFIED_BATTERY) {
            unified(&self.ask(at, 1, &[])?)?
        } else {
            let at = self.feature(BATTERY_STATUS)?;
            status(&self.ask(at, 0, &[])?)?
        };
        let about = self.feature(DEVICE_NAME);
        let name = about.and_then(|at| self.name(at));
        let kind = about.and_then(|at| self.ask(at, 2, &[])).and_then(|r| match r[4] {
            0 | 2 => Some(Kind::Keyboard),
            3..=5 => Some(Kind::Mouse),
            8 => Some(Kind::Headset),
            _ => None,
        });
        let fallback = || match self.index {
            0xFF => "Logitech".into(),
            n => format!("Logitech {n}"),
        };
        Some(Found { index: self.index, name: name.unwrap_or_else(fallback), kind, level })
    }

    /// The name comes in pieces of up to 16 bytes.
    fn name(&mut self, at: u8) -> Option<String> {
        let length = (self.ask(at, 0, &[])?[4] as usize).min(64);
        let mut name = vec![];
        while name.len() < length {
            let Some(piece) = self.ask(at, 1, &[name.len() as u8]) else { break };
            name.extend(piece[4..].iter().take(length - name.len()));
        }
        let text = String::from_utf8_lossy(&name);
        let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        (!text.is_empty()).then(|| text.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battery::level;

    #[test]
    fn paths() {
        assert!(is_logitech(r"\\?\HID#VID_046D&PID_C548&MI_02&COL02#X"));
        assert!(is_logitech(
            r"\\?\HID#{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02046D_PID&B034#X"
        ));
        assert!(!is_logitech(r"\\?\HID#VID_054C&PID_0CE6&MI_03#X"));
    }

    /// A receiver with one device in place 2: Unified Battery is feature 8, Device Name is 3.
    fn receiver(name: &'static str, kind: u8) -> impl FnMut(&Report) -> Option<Report> {
        move |request| {
            if request[1] != 2 {
                return None;
            }
            let mut reply = *request;
            match (request[2], request[3] >> 4) {
                (0, _) => {
                    reply[4] = match u16::from_be_bytes([request[4], request[5]]) {
                        0x1004 => 8,
                        0x0005 => 3,
                        _ => 0,
                    }
                }
                (8, 1) => reply[4..7].copy_from_slice(&[64, 4, 1]),
                (3, 0) => reply[4] = name.len() as u8,
                (3, 1) => {
                    reply[4..].fill(0);
                    let rest = &name.as_bytes()[request[4] as usize..];
                    let n = rest.len().min(16);
                    reply[4..4 + n].copy_from_slice(&rest[..n]);
                }
                (3, 2) => reply[4] = kind,
                _ => return None,
            }
            Some(reply)
        }
    }

    #[test]
    fn finds_the_device_its_name_and_its_type() {
        let found = query(&mut receiver("MX Master 3S", 3));
        let mouse = Found {
            index: 2,
            name: "MX Master 3S".into(),
            kind: Some(Kind::Mouse),
            level: Level { percent: 64, charging: true },
        };
        assert_eq!(found, [mouse]);
        // A name longer than one report comes in pieces.
        let long = "G915 TKL LIGHTSPEED Wireless RGB Mechanical Gaming Keyboard";
        let found = query(&mut receiver(long, 0));
        assert_eq!((found[0].name.as_str(), found[0].kind), (long, Some(Kind::Keyboard)));
    }

    #[test]
    fn an_old_device_answers_through_battery_status() {
        // Connected directly, without a name: Battery Status is feature 5.
        let mut asked = 0;
        let found = query(&mut |request| {
            asked += 1;
            let mut reply = *request;
            match (request[1], request[2]) {
                (0xFF, 0) => reply[4] = if request[4..6] == [0x10, 0x00] { 5 } else { 0 },
                (0xFF, 5) => reply[4..7].copy_from_slice(&[55, 50, 0]),
                _ => return None,
            }
            Some(reply)
        });
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].index, found[0].kind), (0xFF, None));
        assert_eq!(Some(found[0].level), level(55, false));
        assert!(asked < 8, "a direct device has no places behind it: {asked} requests");
    }

    #[test]
    fn nobody_answers() {
        assert_eq!(query(&mut |_| None), []);
    }

    #[test]
    fn replies_and_errors() {
        let asked = request(2, 8, 1, &[]);
        assert_eq!(asked[..4], [0x11, 2, 8, 0x1B]);
        assert_eq!(matches(&asked, &asked), Match::Answer);
        let mut error = [0u8; SIZE];
        error[..5].copy_from_slice(&[0x11, 2, 0xFF, 8, asked[3]]);
        assert_eq!(matches(&asked, &error), Match::Error);
        let mut other = asked;
        other[1] = 3;
        assert_eq!(matches(&asked, &other), Match::Unrelated, "another device");
        assert_eq!(matches(&asked, &asked[..6]), Match::Unrelated, "short");
        assert_eq!(matches(&asked, &[]), Match::Unrelated);
    }

    #[test]
    fn battery_status() {
        assert_eq!(status(&[0x11, 1, 5, 0x0B, 55, 50, 0, 0]), level(55, false));
        assert_eq!(status(&[0x11, 1, 5, 0x0B, 55, 50, 1, 0]), level(55, true));
        assert_eq!(status(&[0x11, 1, 5, 0x0B, 0, 0, 3, 0]), level(100, false), "full");
        assert_eq!(status(&[0x11, 1, 5, 0x0B, 0, 0, 0, 0]), None, "unknown level");
        assert_eq!(status(&[0x11, 1, 5, 0x0B, 55, 50, 5, 0]), None, "fault");
        assert_eq!(status(&[0x11, 1]), None);
    }

    #[test]
    fn unified_battery() {
        assert_eq!(unified(&[0x11, 1, 5, 0x1B, 64, 4, 1, 0]), level(64, true));
        assert_eq!(unified(&[0x11, 1, 5, 0x1B, 64, 4, 0, 0]), level(64, false));
        // Without a percentage only the level flags count.
        for (flags, percent) in [(8, 100), (4, 60), (2, 20), (1, 5)] {
            assert_eq!(unified(&[0x11, 1, 5, 0x1B, 0, flags, 0, 0]), level(percent, false));
        }
        assert_eq!(unified(&[0x11, 1, 5, 0x1B, 0, 0, 0, 0]), None);
        assert_eq!(unified(&[0x11, 1, 5, 0x1B, 64, 4, 4, 0]), None, "fault");
        assert_eq!(unified(&[0x11, 1, 5, 0x1B, 90, 8, 3, 0]), level(100, false), "full");
        assert_eq!(unified(&[0x11, 1, 5]), None);
    }
}
