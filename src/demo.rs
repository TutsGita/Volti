// SPDX-License-Identifier: AGPL-3.0-only
//! Sample devices, for screenshots and screen tests: `cargo run --features demo -- --devices 5`.
//! With `--late 3` they only show up after three seconds.
use crate::{
    battery::{Kind, Level, Reading, Step},
    board::{Board, Link, Seen, Source},
    settings,
    store::{self, Record},
};
use std::{path::Path, sync::Arc, time::Duration};

/// Model, kind, level now and days the battery still lasts. None is a level in steps.
const SAMPLES: [(&str, Kind, u8, Option<f64>); 12] = [
    ("Logitech G915 TKL", Kind::Keyboard, 12, Some(0.2)),
    ("DELUX M800 Mini", Kind::Mouse, 39, Some(15.)),
    ("", Kind::Controller, 0, None),
    ("Galaxy Buds2 Pro", Kind::Earbuds, 82, Some(3.)),
    ("JBL Quantum 650", Kind::Headset, 89, Some(5.)),
    ("JBL Flip 6", Kind::Speaker, 64, Some(9.)),
    ("Logitech MX Master 3", Kind::Mouse, 70, Some(40.)),
    ("DualSense", Kind::Controller, 55, Some(2.)),
    ("Keychron K2", Kind::Keyboard, 91, Some(70.)),
    ("Galaxy Watch6", Kind::Watch, 47, Some(1.)),
    ("WH-1000XM4", Kind::Headset, 60, Some(12.)),
    ("MX Keys", Kind::Keyboard, 33, Some(25.)),
];

fn argument(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

fn samples() -> impl Iterator<Item = (String, &'static (&'static str, Kind, u8, Option<f64>))> {
    let n = argument("--devices").and_then(|n| n.parse().ok()).unwrap_or(5);
    SAMPLES
        .iter()
        .take(n)
        .enumerate()
        .map(|(i, s)| (if s.3.is_some() { format!("demo:{i}") } else { "xinput:1".into() }, s))
}

/// A month of use for each device, so that every one has a forecast.
pub fn write(folder: &Path, now: i64) {
    let _ = std::fs::remove_dir_all(folder);
    if argument("--late").is_some() {
        return;
    }
    for (id, &(name, kind, percent, days)) in samples() {
        let Some(days) = days else { continue };
        let pace = percent as f64 / days;
        // Backwards from now: a battery that is charged again every time it gets to 20%.
        let length = (80. / pace).clamp(4., 25.);
        let points = (0..=60)
            .map(|i| {
                let back = length * (1. - i as f64 / 60.);
                let level = 20. + (percent as f64 - 20. + pace * back).rem_euclid(80.);
                let level = if i == 60 { percent as f64 } else { level.round() };
                format!("{}:{level}", now - (back * 1440.) as i64)
            })
            .collect::<Vec<_>>();
        let points = crate::history::parse(&points.join(";"));
        let hash = settings::hash(id.as_bytes());
        let record = Record { id, name: name.into(), kind, icon: 0, points };
        let _ = store::save(&store::file(folder, &hash), &record);
    }
}

pub fn start(board: &Arc<Board>) {
    let Some(late) = argument("--late").and_then(|n| n.parse().ok()) else { return fill(board) };
    board.finish(0);
    board.finish(1);
    let board = board.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(late));
        fill(&board);
    });
}

fn fill(board: &Board) {
    for (id, &(name, kind, percent, days)) in samples() {
        let reading = match days {
            Some(_) => Reading::Percent(Level { percent, charging: false }),
            None => Reading::About(Step::Medium),
        };
        board.report(Seen {
            id,
            name: name.into(),
            kind,
            source: Source::Receiver,
            link: Link::Answering,
            reading: Some((reading, crate::seconds())),
        });
    }
    board.finish(0);
    board.finish(1);
}
