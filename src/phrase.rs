// SPDX-License-Identifier: AGPL-3.0-only
//! The line on top of the window (what to do, or that everything is fine) and the one under
//! each device.
use crate::{alerts, battery::*, forecast, lang::Lang};

/// Number of a device inside the program. It stays the same while the program runs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Device(pub u16);

/// What is known about one device right now.
#[derive(Clone, PartialEq, Debug)]
pub struct Status {
    pub device: Device,
    pub kind: Kind,
    /// The name its owner gave, or the model.
    pub name: String,
    /// Last known level and the UTC minute it was read.
    pub last: Option<(Reading, i64)>,
    /// The device answered recently. Otherwise `last` is old and must be shown as such.
    pub live: bool,
    /// It was found, but its battery cannot be read.
    pub mute: bool,
    pub limit: u8,
    /// Shown beside the clock.
    pub tray: bool,
    pub ends: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Clock {
    pub now: i64,
    pub offset: i64,
    pub lang: Lang,
}

impl Clock {
    pub fn until(&self, end: i64) -> String {
        self.lang.until(forecast::when(end, self.now, self.offset))
    }
}

/// How soon to charge. Smaller is sooner.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Urgency {
    Now,
    Today,
    /// Days ahead, two to six, and the day of the week.
    Before(i64, u8),
    Soon,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Headline {
    pub text: String,
    /// The same with the kind of device in place of its name, for when the name does not fit.
    pub short: String,
    /// It asks for something to be done.
    pub urgent: bool,
}

pub fn headline(all: &[Status], clock: &Clock) -> Headline {
    let lang = clock.lang;
    let first = all.iter().filter_map(|s| urgency(s, clock)).min();
    let Some(first) = first else {
        let words = lang.words();
        let text = if all.is_empty() {
            words.none_found
        } else if all.iter().any(|s| s.live) {
            words.all_good
        } else {
            words.none_on
        };
        return Headline { text: text.into(), short: text.into(), urgent: false };
    };
    let same: Vec<&Status> = all.iter().filter(|s| urgency(s, clock) == Some(first)).collect();
    let (long, short) = match same[..] {
        [one] => (lang.the(one.kind, Some(&one.name)), lang.the(one.kind, None)),
        _ => (lang.devices(same.len()), lang.devices(same.len())),
    };
    Headline { text: lang.charge(&long, first), short: lang.charge(&short, first), urgent: true }
}

/// Line under the device name.
pub fn deadline(s: &Status, clock: &Clock) -> String {
    let words = clock.lang.words();
    match (s.last, s.live, s.ends) {
        _ if s.mute => words.cannot_read.into(),
        (None, ..) => words.never_read.into(),
        (Some((_, at)), false, _) => {
            clock.lang.read(forecast::read_at(at, clock.now, clock.offset))
        }
        (Some((reading, _)), ..) if reading.charging() => words.charging.into(),
        (Some((Reading::About(_), _)), ..) => words.about.into(),
        (_, _, Some(end)) => clock.until(end),
        _ => words.learning.into(),
    }
}

/// The device has to be charged: the top line asks for it and its drawing turns red.
pub fn due(s: &Status, clock: &Clock) -> bool {
    s.live && urgency(s, clock).is_some()
}

/// An older low level no longer asks for a charge: it may have been charged far from this PC.
const OLD_MINUTES: i64 = 1440;

fn urgency(s: &Status, clock: &Clock) -> Option<Urgency> {
    let (reading, at) = s.last?;
    let stage = alerts::stage(reading, s.limit);
    let low = stage != alerts::Stage::Fine;
    if reading.charging() {
        return None;
    }
    // An old reading says nothing about the pace: the device was off.
    if !s.live {
        return (low && clock.now - at <= OLD_MINUTES).then_some(Urgency::Today);
    }
    if stage == alerts::Stage::Critical && reading.percent() <= alerts::CRITICAL {
        return Some(Urgency::Now);
    }
    let days = s.ends.map(|end| forecast::days_left(end, clock.now, clock.offset));
    match days {
        Some(0) => Some(Urgency::Today),
        // What lasts a day or two would be red all the time.
        _ if !low => None,
        None | Some(1) => Some(Urgency::Today),
        Some(days @ 2..=6) => {
            Some(Urgency::Before(days, forecast::weekday(clock.now, clock.offset, days)))
        }
        _ => Some(Urgency::Soon),
    }
}

/// What needs a charge first, then the lowest level; what is off goes last.
pub fn order(all: &mut [Status], clock: &Clock) {
    all.sort_by_key(|s| {
        let urgency = urgency(s, clock);
        let percent = s.last.map_or(101, |(r, _)| r.percent());
        (urgency.is_none(), urgency, !s.live, percent, s.device)
    });
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub const DAY: i64 = 1440;
    /// A Tuesday, 18:41.
    pub const CLOCK: Clock = Clock { now: 29976341, offset: -180, lang: Lang::Pt };
    use Kind::*;

    pub fn live(kind: Kind, percent: u8, days: Option<i64>) -> Status {
        let names = [
            "M800 Mini",
            "Quantum 650",
            "G915 TKL",
            "Controle",
            "Flip 6",
            "Galaxy Buds2",
            "Watch",
            "X",
        ];
        Status {
            device: Device(kind as u16),
            kind,
            name: names[kind as usize].into(),
            last: Some((Reading::Percent(Level { percent, charging: false }), CLOCK.now)),
            live: true,
            mute: false,
            limit: 20,
            tray: true,
            ends: days.map(|d| CLOCK.now + d * DAY),
        }
    }
    pub fn charging(kind: Kind, percent: u8) -> Status {
        let reading = Reading::Percent(Level { percent, charging: true });
        Status { last: Some((reading, CLOCK.now)), ..live(kind, percent, None) }
    }
    pub fn off(kind: Kind, percent: u8, ago: i64) -> Status {
        let reading = Reading::Percent(Level { percent, charging: false });
        Status {
            last: Some((reading, CLOCK.now - ago)),
            live: false,
            ..live(kind, percent, Some(0))
        }
    }
    pub fn never(kind: Kind) -> Status {
        Status { last: None, live: false, ..live(kind, 0, None) }
    }
    pub fn about(step: Step) -> Status {
        Status { last: Some((Reading::About(step), CLOCK.now)), ..live(Controller, 0, None) }
    }
    /// The top line; the tests about urgency also check that it is marked as such.
    fn say(all: &[Status]) -> String {
        let line = headline(all, &CLOCK);
        assert_eq!(line.urgent, line.text.starts_with("Carregue"), "{line:?}");
        line.text
    }

    #[test]
    fn says_what_to_charge() {
        let slow = live(Mouse, 45, Some(21));
        assert_eq!(say(&[live(Headset, 26, Some(0)), slow.clone()]), "Carregue o Quantum 650 hoje");
        assert_eq!(say(&[live(Keyboard, 12, None), slow]), "Carregue o G915 TKL hoje");
        let fine = live(Headset, 80, Some(4));
        assert_eq!(say(&[fine, live(Mouse, 5, Some(2))]), "Carregue o M800 Mini agora");
        assert_eq!(say(&[charging(Headset, 12), live(Speaker, 9, None)]), "Carregue a Flip 6 hoje");
        assert_eq!(say(&[off(Headset, 12, 1200)]), "Carregue o Quantum 650 hoje");
        assert_eq!(say(&[about(Step::Low)]), "Carregue o Controle hoje");
        assert_eq!(say(&[about(Step::Empty)]), "Carregue o Controle agora");
    }

    #[test]
    fn an_old_low_level_is_forgotten_after_a_day() {
        assert_eq!(say(&[off(Headset, 12, 1441)]), "Nenhum aparelho ligado");
    }

    #[test]
    fn a_long_name_gives_way_to_the_kind() {
        let mut keyboard = live(Keyboard, 4, None);
        keyboard.name = "Teclado da mesa do escritório".into();
        assert_eq!(headline(&[keyboard], &CLOCK).short, "Carregue o teclado agora");
    }

    #[test]
    fn low_but_slow_battery_is_not_urgent() {
        let fine = live(Headset, 80, Some(4));
        let say = |days| say(&[fine.clone(), live(Mouse, 18, Some(days))]);
        assert_eq!(say(9), "Carregue o M800 Mini nos próximos dias");
        assert_eq!(say(2), "Carregue o M800 Mini até quinta");
    }

    #[test]
    fn several_low() {
        let low = live(Headset, 15, Some(0));
        let two = |other: Status| say(&[low.clone(), other]);
        assert_eq!(two(live(Mouse, 10, Some(1))), "Carregue 2 aparelhos hoje");
        assert_eq!(two(live(Mouse, 18, Some(9))), "Carregue o Quantum 650 hoje");
        assert_eq!(two(live(Mouse, 3, None)), "Carregue o M800 Mini agora");
        let three = [low.clone(), about(Step::Low), off(Keyboard, 9, 30)];
        assert_eq!(say(&three), "Carregue 3 aparelhos hoje");
    }

    #[test]
    fn nothing_to_do() {
        let slow = live(Mouse, 45, Some(21));
        for other in [
            live(Headset, 80, None),
            off(Headset, 80, 1200),
            never(Headset),
            charging(Headset, 12),
            about(Step::Medium),
        ] {
            assert_eq!(say(&[other, slow.clone()]), "Tudo certo");
        }
        assert_eq!(say(&[]), "Nenhum aparelho encontrado");
        assert_eq!(say(&[never(Headset), off(Mouse, 45, 1200)]), "Nenhum aparelho ligado");
    }

    #[test]
    fn red_means_what_the_top_line_asks() {
        assert!(due(&live(Headset, 26, Some(0)), &CLOCK), "ends today, even above the limit");
        assert!(!due(&live(Watch, 47, Some(1)), &CLOCK), "a watch lasts one day, every day");
        assert!(due(&live(Watch, 15, Some(1)), &CLOCK), "under the limit");
        assert!(due(&live(Mouse, 18, Some(9)), &CLOCK), "under the limit");
        assert!(due(&about(Step::Low), &CLOCK));
        assert!(!due(&about(Step::Medium), &CLOCK));
        assert!(!due(&live(Mouse, 45, Some(21)), &CLOCK));
        assert!(!due(&charging(Headset, 12), &CLOCK), "already charging");
        assert!(!due(&off(Headset, 12, 1200), &CLOCK), "an old level stays grey");
    }

    #[test]
    fn line_under_the_name() {
        let say = |s: Status| deadline(&s, &CLOCK);
        assert_eq!(say(live(Mouse, 45, Some(21))), "cerca de 3 semanas");
        assert_eq!(say(live(Mouse, 45, None)), "previsão após 1 dia de uso");
        assert_eq!(say(charging(Headset, 45)), "carregando");
        assert_eq!(say(off(Headset, 26, 1200)), "lido ontem, 22:41");
        assert_eq!(say(off(Headset, 26, 20)), "lido às 18:21");
        assert_eq!(say(never(Headset)), "sem leitura ainda");
        assert_eq!(say(about(Step::Medium)), "nível aproximado");
        let mute = Status { mute: true, ..never(Headset) };
        assert_eq!(say(mute), "o Volti ainda não lê a bateria dele");
    }

    #[test]
    fn what_needs_a_charge_comes_first() {
        let mut all = vec![
            off(Headset, 3, 3000),
            live(Mouse, 80, None),
            live(Keyboard, 18, Some(9)),
            about(Step::Medium),
            live(Speaker, 4, None),
            never(Watch),
        ];
        order(&mut all, &CLOCK);
        let kinds: Vec<Kind> = all.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Speaker, Keyboard, Controller, Mouse, Headset, Watch]);
    }
}
