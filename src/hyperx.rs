// SPDX-License-Identifier: AGPL-3.0-only
//! HyperX receivers: which ones are known, what to ask and how to read the answer.
//! Protocol adapted from HyperBatteryMonitor. See THIRD_PARTY_NOTICES.md.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Model {
    Haste2,
    Stinger2,
    /// Cloud Stinger Core. The older receiver leaves other values in the reply header.
    Core {
        strict: bool,
    },
}

pub const STINGER_2_REQUEST: [u8; 4] = [0x06, 0xFF, 0xBB, 0x02];
pub const CORE_CONNECTION: [u8; 20] =
    [0xFF, 7, 0, 0xFD, 4, 0, 0, 2, 0x82, 3, 5, 0x29, 0x0F, 0, 0, 3, 0x68, 0x10, 0, 0];
pub const CORE_REQUEST: [u8; 12] = [0xFF, 7, 0, 0xFD, 4, 0x0C, 0xF1, 2, 1, 4, 0xF0, 0x0C];

/// Expects the path in capitals.
pub fn model(path: &str) -> Option<(Model, &'static str)> {
    let core = |strict| (Model::Core { strict }, "HyperX Cloud Stinger Core");
    [
        ("#VID_03F0&PID_0D97&MI_02", (Model::Haste2, "HyperX Pulsefire Haste 2")),
        ("#VID_03F0&PID_0F98&MI_02", (Model::Haste2, "HyperX Pulsefire Haste 2")),
        ("#VID_03F0&PID_0D93&MI_03&COL03#", (Model::Stinger2, "HyperX Cloud Stinger 2")),
        ("#VID_0951&PID_170B&MI_03&COL03#", core(false)),
        ("#VID_03F0&PID_0A93&MI_03&COL03#", core(true)),
        ("#VID_03F0&PID_0A8E&MI_03&COL03#", core(true)),
    ]
    .into_iter()
    .find(|(id, _)| path.contains(id))
    .map(|(_, found)| found)
}

/// The first Cloud Stinger Wireless (PS4): present, but how it tells its battery is unknown.
pub fn is_first_stinger(path: &str) -> bool {
    path.contains("#VID_0951&PID_16DA&") || path.contains("#VID_0951&PID_16DA#")
}

pub fn stinger_2(report: &[u8]) -> Option<u8> {
    let percent = *report.get(7)?;
    (report[..4] == STINGER_2_REQUEST && percent <= 100).then_some(percent)
}

/// The Core tells millivolts; two measured curves turn them into a percentage.
pub fn core(report: &[u8], strict: bool) -> Option<u8> {
    const CHARGING: [f32; 11] =
        [3400., 3830.9, 3870.7, 3916.2, 3929.9, 3945.6, 3967.4, 4000., 4049.7, 4090., 4130.];
    const IN_USE: [f32; 11] =
        [3517.4, 3650.8, 3699.8, 3738.1, 3763.3, 3784.7, 3838.1, 3905.2, 3954.2, 4042.3, 4120.5];
    if report.len() < 13 || report[0] != 0xFF || strict && report[1..3] != [0x12, 0x05] {
        return None;
    }
    let millivolts = u16::from_le_bytes([report[11], report[12]]);
    if !(3000..=4500).contains(&millivolts) {
        return None;
    }
    let curve = match report[9] {
        3 => IN_USE,
        5 => CHARGING,
        6 => return Some(100),
        _ => return None,
    };
    let v = millivolts as f32;
    // Ten steps of ten points; the number of the step is its percentage.
    let Some(i) = (1..curve.len()).find(|i| v < curve[*i]) else { return Some(100) };
    let (a, b) = (curve[i - 1], curve[i]);
    Some(((i - 1) as f32 * 10. + 10. * (v - a) / (b - a)).floor().max(0.) as u8)
}

/// Value of a Pulsefire Haste 2 answer to (command, subcommand).
pub fn haste_2(report: &[u8], command: u8, subcommand: u8) -> Option<u8> {
    match *report {
        [first, second, value, ..] if first == command + 1 && second == subcommand => Some(value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stinger_2_percentage() {
        assert_eq!(stinger_2(&[6, 0xFF, 0xBB, 2, 0, 0, 0, 77]), Some(77));
        assert_eq!(stinger_2(&[6, 0xFF, 0xBB, 2, 0, 0, 0]), None, "short");
        assert_eq!(stinger_2(&[6, 0xFF, 0xBB, 2, 0, 0, 0, 101]), None);
        assert_eq!(stinger_2(&[6, 0xFF, 0xBB, 3, 0, 0, 0, 77]), None);
    }

    fn voltage(header: [u8; 2], charge: u8, millivolts: u16) -> [u8; 20] {
        let mut r = [0; 20];
        (r[0], r[1], r[2], r[9]) = (0xFF, header[0], header[1], charge);
        r[11..13].copy_from_slice(&millivolts.to_le_bytes());
        r
    }

    #[test]
    fn core_voltage_curve() {
        let good = [0x12, 5];
        assert_eq!(core(&voltage(good, 3, 4120), true), Some(99));
        assert_eq!(core(&voltage(good, 3, 4121), true), Some(100));
        assert_eq!(core(&voltage(good, 6, 4120), true), Some(100), "charged");
        assert_eq!(core(&voltage(good, 3, 3600), true), Some(6));
        assert_eq!(core(&voltage(good, 3, 3100), true), Some(0), "under the curve");
        assert_eq!(core(&voltage(good, 5, 4000), true), Some(70), "charging curve");
        assert_eq!(core(&voltage(good, 4, 3600), true), None, "unknown state");
        assert_eq!(core(&voltage(good, 3, 2999), true), None);
        assert_eq!(core(&voltage(good, 3, 4501), true), None);
        let other = voltage([0x11, 5], 3, 3600);
        assert_eq!(core(&other, true), None);
        assert_eq!(core(&other, false), Some(6));
        assert_eq!(core(&other[..12], false), None);
    }

    #[test]
    fn haste_2_answers() {
        assert_eq!(haste_2(&[0x53, 1, 1, 0], 0x52, 1), Some(1));
        assert_eq!(haste_2(&[0x51, 2, 88], 0x50, 2), Some(88));
        assert_eq!(haste_2(&[0x51, 1, 88], 0x50, 2), None);
        assert_eq!(haste_2(&[0x51, 2], 0x50, 2), None);
    }

    #[test]
    fn known_receivers() {
        let name = |path: &str| model(path).map(|(_, name)| name);
        assert_eq!(
            name(r"\\?\HID#VID_03F0&PID_0D97&MI_02&COL01#X"),
            Some("HyperX Pulsefire Haste 2")
        );
        assert_eq!(
            name(r"\\?\HID#VID_03F0&PID_0F98&MI_02&COL01#X"),
            Some("HyperX Pulsefire Haste 2")
        );
        assert_eq!(
            name(r"\\?\HID#VID_03F0&PID_0D93&MI_03&COL03#X"),
            Some("HyperX Cloud Stinger 2")
        );
        assert_eq!(
            model(r"\\?\HID#VID_0951&PID_170B&MI_03&COL03#X"),
            Some((Model::Core { strict: false }, "HyperX Cloud Stinger Core"))
        );
        for id in ["0A93", "0A8E"] {
            let path = format!(r"\\?\HID#VID_03F0&PID_{id}&MI_03&COL03#X");
            assert_eq!(model(&path).unwrap().0, Model::Core { strict: true });
        }
        assert_eq!(name(r"\\?\HID#VID_03F0&PID_0D93&MI_03&COL01#X"), None, "another collection");
        assert!(is_first_stinger(r"\\?\HID#VID_0951&PID_16DA&MI_00#X"));
        assert!(is_first_stinger(r"\\?\HID#VID_0951&PID_16DA#X"));
        assert!(!is_first_stinger(r"\\?\HID#VID_0951&PID_170B&MI_03&COL03#X"));
    }
}
