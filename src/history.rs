// SPDX-License-Identifier: AGPL-3.0-only
//! Battery levels over the last months.
//! Same text format as Volti 1.x: "minute:percent[c];...", minutes since 1970 UTC, c = charging.
use crate::{battery::Level, json::Json};

/// The forecast looks back weeks; Volti 1.x kept only seven days.
pub const KEEP_MINUTES: i64 = 90 * 1440;
pub const MAX_POINTS: usize = 4096;
/// A flat level is marked again after this long, so the file says when the device was last seen.
const FLAT_MINUTES: i64 = 15;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Point {
    pub minute: u32,
    pub level: Level,
}

pub fn parse(text: &str) -> Vec<Point> {
    let mut points: Vec<Point> = text
        .split(';')
        .filter_map(|item| {
            let (minute, level) = item.trim().split_once(':')?;
            let (level, charging) = match level.strip_suffix('c') {
                Some(level) => (level, true),
                None => (level, false),
            };
            let minute = minute.parse().ok().filter(|m| *m > 0)?;
            let percent = level.parse().ok().filter(|p| *p <= 100)?;
            Some(Point { minute, level: Level { percent, charging } })
        })
        .collect();
    points.sort_by_key(|p| p.minute);
    points
}

pub fn encode(points: &[Point]) -> String {
    let mut out = String::with_capacity(points.len() * 13);
    for p in points {
        if !out.is_empty() {
            out.push(';');
        }
        let mark = if p.level.charging { "c" } else { "" };
        out.push_str(&format!("{}:{}{mark}", p.minute, p.level.percent));
    }
    out
}

/// Devices and readings in the battery-log.json of Volti 1.x. Never writes to it.
pub fn from_old_log(text: &str) -> Vec<(String, Vec<Point>)> {
    let Some(log) = Json::parse(text) else { return vec![] };
    log.fields()
        .iter()
        .map(|(id, points)| (id.clone(), parse(points.text().unwrap_or_default())))
        .filter(|(_, points)| !points.is_empty())
        .collect()
}

/// Adds a reading. Returns true when the file needs saving.
pub fn record(points: &mut Vec<Point>, minute: i64, level: Level) -> bool {
    // A few points far in the future come from a wrong clock and would block every new reading.
    // When most of a real history is there, the clock is the one that is wrong right now.
    let future = |p: &Point| p.minute as i64 > minute + 1440;
    let ahead = points.iter().filter(|p| future(p)).count();
    if points.len() >= 10 && ahead * 2 > points.len() {
        return false;
    }
    points.retain(|p| !future(p));
    let now = minute as u32;
    if let Some(last) = points.last().copied() {
        let same = last.level == level;
        if now < last.minute || same && now - last.minute < FLAT_MINUTES as u32 {
            return false;
        }
        let run = points.len() > 1 && points[points.len() - 2].level == level;
        if same && run || now == last.minute {
            points.pop();
        }
    }
    points.push(Point { minute: now, level });
    let oldest = minute - KEEP_MINUTES;
    let stale = points.iter().take_while(|p| (p.minute as i64) < oldest).count();
    points.drain(..stale.max(points.len().saturating_sub(MAX_POINTS)));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(minute: u32, percent: u8, charging: bool) -> Point {
        Point { minute, level: Level { percent, charging } }
    }

    #[test]
    fn text_round_trip() {
        let points = vec![p(29968023, 59, false), p(29968107, 58, false), p(29968110, 60, true)];
        assert_eq!(encode(&points), "29968023:59;29968107:58;29968110:60c");
        assert_eq!(parse(&encode(&points)), points);
    }

    #[test]
    fn damaged_text_keeps_the_good_points() {
        assert_eq!(
            parse("x;29968023:59;:4;29968024:101;29968022:50;29968025:;-3:9;29968026:7c;29968030"),
            vec![p(29968022, 50, false), p(29968023, 59, false), p(29968026, 7, true)]
        );
        assert!(parse("").is_empty());
    }

    #[test]
    fn imports_the_old_log() {
        let json = r#"{"mouse":"29968187:57;29976341:45","receiver:\\\\?\\HID#A&B":"29968023:27;29968107:26c","x":""}"#;
        assert_eq!(
            from_old_log(json),
            vec![
                ("mouse".into(), vec![p(29968187, 57, false), p(29976341, 45, false)]),
                (
                    r"receiver:\\?\HID#A&B".into(),
                    vec![p(29968023, 27, false), p(29968107, 26, true)]
                ),
            ]
        );
        assert!(from_old_log("").is_empty());
        assert!(from_old_log(r#"{"mouse":"29968187:57"#).is_empty());
        assert!(from_old_log(r#"{"mouse":7}"#).is_empty());
    }

    #[test]
    fn flat_level_keeps_only_its_first_and_last_minute() {
        let flat = Level { percent: 58, charging: false };
        let mut points = vec![];
        assert!(record(&mut points, 1000, flat));
        assert!(!record(&mut points, 1000, flat));
        assert!(!record(&mut points, 1014, flat));
        assert!(record(&mut points, 1015, flat));
        assert!(record(&mut points, 1030, flat));
        assert_eq!(points, vec![p(1000, 58, false), p(1030, 58, false)]);
        assert!(record(&mut points, 1031, Level { percent: 57, charging: false }));
        assert!(record(&mut points, 1032, Level { percent: 57, charging: true }));
        assert_eq!(points.len(), 4);
        // The clock went back: ignore the reading instead of breaking the order.
        assert!(!record(&mut points, 900, flat));
        assert_eq!(points.len(), 4);
    }

    #[test]
    fn recovers_from_a_clock_set_years_ahead() {
        let level = Level { percent: 50, charging: false };
        let mut points = vec![p(1000, 60, false), p(90_000_000, 55, false)];
        assert!(record(&mut points, 2000, level));
        assert_eq!(points, vec![p(1000, 60, false), p(2000, 50, false)]);
    }

    #[test]
    fn a_clock_days_behind_does_not_erase_the_history() {
        let mut points: Vec<Point> =
            (0..40).map(|i| p(100_000 + i * 60, 90 - i as u8, false)).collect();
        let before = points.clone();
        assert!(!record(&mut points, 50_000, Level { percent: 50, charging: false }));
        assert_eq!(points, before);
        // The clock is right again.
        assert!(record(&mut points, 103_000, Level { percent: 49, charging: false }));
        assert_eq!(points.len(), 41);
    }

    #[test]
    fn keeps_ninety_days_and_a_bounded_number_of_points() {
        let mut points = vec![p(1000, 90, false)];
        record(&mut points, 1000 + KEEP_MINUTES, Level { percent: 80, charging: false });
        assert_eq!(points.len(), 2);
        record(&mut points, 1001 + KEEP_MINUTES, Level { percent: 79, charging: false });
        assert_eq!(points.len(), 2);
        let mut many = vec![];
        for i in 0..5000u32 {
            record(&mut many, 10 + i as i64, Level { percent: (i % 100) as u8, charging: false });
        }
        assert_eq!(many.len(), MAX_POINTS);
        assert_eq!(many.last().unwrap().minute, 5009);
    }
}
