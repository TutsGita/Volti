// SPDX-License-Identifier: AGPL-3.0-only
//! Battery reports that receivers and controllers send over USB HID. Only bytes in and levels
//! out, so every format can be tested without the device. Ported from Volti 1.1.2; see
//! THIRD_PARTY_NOTICES.md for where each format comes from.
use crate::battery::{level, Level};

/// Receiver of the DELUX M800 Mini. Other mice use the same identifiers.
pub const DELUX: &str = "VID_1D57&PID_FA60&MI_02&COL03";
pub const SHARED_MOUSE: &str = "VID_1D57&PID_FA60";
pub const JBL_650: &str = "VID_0ECB&PID_2125&MI_05&COL04";
pub const JBL_910: &str = "VID_0ECB&PID_2088";
pub const RAPOO: &str = "VID_24AE&PID_1871";

/// Who a report of the shared mouse receiver is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shared {
    /// DELUX M800 Mini, only on its own interface.
    M800,
    Model(&'static str),
}

pub fn shared_mouse(report: &[u8], delux: bool) -> Option<(Shared, Level)> {
    let [0x03, model, 0x40, status, value] = *report else { return None };
    let (who, tens) = match model {
        0x29 if delux => (Shared::M800, false),
        0x10 => (Shared::Model("Attack Shark R1"), true),
        0x85 => (Shared::Model("Attack Shark X6"), true),
        0x55 => (Shared::Model("Attack Shark X11"), false),
        0x07 => (Shared::Model("Attack Shark X11 SE"), false),
        0x20 => (Shared::Model("DELUX M600 Pro"), false),
        _ => return None,
    };
    // The R1 is the only one whose status byte varies.
    if status != 0x01 && model != 0x10 {
        return None;
    }
    let percent = if tens { value.checked_mul(10)? } else { value };
    level(percent, false).map(|l| (who, l))
}

/// The model byte is trusted only when two reports in a row agree on it.
#[derive(Default)]
pub struct SharedMouse {
    last: Option<&'static str>,
}

impl SharedMouse {
    pub fn take(&mut self, report: &[u8], delux: bool) -> Option<(Shared, Level)> {
        let (who, level) = shared_mouse(report, delux)?;
        let Shared::Model(name) = who else {
            self.last = None;
            return Some((who, level));
        };
        let sure = self.last == Some(name);
        self.last = Some(name);
        sure.then_some((who, level))
    }
}

pub fn rapoo(report: &[u8]) -> Option<Level> {
    match *report {
        [0xBB, 0xB0, _, 0x40, _, _, percent] => level(percent, false),
        _ => None,
    }
}

pub fn jbl_910(report: &[u8]) -> Option<Level> {
    match *report {
        [0x08, percent, ..] => level(percent, false),
        _ => None,
    }
}

/// QuantumENGINE HID v3: GET of the battery feature (000D).
pub const JBL_650_REQUEST: [u8; 11] =
    [0x88, 0x00, 0xDD, 0x01, 0x00, 0x01, 0x00, 0x02, 0x00, 0x0D, 0x00];

/// Route DD00, command 0001, payload size; then status, feature 000D and one value byte.
pub fn jbl_650(report: &[u8]) -> Option<Level> {
    if report.len() < 16
        || report[..5] != [0x86, 0x00, 0xDD, 0x01, 0x00]
        || report[10] & 0x80 != 0
        || report[11..15] != [0x0D, 0x00, 0x01, 0x00]
    {
        return None;
    }
    let payload = u16::from_le_bytes([report[7], report[8]]) as usize;
    if payload < 7 || report.len() < 9 + payload {
        return None;
    }
    level(report[15] & 0x7F, report[15] & 0x80 != 0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sony {
    DualShock4,
    DualSense,
}

/// Model behind a USB or Bluetooth path. Expects the path in capitals.
pub fn sony_model(path: &str) -> Option<(Sony, &'static str)> {
    let models = [
        ("05C4", Sony::DualShock4, "DualShock 4"),
        ("09CC", Sony::DualShock4, "DualShock 4"),
        ("0BA0", Sony::DualShock4, "DualShock 4"),
        ("0CE6", Sony::DualSense, "DualSense"),
        ("0DF2", Sony::DualSense, "DualSense Edge"),
    ];
    let id = ["VID_054C&PID_", "VID&0002054C_PID&"]
        .iter()
        .find_map(|vendor| path.split_once(vendor).map(|(_, rest)| rest))?;
    models.iter().find(|(pid, ..)| id.starts_with(pid)).map(|(_, model, name)| (*model, *name))
}

/// The low half of the status byte counts tenths of charge; the high half tells about the cable.
/// Its place depends on the report: 01 over USB, 11 or 31 over Bluetooth.
pub fn sony(model: Sony, report: &[u8]) -> Option<Level> {
    let (wireless, usb_at, wireless_at) = match model {
        Sony::DualShock4 => (0x11, 30, 32),
        Sony::DualSense => (0x31, 53, 54),
    };
    let status = match *report.first()? {
        0x01 if report.len() >= 64 => report[usb_at],
        first if first == wireless && report.len() >= 78 => report[wireless_at],
        _ => return None,
    };
    let (tenths, state) = (status & 0x0F, status >> 4);
    let percent = (tenths * 10 + 5).min(100);
    match model {
        Sony::DualShock4 if state & 1 == 0 => level(percent, false),
        Sony::DualShock4 if tenths < 10 => level(percent, true),
        Sony::DualShock4 if tenths <= 11 => level(100, false),
        Sony::DualSense if state == 0 => level(percent, false),
        Sony::DualSense if state == 1 => level(percent, true),
        Sony::DualSense if state == 2 => level(100, false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m800_mini_carries_the_percentage_in_the_last_byte() {
        for percent in [0, 45, 100] {
            let report = [3, 0x29, 0x40, 1, percent];
            assert_eq!(
                shared_mouse(&report, true),
                level(percent, false).map(|l| (Shared::M800, l))
            );
            assert_eq!(shared_mouse(&report, false), None, "only on its own interface");
        }
    }

    #[test]
    fn shared_mouse_models_and_scales() {
        let model = |name, percent| level(percent, false).map(|l| (Shared::Model(name), l));
        for delux in [false, true] {
            let read = |report: [u8; 5]| shared_mouse(&report, delux);
            assert_eq!(read([3, 0x10, 0x40, 1, 7]), model("Attack Shark R1", 70));
            assert_eq!(read([3, 0x85, 0x40, 1, 5]), model("Attack Shark X6", 50));
            assert_eq!(read([3, 0x55, 0x40, 1, 42]), model("Attack Shark X11", 42));
            assert_eq!(read([3, 0x07, 0x40, 1, 42]), model("Attack Shark X11 SE", 42));
            assert_eq!(read([3, 0x20, 0x40, 1, 0x42]), model("DELUX M600 Pro", 66));
        }
    }

    #[test]
    fn shared_mouse_rejects_anything_else() {
        for report in [
            &[3u8, 0x20, 0x40, 2, 0x42][..], // the status byte must be 01
            &[3, 0x99, 0x40, 1, 0x42],       // unknown model
            &[3, 0x55, 0x40, 1, 0x65],       // above 100
            &[3, 0x10, 0x40, 1, 11],         // above 100 in tens
            &[3, 0x85, 0x40, 1, 250],        // would overflow a byte
            &[3, 0x29, 0x40, 1, 101],
            &[3, 0x29, 0x40, 1],
            &[3, 0x29, 0x40, 1, 45, 0],
            &[2, 0x29, 0x40, 1, 45],
            &[3, 0x29, 0x41, 1, 45],
            &[3, 0x29, 0x40, 2, 45],
            &[],
        ] {
            assert_eq!(shared_mouse(report, true), None, "{report:?}");
        }
    }

    #[test]
    fn a_shared_model_needs_two_reports_in_a_row() {
        let mut mouse = SharedMouse::default();
        let (x11, r1) = ([3, 0x55, 0x40, 1, 80], [3, 0x10, 0x40, 1, 8]);
        let m800 = [3, 0x29, 0x40, 1, 45];
        assert_eq!(mouse.take(&x11, true), None);
        assert_eq!(mouse.take(&r1, true), None, "the model changed");
        assert_eq!(mouse.take(&[9, 9], true), None, "noise does not count");
        assert!(mouse.take(&r1, true).is_some());
        // The M800 Mini is certain at once, and makes the next model start over.
        assert!(mouse.take(&m800, true).is_some());
        assert_eq!(mouse.take(&r1, true), None);
    }

    #[test]
    fn rapoo_mt760() {
        assert_eq!(rapoo(&[0xBB, 0xB0, 0, 0x40, 0, 0, 80]), level(80, false));
        assert_eq!(rapoo(&[0xBB, 0xB0, 0, 0x41, 0, 0, 80]), None);
        assert_eq!(rapoo(&[0xBB, 0xB0, 0, 0x40, 0, 0, 101]), None);
        assert_eq!(rapoo(&[0xBB, 0xB0, 0, 0x40, 0, 0]), None);
    }

    #[test]
    fn quantum_910() {
        assert_eq!(jbl_910(&[8, 35]), level(35, false));
        assert_eq!(jbl_910(&[8, 35, 0, 0]), level(35, false));
        assert_eq!(jbl_910(&[8, 135]), None);
        assert_eq!(jbl_910(&[7, 35]), None);
        assert_eq!(jbl_910(&[8]), None);
    }

    fn reply(value: u8) -> Vec<u8> {
        let mut r = vec![0x86, 0, 0xDD, 1, 0, 0, 0, 7, 0, 0, 0, 0x0D, 0, 1, 0, value];
        r.resize(64, 0);
        r
    }

    #[test]
    fn quantum_650_carries_percentage_and_charging_bit() {
        assert_eq!(jbl_650(&reply(26)), level(26, false));
        assert_eq!(jbl_650(&reply(0x80 | 42)), level(42, true));
        assert_eq!(jbl_650(&reply(100)), level(100, false));
    }

    #[test]
    fn quantum_650_rejects_bad_replies() {
        for (i, v) in [
            (0, 0x88),  // not a reply
            (1, 1),     // route
            (2, 0xDC),  // route
            (3, 2),     // command
            (4, 1),     // command
            (7, 6),     // payload too short
            (7, 60),    // payload longer than the report
            (10, 0x80), // error status
            (11, 0x0C), // another feature
            (12, 1),    // another feature
            (13, 2),    // value length
            (15, 101),  // impossible percentage
        ] {
            let mut bad = reply(26);
            bad[i] = v;
            assert_eq!(jbl_650(&bad), None, "byte {i} = {v}");
        }
        assert_eq!(jbl_650(&reply(26)[..15]), None);
        assert_eq!(jbl_650(&reply(26)[..9]), None);
        assert_eq!(jbl_650(&[]), None);
    }

    fn with(size: usize, first: u8, at: usize, status: u8) -> Vec<u8> {
        let mut r = vec![0; size];
        (r[0], r[at]) = (first, status);
        r
    }

    #[test]
    fn dualshock_4() {
        let usb = |status| sony(Sony::DualShock4, &with(64, 1, 30, status));
        assert_eq!(usb(0x07), level(75, false));
        assert_eq!(usb(0x0A), level(100, false));
        assert_eq!(usb(0x14), level(45, true));
        assert_eq!(usb(0x1B), level(100, false), "full on the cable");
        assert_eq!(usb(0x1F), None, "error state");
        let bluetooth = sony(Sony::DualShock4, &with(78, 0x11, 32, 0x03));
        assert_eq!(bluetooth, level(35, false));
        assert_eq!(sony(Sony::DualShock4, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None, "short");
        assert_eq!(sony(Sony::DualShock4, &[]), None);
    }

    #[test]
    fn dualsense() {
        let usb = |status| sony(Sony::DualSense, &with(64, 1, 53, status));
        assert_eq!(usb(0x08), level(85, false));
        assert_eq!(usb(0x13), level(35, true));
        assert_eq!(usb(0x2A), level(100, false));
        assert_eq!(usb(0xF0), None, "error state");
        let bluetooth = sony(Sony::DualSense, &with(78, 0x31, 54, 0x05));
        assert_eq!(bluetooth, level(55, false));
        assert_eq!(sony(Sony::DualSense, &with(64, 0x31, 54, 5)), None, "short");
    }

    #[test]
    fn sony_paths() {
        let model = |path: &str| sony_model(&path.to_ascii_uppercase());
        assert_eq!(
            model(r"\\?\HID#VID_054C&PID_0CE6&MI_03#x"),
            Some((Sony::DualSense, "DualSense"))
        );
        assert_eq!(
            model(r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&09cc#x"),
            Some((Sony::DualShock4, "DualShock 4"))
        );
        assert_eq!(model(r"\\?\HID#VID_054C&PID_0DF2#x").unwrap().1, "DualSense Edge");
        assert_eq!(model(r"\\?\HID#VID_054C&PID_0BA0#x").unwrap().0, Sony::DualShock4);
        assert_eq!(model(r"\\?\HID#VID_046D&PID_C548#x"), None);
    }
}
