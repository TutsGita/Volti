// SPDX-License-Identifier: AGPL-3.0-only
//! Decides when to warn. One limit per device, plus a fixed one that interrupts games.
use crate::{
    battery::{Level, Reading, Step},
    phrase::Device,
};
use std::collections::HashMap;

pub const CRITICAL: u8 = 5;
/// The level has to climb this far above the limit before the same warning can fire again.
const REARM: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Stage {
    #[default]
    Fine,
    Low,
    Critical,
}

/// Controllers that only tell four steps have no limit to choose.
pub fn stage(reading: Reading, limit: u8) -> Stage {
    match reading {
        Reading::Percent(l) if l.charging || l.percent > limit.max(CRITICAL) => Stage::Fine,
        Reading::Percent(l) if l.percent > CRITICAL => Stage::Low,
        Reading::About(Step::Medium | Step::Full) => Stage::Fine,
        Reading::About(Step::Low) => Stage::Low,
        _ => Stage::Critical,
    }
}

/// The stage once small changes of level are left out.
fn settled(reading: Reading, limit: u8) -> Stage {
    match reading {
        Reading::Percent(l) => {
            stage(Reading::Percent(Level { percent: l.percent.saturating_sub(REARM), ..l }), limit)
        }
        Reading::About(Step::Full) => Stage::Fine,
        Reading::About(_) => Stage::Critical,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Notice {
    pub device: Device,
    pub reading: Reading,
    pub stage: Stage,
}

#[derive(Default)]
pub struct Alerts {
    told: HashMap<Device, Stage>,
    /// A common warning is waiting for the game or presentation to end.
    pub waiting: bool,
}

impl Alerts {
    /// `live` holds device, current reading and limit. `busy` means a full-screen game or
    /// presentation.
    pub fn update(
        &mut self,
        live: &[(Device, Reading, u8)],
        enabled: bool,
        busy: bool,
    ) -> Vec<Notice> {
        self.waiting = false;
        if !enabled {
            // Turning warnings back on must tell what is low by then.
            self.told.clear();
            return vec![];
        }
        let mut notices = vec![];
        for &(device, reading, limit) in live {
            let now = stage(reading, limit);
            let told = self.told.entry(device).or_default();
            if now > *told {
                if now == Stage::Low && busy {
                    self.waiting = true;
                    continue;
                }
                notices.push(Notice { device, reading, stage: now });
                *told = now;
            } else {
                // Rearm only when clearly above the limit, so 21-22-21 does not repeat.
                *told = (*told).min(settled(reading, limit));
            }
        }
        notices.sort_by_key(|n| (std::cmp::Reverse(n.stage), n.reading.percent()));
        notices
    }

    /// Windows had no icon to hang the warning on: tries again in the next round.
    pub fn not_shown(&mut self, device: Device) {
        self.told.remove(&device);
    }

    /// The limit moved while its owner was looking at the level: no need to repeat it.
    pub fn seen(&mut self, device: Device, reading: Reading, limit: u8) {
        self.told.insert(device, stage(reading, limit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: [u8; 2] = [21, 20];
    fn on(percent: u8) -> Option<Reading> {
        Some(Reading::Percent(Level { percent, charging: false }))
    }
    fn charging(percent: u8) -> Option<Reading> {
        Some(Reading::Percent(Level { percent, charging: true }))
    }
    fn live(levels: [Option<Reading>; 2], limits: [u8; 2]) -> Vec<(Device, Reading, u8)> {
        (0..2).filter_map(|i| Some((Device(i as u16), levels[i]?, limits[i]))).collect()
    }
    fn told(a: &mut Alerts, mouse: Option<Reading>, headset: Option<Reading>) -> Vec<(u16, u8)> {
        a.update(&live([mouse, headset], LIMITS), true, false)
            .iter()
            .map(|n| (n.device.0, n.reading.percent()))
            .collect()
    }

    #[test]
    fn a_warning_that_could_not_be_shown_comes_back() {
        let mut a = Alerts::default();
        assert_eq!(told(&mut a, on(20), None), [(0, 20)]);
        a.not_shown(Device(0));
        assert_eq!(told(&mut a, on(20), None), [(0, 20)]);
        assert_eq!(told(&mut a, on(20), None), []);
    }

    #[test]
    fn warns_once_at_the_limit_and_once_at_five() {
        let mut a = Alerts::default();
        assert!(told(&mut a, on(22), None).is_empty());
        assert_eq!(told(&mut a, on(21), None), [(0, 21)]);
        assert!(told(&mut a, on(21), None).is_empty());
        assert!(told(&mut a, on(6), None).is_empty());
        assert_eq!(told(&mut a, on(5), None), [(0, 5)]);
        assert!(told(&mut a, on(4), None).is_empty());
    }

    #[test]
    fn bouncing_around_the_limit_does_not_repeat() {
        let mut a = Alerts::default();
        assert_eq!(told(&mut a, on(21), None).len(), 1);
        for p in [22, 21, 23, 21] {
            assert!(told(&mut a, on(p), None).is_empty(), "{p}");
        }
        assert!(told(&mut a, on(24), None).is_empty());
        assert_eq!(told(&mut a, on(21), None).len(), 1);
        // Same around the fixed limit.
        assert_eq!(told(&mut a, on(5), None).len(), 1);
        assert!(told(&mut a, on(6), None).is_empty());
        assert!(told(&mut a, on(5), None).is_empty());
    }

    #[test]
    fn four_steps_warn_at_low_and_again_at_empty() {
        let mut a = Alerts::default();
        let mut say = |step| told(&mut a, Some(Reading::About(step)), None).len();
        assert_eq!(say(Step::Medium), 0);
        assert_eq!(say(Step::Low), 1);
        assert_eq!(say(Step::Medium), 0);
        assert_eq!(say(Step::Low), 0, "going back and forth does not repeat");
        assert_eq!(say(Step::Empty), 1);
        assert_eq!(say(Step::Low), 0);
        assert_eq!(say(Step::Empty), 0);
        assert_eq!(say(Step::Full), 0);
        assert_eq!(say(Step::Low), 1, "new batteries");
    }

    #[test]
    fn charging_never_warns_and_rearms() {
        let mut a = Alerts::default();
        assert!(told(&mut a, None, charging(3)).is_empty());
        assert_eq!(told(&mut a, None, on(18)), [(1, 18)]);
        assert!(told(&mut a, None, charging(19)).is_empty());
        assert_eq!(told(&mut a, None, on(19)), [(1, 19)]);
    }

    #[test]
    fn both_low_together_are_both_told() {
        let mut a = Alerts::default();
        assert_eq!(told(&mut a, on(15), on(4)), [(1, 4), (0, 15)]);
    }

    #[test]
    fn turning_warnings_back_on_tells_once() {
        let mut a = Alerts::default();
        let low = live([on(15), on(18)], LIMITS);
        assert!(a.update(&low, false, false).is_empty());
        assert_eq!(told(&mut a, on(15), on(18)).len(), 2);
        assert!(told(&mut a, on(15), on(18)).is_empty());
        // Off and on again with the battery still low: tells once more.
        a.update(&low, false, false);
        assert_eq!(told(&mut a, on(15), on(18)).len(), 2);
    }

    #[test]
    fn common_warning_waits_for_the_game_to_end() {
        let mut a = Alerts::default();
        assert!(a.update(&live([on(20), None], LIMITS), true, true).is_empty());
        assert!(a.waiting);
        assert!(a.update(&live([on(19), None], LIMITS), true, true).is_empty());
        assert_eq!(told(&mut a, on(19), None), [(0, 19)]);
        assert!(!a.waiting);
        assert!(told(&mut a, on(19), None).is_empty());
    }

    #[test]
    fn five_percent_interrupts_the_game() {
        let mut a = Alerts::default();
        let notices = a.update(&live([on(20), on(5)], LIMITS), true, true);
        let expected =
            Notice { device: Device(1), reading: on(5).unwrap(), stage: Stage::Critical };
        assert_eq!(notices, [expected]);
        assert!(a.waiting);
        assert_eq!(told(&mut a, on(20), on(5)), [(0, 20)]);
    }

    #[test]
    fn waiting_is_forgotten_when_charged_during_the_game() {
        let mut a = Alerts::default();
        a.update(&live([on(20), None], LIMITS), true, true);
        assert!(a.update(&live([charging(20), None], LIMITS), true, true).is_empty());
        assert!(!a.waiting);
    }

    #[test]
    fn a_silent_device_keeps_its_state() {
        let mut a = Alerts::default();
        assert_eq!(told(&mut a, None, on(18)).len(), 1);
        assert!(told(&mut a, None, None).is_empty());
        assert!(told(&mut a, None, on(18)).is_empty());
    }

    #[test]
    fn moving_the_limit_above_the_level_does_not_warn() {
        let mut a = Alerts::default();
        assert!(a.update(&live([on(45), None], [21, 20]), true, false).is_empty());
        a.seen(Device(0), on(45).unwrap(), 50);
        assert!(a.update(&live([on(45), None], [50, 20]), true, false).is_empty());
        assert_eq!(a.update(&live([on(5), None], [50, 20]), true, false).len(), 1);
    }

    #[test]
    fn limit_at_five_warns_only_once() {
        let mut a = Alerts::default();
        assert_eq!(a.update(&live([on(5), None], [5, 5]), true, false).len(), 1);
        assert!(a.update(&live([on(4), None], [5, 5]), true, false).is_empty());
    }
}
