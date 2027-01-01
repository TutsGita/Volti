// SPDX-License-Identifier: AGPL-3.0-only
//! What kind of device a name is about, and a name short enough for one line.
use crate::battery::Kind;

/// Words that tell the kind, tried in this order.
const WORDS: [(Kind, &[&str]); 7] = [
    (Kind::Keyboard, &["keyboard", "teclado", "keychron", "huntsman", "blackwidow", "keys"]),
    (Kind::Earbuds, &["earbud", "earbuds", "earphone", "earphones", "airpod", "airpods", "wf"]),
    (
        Kind::Headset,
        &[
            "headphone",
            "headphones",
            "headset",
            "fone",
            "stinger",
            "quantum",
            "cloud",
            "barracuda",
            "blackshark",
            "kraken",
            "wh",
        ],
    ),
    (
        Kind::Mouse,
        &[
            "mouse",
            "trackball",
            "pulsefire",
            "rapoo",
            "deathadder",
            "basilisk",
            "cobra",
            "viper",
            "naga",
            "orochi",
        ],
    ),
    (Kind::Controller, &["gamepad", "controller", "dualsense", "dualshock", "controle", "xbox"]),
    (Kind::Speaker, &["speaker", "soundbar", "flip", "boombox", "soundlink", "caixa"]),
    (Kind::Watch, &["watch", "smartwatch", "relógio"]),
];

pub fn kind(name: &str) -> Kind {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    // "Buds2", "BudsPro"...
    if words.iter().any(|w| w.starts_with("buds")) {
        return Kind::Earbuds;
    }
    let found = WORDS.iter().find(|(_, list)| words.iter().any(|w| list.contains(w)));
    found.map_or(Kind::Other, |(kind, _)| *kind)
}

/// "Logitech G915 TKL LIGHTSPEED Wireless RGB Mechanical Gaming Keyboard" is "G915 TKL".
pub fn short(name: &str) -> String {
    const BRANDS: [&str; 6] = ["logitech", "razer", "hyperx", "jbl", "delux", "rapoo"];
    const FILLER: [&str; 8] =
        ["wireless", "gaming", "lightspeed", "rgb", "mechanical", "hands-free", "ag", "bluetooth"];
    const KIND: [&str; 4] = ["mouse", "keyboard", "headset", "controller"];
    let all: Vec<&str> = name.split_whitespace().collect();
    let is = |list: &[&str], w: &str| list.iter().any(|x| x.eq_ignore_ascii_case(w));
    let mut words = all.clone();
    if words.len() > 1 && is(&BRANDS, words[0]) {
        words.remove(0);
    }
    words.retain(|w| !is(&FILLER, w));
    if words.is_empty() {
        words = all;
    }
    let model: Vec<&str> = words.iter().copied().filter(|w| !is(&KIND, w)).collect();
    let says_enough =
        model.len() > 1 || model.iter().any(|w| w.contains(|c: char| c.is_ascii_digit()));
    if says_enough { model } else { words }.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        for (name, expected) in [
            ("Galaxy Buds2 Pro", Kind::Earbuds),
            ("AirPods Pro", Kind::Earbuds),
            ("WH-1000XM4 Hands-Free AG", Kind::Headset),
            ("JBL Quantum 910 Wireless", Kind::Headset),
            ("HyperX Cloud Stinger 2", Kind::Headset),
            ("Keychron K2", Kind::Keyboard),
            ("Teclado sem fio", Kind::Keyboard),
            ("MX Keys Mini", Kind::Keyboard),
            ("Rapoo MT760 Mini", Kind::Mouse),
            ("Razer Viper V2 Pro", Kind::Mouse),
            ("Xbox Wireless Controller", Kind::Controller),
            ("DualSense Wireless Controller", Kind::Controller),
            ("JBL Flip 6", Kind::Speaker),
            ("Relógio da Ana", Kind::Watch),
            ("Whatever 3000", Kind::Other),
            ("Moused", Kind::Other),
            ("", Kind::Other),
        ] {
            assert_eq!(kind(name), expected, "{name}");
        }
    }

    #[test]
    fn short_names() {
        for (name, expected) in [
            ("Logitech G915 TKL LIGHTSPEED Wireless RGB Mechanical Gaming Keyboard", "G915 TKL"),
            ("Wireless Mouse MX Master 3S", "MX Master 3S"),
            ("G502 LIGHTSPEED Wireless Gaming Mouse", "G502"),
            ("G PRO Wireless Gaming Mouse", "G PRO"),
            ("MX Keys Wireless Keyboard", "MX Keys"),
            ("Razer Basilisk V3 Pro", "Basilisk V3 Pro"),
            ("HyperX Cloud Stinger 2", "Cloud Stinger 2"),
            ("JBL Flip 6", "Flip 6"),
            ("WH-1000XM4 Hands-Free AG", "WH-1000XM4"),
            ("Galaxy Buds2 Pro", "Galaxy Buds2 Pro"),
            ("Attack Shark X11", "Attack Shark X11"),
            // What is left has to mean something on its own.
            ("Magic Mouse", "Magic Mouse"),
            ("Xbox Wireless Controller", "Xbox Controller"),
            ("Wireless Mouse", "Mouse"),
            ("Bluetooth Wireless", "Bluetooth Wireless"),
            ("JBL", "JBL"),
            ("  Keychron   K2 ", "Keychron K2"),
            ("", ""),
        ] {
            assert_eq!(short(name), expected, "{name}");
        }
    }
}
