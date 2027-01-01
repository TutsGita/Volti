// SPDX-License-Identifier: AGPL-3.0-only
//! What a reader tells about a device, whatever the brand.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Level {
    pub percent: u8,
    pub charging: bool,
}

/// The four steps of XInput controllers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Step {
    Empty,
    Low,
    Medium,
    Full,
}

impl Step {
    /// How full the drawing looks. Never shown as a number.
    pub fn percent(self) -> u8 {
        [4, 25, 55, 100][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading {
    Percent(Level),
    About(Step),
}

impl Reading {
    pub fn percent(self) -> u8 {
        match self {
            Self::Percent(level) => level.percent,
            Self::About(step) => step.percent(),
        }
    }
    pub fn charging(self) -> bool {
        matches!(self, Self::Percent(level) if level.charging)
    }
    /// The level, for what needs a real percentage: history and forecast.
    pub fn level(self) -> Option<Level> {
        match self {
            Self::Percent(level) => Some(level),
            Self::About(_) => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Mouse,
    Headset,
    Keyboard,
    Controller,
    Speaker,
    Earbuds,
    Watch,
    Other,
}

pub const KINDS: [(Kind, &str); 8] = [
    (Kind::Mouse, "mouse"),
    (Kind::Headset, "headset"),
    (Kind::Keyboard, "keyboard"),
    (Kind::Controller, "controller"),
    (Kind::Speaker, "speaker"),
    (Kind::Earbuds, "earbuds"),
    (Kind::Watch, "watch"),
    (Kind::Other, "other"),
];

impl Kind {
    /// Word used in files.
    pub fn word(self) -> &'static str {
        KINDS[self as usize].1
    }
    pub fn from_word(word: &str) -> Kind {
        KINDS.iter().find(|(_, w)| *w == word).map_or(Kind::Other, |(k, _)| *k)
    }
}

pub fn level(percent: u8, charging: bool) -> Option<Level> {
    (percent <= 100).then_some(Level { percent, charging })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_in_the_order_of_their_words() {
        for (i, (kind, word)) in KINDS.into_iter().enumerate() {
            assert_eq!(kind as usize, i);
            assert_eq!(Kind::from_word(word), kind);
        }
        assert_eq!(Kind::from_word("toaster"), Kind::Other);
    }
}
