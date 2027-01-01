// SPDX-License-Identifier: AGPL-3.0-only
//! When a battery runs out at the pace it is used, counted in calendar days (the PC may be off).
use crate::history::Point;

const DAY: i64 = 1440;
/// A rise this big from the lowest point of a cycle is a recharge; less is measuring noise.
const RECHARGE: i32 = 3;
/// Below this much history a forecast would be a guess.
const MIN_MINUTES: f64 = DAY as f64;
const MIN_DROP: f64 = 4.;
/// Recent days count more: a reading loses half its weight every two weeks.
const HALF_LIFE: f64 = (14 * DAY) as f64;

/// UTC minute when the battery reaches 0, or None while there is not enough history.
/// `current` is the newest reading; `points` may or may not already contain it.
pub fn ends_at(points: &[Point], current: Point) -> Option<i64> {
    if current.level.charging {
        return None;
    }
    let now = current.minute as i64;
    let percent = |p: &Point| p.level.percent as i32;
    // Plain and weighted sums of (minutes, drop).
    let mut total = [0f64; 4];
    // What happened after the lowest point of the cycle: counts only if the level comes back
    // down to it. After a recharge it is thrown away.
    let mut pending = [0f64; 4];
    let mut cycle: Option<(i32, i32, Point)> = None; // first level, lowest level, previous point
    for p in points.iter().filter(|p| (p.minute as i64) < now).chain([&current]) {
        if p.level.charging {
            cycle = None;
            continue;
        }
        let Some((first, low, before)) = cycle else {
            pending = [0.; 4];
            cycle = Some((percent(p), percent(p), *p));
            continue;
        };
        // A climb of three points, or any climb before the first drop, starts a new cycle.
        if percent(p) >= low + RECHARGE || percent(p) > low && first == low {
            pending = [0.; 4];
            cycle = Some((percent(p), percent(p), *p));
            continue;
        }
        let minutes = (p.minute - before.minute) as f64;
        let drop = (percent(&before) - percent(p)) as f64;
        let age = now as f64 - (p.minute as f64 + before.minute as f64) / 2.;
        let weight = 0.5f64.powf(age / HALF_LIFE);
        for (sum, v) in pending.iter_mut().zip([minutes, drop, minutes * weight, drop * weight]) {
            *sum += v;
        }
        if percent(p) <= low {
            for (sum, v) in total.iter_mut().zip(&mut pending) {
                *sum += std::mem::take(v);
            }
        }
        cycle = Some((first, low.min(percent(p)), *p));
    }
    if current.level.percent == 0 {
        return Some(now);
    }
    let [minutes, drop, weighted_minutes, weighted_drop] = total;
    if minutes < MIN_MINUTES || drop < MIN_DROP || weighted_drop <= 0. {
        return None;
    }
    let left = current.level.percent as f64 * weighted_minutes / weighted_drop;
    Some(now + left as i64)
}

fn local_day(minute: i64, offset: i64) -> i64 {
    (minute + offset).div_euclid(DAY)
}

/// Whole calendar days from now to `end` in local time. Never negative.
pub fn days_left(end: i64, now: i64, offset: i64) -> i64 {
    (local_day(end, offset) - local_day(now, offset)).max(0)
}

/// How far the end is, in the steps people use to talk about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Today,
    Tomorrow,
    /// Day of the week, counted from Sunday.
    Day(u8),
    Weeks(i64),
    Months(i64),
    /// More than six months.
    Long,
}

/// Day of the week, from Sunday, `days` after now.
pub fn weekday(now: i64, offset: i64, days: i64) -> u8 {
    // 1970-01-01 was a Thursday.
    (local_day(now, offset) + days + 4).rem_euclid(7) as u8
}

pub fn when(end: i64, now: i64, offset: i64) -> When {
    match days_left(end, now, offset) {
        0 => When::Today,
        1 => When::Tomorrow,
        days @ 2..=6 => When::Day(weekday(now, offset, days)),
        days @ 7..=59 => When::Weeks((days + 3) / 7),
        days @ 60..=180 => When::Months((days + 15) / 30),
        _ => When::Long,
    }
}

/// Day and month of a day counted from 1970-01-01 (Howard Hinnant's civil_from_days).
fn day_month(days: i64) -> (i64, i64) {
    let z = days + 719_468;
    let era_day = z.rem_euclid(146_097);
    let year = (era_day - era_day / 1460 + era_day / 36_524 - era_day / 146_096) / 365;
    let day_of_year = era_day - (365 * year + year / 4 - year / 100);
    let m = (5 * day_of_year + 2) / 153;
    (day_of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 })
}

/// When a level was read, in local time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Read {
    pub days_ago: i64,
    pub day: i64,
    pub month: i64,
    pub hour: i64,
    pub minute: i64,
}

pub fn read_at(minute: i64, now: i64, offset: i64) -> Read {
    let local = local_day(minute, offset);
    let time = (minute + offset).rem_euclid(DAY);
    let (day, month) = day_month(local);
    let days_ago = (local_day(now, offset) - local).max(0);
    Read { days_ago, day, month, hour: time / 60, minute: time % 60 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{battery::Level, history::parse};

    /// Made-up readings: a slow mouse, and a headset seen for a few hours only.
    const MOUSE: &str = "29966400:72;29966460:71;29966520:71;29967960:69;29969400:67;29976341:55";
    const HEADSET: &str = "29974000:40;29974060:40;29974120:39;29974200:39;29974260:38";
    const NOW: i64 = 29976341;
    const BRT: i64 = -180;

    fn at(minute: i64, percent: u8) -> Point {
        Point { minute: minute as u32, level: Level { percent, charging: false } }
    }
    fn days(text: &str, now: Point) -> Option<f64> {
        ends_at(&parse(text), now).map(|e| (e - now.minute as i64) as f64 / DAY as f64)
    }

    #[test]
    fn a_slow_mouse_lasts_weeks() {
        let left = days(MOUSE, at(NOW, 55)).expect("6.9 days and 17% are enough");
        assert!((20.0..25.0).contains(&left), "{left} days");
        let end = NOW + (left * DAY as f64) as i64;
        assert_eq!(when(end, NOW, BRT), When::Weeks(3));
    }

    #[test]
    fn a_few_hours_are_not_a_pace() {
        assert_eq!(days(HEADSET, at(29974300, 38)), None);
    }

    #[test]
    fn hours_with_the_pc_off_count() {
        // 10% in 5 days, seen only twice: 2% a day, so 40% lasts 20 days.
        let left = days("1000:50", at(1000 + 5 * DAY, 40)).unwrap();
        assert!((left - 20.).abs() < 0.1, "{left}");
    }

    #[test]
    fn one_busy_evening_is_not_a_pace() {
        // 20% in three hours is a lot of drop but not a whole day.
        assert_eq!(days("1000:90;1060:83", at(1180, 70)), None);
        // Two quiet days and only 2%: not enough drop.
        assert_eq!(days("1000:90", at(1000 + 2 * DAY, 88)), None);
    }

    #[test]
    fn recharge_starts_a_new_cycle() {
        // 10% a day, a jump to 100% while the PC was off, then 10% a day again.
        let text = format!(
            "1000:50;{}:40;{}:30;{}:100;{}:90",
            1000 + DAY,
            1000 + 2 * DAY,
            1000 + 3 * DAY,
            1000 + 4 * DAY
        );
        let left = days(&text, at(1000 + 5 * DAY, 80)).unwrap();
        assert!((left - 8.).abs() < 0.1, "{left}");
    }

    #[test]
    fn slow_recharge_is_not_noise() {
        // The mouse never says it is charging: it climbs 1% at a time.
        let mut points = parse(&format!("1000:50;{}:30", 1000 + 2 * DAY));
        let start = 1000 + 2 * DAY;
        for i in 1..=70 {
            points.push(at(start + i * 2, 30 + i as u8));
        }
        let left = ends_at(&points, at(start + 140 + DAY, 90)).unwrap() - (start + 140 + DAY);
        assert!((left as f64 / DAY as f64 - 9.).abs() < 0.2, "{left}");
    }

    #[test]
    fn small_bounce_does_not_split_the_cycle() {
        let text = format!("1000:50;{}:44;{}:45;{}:46", 1000 + DAY, 1010 + DAY, 1020 + DAY);
        let left = days(&text, at(1000 + 2 * DAY, 40)).unwrap();
        assert!((left - 8.).abs() < 0.1, "{left}");
    }

    #[test]
    fn time_on_the_charger_does_not_count() {
        let text = format!("1000:50;{}:40;{}:40c;{}:100c", 1000 + DAY, 1001 + DAY, 1000 + 9 * DAY);
        let left = days(&text, at(1000 + 10 * DAY, 100)).unwrap();
        assert!((left - 10.).abs() < 0.8, "{left}");
    }

    #[test]
    fn recent_days_weigh_more() {
        // A month at 1% a day, then five days at 8% a day.
        let text = format!("1000:90;{}:60", 1000 + 30 * DAY);
        let left = days(&text, at(1000 + 35 * DAY, 20)).unwrap();
        let plain = 20. / (70. / 35.);
        assert!(left < plain * 0.8, "{left} should be well under {plain}");
    }

    #[test]
    fn charging_or_empty() {
        let charging = Point { minute: NOW as u32, level: Level { percent: 45, charging: true } };
        assert_eq!(ends_at(&parse(MOUSE), charging), None);
        assert_eq!(ends_at(&parse(MOUSE), at(NOW, 0)), Some(NOW));
        assert_eq!(ends_at(&[], at(NOW, 45)), None);
    }

    #[test]
    fn distance_of_the_end() {
        // NOW is a Tuesday, 18:41.
        for (minutes, expected) in [
            (-600, When::Today),
            (0, When::Today),
            (5 * 60, When::Today),
            (6 * 60, When::Tomorrow),
            (2 * DAY, When::Day(4)),
            (4 * DAY, When::Day(6)),
            (6 * DAY, When::Day(1)),
            (7 * DAY, When::Weeks(1)),
            (10 * DAY, When::Weeks(1)),
            (12 * DAY, When::Weeks(2)),
            (21 * DAY, When::Weeks(3)),
            (56 * DAY, When::Weeks(8)),
            (75 * DAY, When::Months(3)),
            (400 * DAY, When::Long),
        ] {
            assert_eq!(when(NOW + minutes, NOW, BRT), expected, "{minutes}");
        }
        assert_eq!(days_left(NOW + 6 * 60, NOW, BRT), 1);
        assert_eq!(days_left(NOW - 9 * DAY, NOW, BRT), 0);
    }

    #[test]
    fn last_reading() {
        let read = |minute, now, offset| {
            let r = read_at(minute, now, offset);
            (r.days_ago, r.day, r.month, r.hour, r.minute)
        };
        assert_eq!(read(NOW, NOW, BRT), (0, 29, 12, 18, 41));
        assert_eq!(read(NOW - 19 * 60, NOW, BRT), (1, 28, 12, 23, 41));
        assert_eq!(read(29968212, NOW, BRT), (5, 24, 12, 3, 12));
        let (_, day, month, hour, minute) = read(0, NOW, 0);
        assert_eq!((day, month, hour, minute), (1, 1, 0, 0));
    }
}
