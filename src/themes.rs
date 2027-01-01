// SPDX-License-Identifier: AGPL-3.0-only
//! Obsidian, the default, and seven more palettes. Some adapt public ones: see
//! THIRD_PARTY_NOTICES.md.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub bg: u32,
    /// Switches, slider and keyboard focus. Never the battery.
    pub accent: u32,
    pub ink: u32,
    pub muted: u32,
    /// Time to charge. The only colour a battery ever gets.
    pub low: u32,
}

#[rustfmt::skip]
pub const THEMES: [Theme; 8] = [
    t("Obsidian",     [0x1E1E1E, 0x8A5CF5, 0xDADADA, 0xA3A3A3, 0xFF6B70]),
    t("Copper",       [0x1F1A18, 0xE8935A, 0xF7EDE6, 0xC2B0A5, 0xFF7566]),
    t("Dracula",      [0x282A36, 0xBD93F9, 0xF8F8F2, 0xB9BAC4, 0xFF7C86]),
    t("Tokyo Night",  [0x1A1B26, 0xBB9AF7, 0xC0CAF5, 0x9AA3CC, 0xF7768E]),
    t("Gruvbox",      [0x282828, 0xD79921, 0xEBDBB2, 0xC4B798, 0xFB8072]),
    t("SynthWave 84", [0x241B2F, 0xFF7EDB, 0xF4EDF9, 0xC0B2CC, 0xFF7A98]),
    t("Blackout",     [0x000000, 0xD2D2D2, 0xF1F1F1, 0xA8A8A8, 0xFF7883]),
    t("White",        [0xF3F3F3, 0x0067C0, 0x202020, 0x5C5C5C, 0xAC2536]),
];
/// The dark theme of the first start, and the only light one.
pub const DARK: usize = 0;
pub const LIGHT: usize = 7;
/// Its name and the one of the light theme change with the language.
pub const COPPER: usize = 1;

const fn t(name: &'static str, c: [u32; 5]) -> Theme {
    Theme { name, bg: c[0], accent: c[1], ink: c[2], muted: c[3], low: c[4] }
}

pub fn mix(a: u32, b: u32, f: f32) -> u32 {
    [0, 8, 16].iter().fold(0, |out, s| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        out | ((x + (y - x) * f.clamp(0., 1.)).round() as u32) << s
    })
}

fn luminance(c: u32) -> f32 {
    [(16, 0.2126), (8, 0.7152), (0, 0.0722)]
        .iter()
        .map(|(s, w)| {
            let v = (c >> s & 255) as f32 / 255.;
            w * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
        .sum()
}

pub fn contrast(a: u32, b: u32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

impl Theme {
    pub fn is_light(&self) -> bool {
        luminance(self.bg) > 0.4
    }
    /// The background a little closer to the text: hover, open row, lines.
    pub fn lift(&self, by: f32) -> u32 {
        mix(self.bg, self.ink, by)
    }
    /// "White" uses the Windows accent when it can be read on the theme.
    pub fn with_accent(mut self, windows: Option<u32>) -> Theme {
        if let Some(c) = windows.filter(|_| self.name == THEMES[LIGHT].name) {
            if contrast(c, self.bg) >= 3. {
                self.accent = c;
            }
        }
        self
    }
}

pub fn find(name: &str) -> Option<usize> {
    THEMES.iter().position(|t| t.name == name)
}

/// The theme saved with this name. Those of Volti 1.x that left give way to the nearest one.
pub fn saved(name: &str) -> usize {
    let light =
        ["Frutiger Aero", "Catppuccin Latte", "Solarized Light", "GitHub Light", "Rosé Pine Dawn"];
    find(name).unwrap_or(if light.contains(&name) { LIGHT } else { DARK })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_formula() {
        assert!((contrast(0, 0xFFFFFF) - 21.).abs() < 0.01);
        assert!((contrast(0x777777, 0xFFFFFF) - 4.48).abs() < 0.01);
    }

    #[test]
    fn text_is_readable_in_every_theme() {
        for t in THEMES {
            for ground in [t.bg, t.lift(crate::view::OPEN)] {
                for (what, c, min) in [
                    ("text", t.ink, 4.5),
                    ("second text", t.muted, 4.5),
                    ("accent", t.accent, 3.),
                    ("low", t.low, 4.5),
                ] {
                    let c = contrast(c, ground);
                    assert!(c >= min, "{} {what}: {c:.2}", t.name);
                }
            }
        }
    }

    #[test]
    fn only_white_follows_the_windows_accent() {
        let white = THEMES[LIGHT];
        assert_eq!(white.with_accent(Some(0x7A3E00)).accent, 0x7A3E00);
        assert_eq!(white.with_accent(Some(0xFFE680)).accent, white.accent); // unreadable
        assert_eq!(white.with_accent(None).accent, white.accent);
        assert_eq!(THEMES[0].with_accent(Some(0x7A3E00)).accent, THEMES[0].accent);
    }

    #[test]
    fn names_used_in_the_settings() {
        let names = THEMES.map(|t| t.name).join(", ");
        let kept = "Obsidian, Copper, Dracula, Tokyo Night, Gruvbox, SynthWave 84, Blackout, White";
        assert_eq!(names, kept);
        assert_eq!(THEMES[DARK].name, "Obsidian");
        assert_eq!(THEMES[LIGHT].name, "White");
    }

    #[test]
    fn themes_that_left() {
        for (name, now) in [
            ("Dracula", "Dracula"),
            ("White", "White"),
            ("Solarized Light", "White"),
            ("Frutiger Aero", "White"),
            ("Nord", "Obsidian"),
            ("", "Obsidian"),
        ] {
            assert_eq!(THEMES[saved(name)].name, now, "{name}");
        }
    }

    #[test]
    fn defaults_match_their_kind() {
        assert!(!THEMES[DARK].is_light());
        assert!(THEMES[LIGHT].is_light());
        assert_eq!(THEMES.iter().filter(|t| t.is_light()).count(), 1);
        assert_eq!(find("Dracula"), Some(2));
        assert_eq!(find("Orbit"), None);
    }
}
