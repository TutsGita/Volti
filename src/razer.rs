// SPDX-License-Identifier: AGPL-3.0-only
//! Razer devices, through the logs that Synapse 3 and 4 leave on this PC. Log formats documented
//! by LeonardoVidolin/razer-battery-widget. See THIRD_PARTY_NOTICES.md.
use crate::{battery::Level, json::Json};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// A line older than this says nothing about now.
const FRESH_SECONDS: i64 = 15 * 60;
const TAIL: u64 = 512 * 1024;

#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub level: Level,
}

/// Unix seconds of a log date. Without a zone it is the local time, `offset` minutes from UTC.
fn stamp(text: &str, offset: i64) -> Option<i64> {
    let text = text.trim();
    let (date, time) = text.split_once([' ', 'T'])?;
    let numbers = |text: &str, marks: &[char]| -> Option<[i64; 3]> {
        let parts: Vec<i64> = text.split(marks).map(|n| n.parse().ok()).collect::<Option<_>>()?;
        parts.try_into().ok()
    };
    let [year, month, day] = numbers(date, &['-', '/'])?;
    let clock = time.get(..8)?;
    let [hour, minute, second] = numbers(clock, &[':'])?;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..24).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    let zone = time[8..].trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','));
    let offset = match zone.chars().next() {
        None => offset,
        Some('Z') => 0,
        Some(sign @ ('+' | '-')) => {
            let (h, m) = zone[1..].split_once(':')?;
            let minutes = h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?;
            if sign == '+' {
                minutes
            } else {
                -minutes
            }
        }
        Some(_) => return None,
    };
    // Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    let y = if month <= 2 { year - 1 } else { year };
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + day_of_year - 719_468;
    Some(days * 86400 + hour * 3600 + minute * 60 + second - offset * 60)
}

fn recent(text: &str, now: i64, offset: i64) -> bool {
    stamp(text, offset).is_some_and(|t| t >= now - FRESH_SECONDS && t <= now + 60)
}

/// The newest snapshot of Synapse 4. None when the log has no recent one.
pub fn parse_4(log: &str, now: i64, offset: i64) -> Option<Vec<Found>> {
    log.lines().rev().find_map(|line| {
        let (before, json) = line.split_once("connectingDeviceData: ")?;
        let (date, _) = before.strip_prefix('[')?.split_once(']')?;
        if !recent(date, now, offset) {
            return None;
        }
        let snapshot = Json::parse(json)?;
        let devices = match &snapshot {
            Json::List(devices) => devices.as_slice(),
            Json::Object(_) => std::slice::from_ref(&snapshot),
            _ => return None,
        };
        let mut found: Vec<Found> = vec![];
        for device in devices.iter().filter_map(device_4) {
            found.retain(|f| f.id != device.id);
            found.push(device);
        }
        found.sort_by(|a, b| a.id.cmp(&b.id));
        Some(found)
    })
}

/// Text or number of a field, as text.
fn field(json: &Json, key: &str) -> Option<String> {
    match json.get(key)? {
        Json::Text(text) => Some(text.trim().into()),
        Json::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|text| !text.is_empty())
}

fn device_4(device: &Json) -> Option<Found> {
    let off = matches!(device.get("isConnected"), Some(Json::Bool(false)))
        || field(device, "isConnected").is_some_and(|v| v.eq_ignore_ascii_case("false"));
    if off {
        return None;
    }
    let power = device.get("powerStatus")?;
    let percent = ["level", "batteryLevel", "percent", "percentage"]
        .iter()
        .find_map(|key| field(power, key)?.trim_end_matches('%').parse::<f64>().ok())
        .filter(|p| (0. ..=100.).contains(p))?;
    let names = device.get("name");
    let name = field(device, "name")
        .or_else(|| ["en", "en_US"].iter().find_map(|language| field(names?, language)))
        .or_else(|| names?.fields().iter().find_map(|(language, _)| field(names?, language)))
        .unwrap_or_else(|| "Razer".into());
    let id = field(device, "serialNumber").or_else(|| field(device, "deviceContainerId"));
    let state = field(power, "chargingStatus").unwrap_or_default().to_lowercase();
    let level = Level {
        percent: percent.round() as u8,
        charging: state == "charging" || state == "charge",
    };
    Some(Found { id: format!("synapse4:{}", id.as_ref().unwrap_or(&name)), name, level })
}

/// The events of Synapse 3, in order.
pub fn parse_3(log: &str, now: i64, offset: i64) -> Vec<Found> {
    const LEVELS: [&str; 6] = [" TRACE", " DEBUG", " INFO", " WARN", " ERROR", " FATAL"];
    let mut found: Vec<(String, Found)> = vec![];
    let mut lines = log.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((date, event)) = line.split_once(" INFO") else { continue };
        if !recent(date, now, offset) {
            continue;
        }
        let mut body = String::from(event);
        // The details may go on for some lines, until the next entry of the log.
        while let Some(more) =
            lines.next_if(|l| !LEVELS.iter().any(|level| l.trim_start().contains(level)))
        {
            body.push('\n');
            body.push_str(more);
        }
        let Some(handle) = number_after(&body, "Handle:") else { continue };
        if body.contains("_OnDeviceRemoved") || body.contains("_OnDeviceLoaded") {
            found.retain(|(h, _)| *h != handle);
        } else if body.contains("_OnBatteryLevelChanged") {
            if let Some(device) = device_3(&body, &handle) {
                found.retain(|(h, _)| *h != handle);
                found.push((handle, device));
            }
        }
    }
    found.into_iter().map(|(_, device)| device).collect()
}

/// The digits that follow a label.
fn number_after(text: &str, label: &str) -> Option<String> {
    let (_, rest) = text.split_once(label)?;
    let digits: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    (!digits.is_empty()).then_some(digits)
}

fn device_3(body: &str, handle: &str) -> Option<Found> {
    let (_, rest) = body.split_once("Name:")?;
    let line = rest.lines().next()?;
    let end = [" Handle:", " level "].iter().filter_map(|mark| line.find(mark)).min();
    let name = line[..end.unwrap_or(line.len())].trim();
    let percent = number_after(body, "level ")?.parse().ok().filter(|p| *p <= 100)?;
    let charging = number_after(body, " state ").is_some_and(|state| state != "0");
    if name.is_empty() {
        return None;
    }
    Some(Found {
        id: format!("synapse3:{name}:{handle}"),
        name: name.into(),
        level: Level { percent, charging },
    })
}

/// The end of a log that is still being written. Empty when it is old or cannot be read.
fn tail(path: &Path) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = fs::File::open(path)?;
        let about = file.metadata()?;
        let limit = SystemTime::now() - Duration::from_secs(FRESH_SECONDS as u64);
        if about.modified()? < limit {
            return Ok(vec![]);
        }
        let start = about.len().saturating_sub(TAIL);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = vec![];
        file.take(TAIL).read_to_end(&mut bytes)?;
        if start > 0 {
            // The first line was cut in the middle.
            let first = bytes.iter().position(|b| *b == b'\n').map_or(bytes.len(), |i| i + 1);
            bytes.drain(..first);
        }
        Ok(bytes)
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}

/// `root` is %LOCALAPPDATA%\Razer.
pub fn scan(root: &Path, now: i64, offset: i64) -> Vec<Found> {
    let mut logs: Vec<(SystemTime, PathBuf)> =
        fs::read_dir(root.join(r"RazerAppEngine\User Data\Logs"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                let version =
                    name.strip_prefix("systray_systrayv").and_then(|n| n.strip_suffix(".log"));
                version.is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            })
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
    logs.sort_by(|a, b| b.cmp(a));
    logs.iter().take(4).find_map(|(_, path)| parse_4(&tail(path), now, offset)).unwrap_or_else(
        || parse_3(&tail(&root.join(r"Synapse3\Log\Razer Synapse 3.log")), now, offset),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_767_225_600; // 2026-01-01 00:00:00 UTC
    const BRT: i64 = -180;

    fn found(id: &str, name: &str, percent: u8, charging: bool) -> Found {
        Found { id: id.into(), name: name.into(), level: Level { percent, charging } }
    }

    #[test]
    fn dates() {
        for text in [
            "2025-12-31 21:00:00",
            "2025-12-31 21:00:00.123",
            "2025-12-31 21:00:00,1234",
            "2025/12/31 21:00:00",
            "2026-01-01T00:00:00Z",
            "2026-01-01T00:00:00.123Z",
            "2026-01-01T02:00:00+02:00",
            "2025-12-31T21:00:00.5-03:00",
        ] {
            assert_eq!(stamp(text, BRT), Some(NOW), "{text}");
        }
        assert_eq!(stamp("2024-02-29 12:00:00", 0), Some(1_709_208_000));
        for text in ["", "yesterday", "2025-13-01 00:00:00", "2025-12-31", "2025-12-31 25:00:00"] {
            assert_eq!(stamp(text, BRT), None, "{text}");
        }
    }

    #[test]
    fn synapse_4_snapshot() {
        let log = concat!(
            "[2025-12-31 20:58:00] info: connectingDeviceData: [{\"name\":\"Older\",\"powerStatus\":{\"level\":1}}]\n",
            "[2025-12-31 20:59:00] info: connectingDeviceData: [",
            "{\"name\":{\"en\":\"Razer Viper V2 Pro\"},\"serialNumber\":\"PM1\",",
            "\"powerStatus\":{\"level\":64,\"chargingStatus\":\"Charging\"}},",
            "{\"name\":\"Old\",\"isConnected\":false,\"powerStatus\":{\"level\":10}},",
            "{\"name\":\"Mat\"},",
            "{\"name\":{\"pt\":\"Teclado\"},\"deviceContainerId\":\"C2\",\"powerStatus\":{\"percentage\":\"70.5%\"}},",
            "{\"powerStatus\":{\"level\":300}}]\r\n",
            "[2025-12-31 20:59:30] info: something else\n",
        );
        let rows = parse_4(log, NOW, BRT).unwrap();
        let expected = [
            found("synapse4:C2", "Teclado", 71, false),
            found("synapse4:PM1", "Razer Viper V2 Pro", 64, true),
        ];
        assert_eq!(rows, expected);
    }

    #[test]
    fn synapse_4_ignores_old_and_broken_lines() {
        let line =
            |date: &str, json: &str| format!("[{date}] info: connectingDeviceData: {json}\n");
        let good = r#"[{"name":"X","powerStatus":{"level":5}}]"#;
        assert_eq!(parse_4(&line("2025-12-31 19:00:00", good), NOW, BRT), None);
        assert_eq!(parse_4(&line("2025-12-31 21:10:00", good), NOW, BRT), None, "from the future");
        let broken = line("2025-12-31 20:59:00", good) + &line("2025-12-31 20:59:30", "[{\"na");
        assert_eq!(parse_4(&broken, NOW, BRT).unwrap(), [found("synapse4:X", "X", 5, false)]);
        // A snapshot without devices is an answer: everything was switched off.
        assert_eq!(parse_4(&line("2025-12-31 20:59:00", "[]"), NOW, BRT), Some(vec![]));
        assert_eq!(parse_4("", NOW, BRT), None);
    }

    #[test]
    fn synapse_3_levels_and_removal() {
        let log = concat!(
            "2025-12-31 19:00:00 INFO 1 _OnBatteryLevelChanged Name: Razer Old Handle: 3 level 9 state 0\n",
            "2025-12-31 20:59:00 INFO 1 _OnBatteryLevelChanged Name: Razer Naga Pro Handle: 7 level 55 state 0\n",
            "2025-12-31 20:59:01 INFO 1 _OnBatteryLevelChanged Name: Razer Barracuda Handle: 9 level 30 state 1\n",
            "2025-12-31 20:59:02 INFO 1 _OnDeviceRemoved Handle: 9\n",
        );
        assert_eq!(
            parse_3(log, NOW, BRT),
            [found("synapse3:Razer Naga Pro:7", "Razer Naga Pro", 55, false)]
        );
    }

    #[test]
    fn synapse_3_events_spread_over_lines() {
        let log = concat!(
            "2025-12-31 20:59:00.1234 INFO 1 Razer.Service _OnBatteryLevelChanged\r\n",
            "  Name: Razer BlackShark V2 Pro\r\n  Handle: 12\r\n  level 42 state 1\r\n",
            "2025-12-31 20:59:05.0000 DEBUG 1 level 99 state 0\r\n",
        );
        let id = "synapse3:Razer BlackShark V2 Pro:12";
        assert_eq!(parse_3(log, NOW, BRT), [found(id, "Razer BlackShark V2 Pro", 42, true)]);
        let too_much = log.replace("level 42", "level 142");
        assert_eq!(parse_3(&too_much, NOW, BRT), []);
    }

    #[test]
    fn scans_the_folders_of_both_versions() {
        let root = std::env::temp_dir().join(format!("volti-razer-{}", std::process::id()));
        let (four, three) =
            (root.join(r"RazerAppEngine\User Data\Logs"), root.join(r"Synapse3\Log"));
        assert_eq!(scan(&root, NOW, BRT), [], "no Synapse");
        fs::create_dir_all(&three).unwrap();
        let old = "2025-12-31 20:59:00 INFO 1 _OnBatteryLevelChanged Name: A Handle: 7 level 55 state 0\n";
        fs::write(three.join("Razer Synapse 3.log"), old).unwrap();
        assert_eq!(scan(&root, NOW, BRT), [found("synapse3:A:7", "A", 55, false)]);
        fs::create_dir_all(&four).unwrap();
        let line = "[2025-12-31 20:59:00] connectingDeviceData: [{\"name\":\"B\",\"powerStatus\":{\"level\":5}}]\n";
        // Longer than the tail: what is cut in the middle is skipped.
        let filler = "x".repeat(1000) + "\n";
        fs::write(four.join("systray_systrayv2.log"), filler.repeat(600) + line).unwrap();
        fs::write(four.join("systray_other.log"), "[").unwrap();
        assert_eq!(scan(&root, NOW, BRT), [found("synapse4:B", "B", 5, false)]);
        fs::remove_dir_all(root).unwrap();
    }
}
