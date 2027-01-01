// SPDX-License-Identifier: AGPL-3.0-only
#![windows_subsystem = "windows"]
mod alerts;
mod app;
mod art;
mod battery;
mod bluetooth;
mod board;
mod canvas;
mod controller;
#[cfg(feature = "demo")]
mod demo;
mod forecast;
mod hid;
mod history;
mod hyperx;
mod json;
mod known;
mod lang;
mod listen;
mod logitech;
mod names;
mod panel;
mod phrase;
mod pnp;
mod poll;
mod razer;
mod reports;
mod settings;
mod store;
mod themes;
mod tray;
mod uia;
mod update;
mod view;
mod worker;

use windows_sys::Win32::{
    Foundation::*,
    System::{Threading::GetCurrentProcess, Time::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(s.split(|c| *c == 0).next().unwrap_or_default())
}
pub fn seconds() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs() as i64)
}

/// Minutes to add to UTC, daylight saving included.
pub fn utc_offset() -> i64 {
    unsafe {
        let mut z: TIME_ZONE_INFORMATION = std::mem::zeroed();
        let extra = match GetTimeZoneInformation(&mut z) {
            1 => z.StandardBias,
            2 => z.DaylightBias,
            _ => 0,
        };
        -(z.Bias + extra) as i64
    }
}

pub struct Handle(pub HANDLE);
impl Handle {
    /// A second handle to the same object, for another thread to own.
    fn copy(&self) -> Option<HANDLE> {
        let mut out = std::ptr::null_mut();
        unsafe {
            let me = GetCurrentProcess();
            (DuplicateHandle(me, self.0, me, &mut out, 0, 0, DUPLICATE_SAME_ACCESS) != 0)
                .then_some(out)
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn main() {
    app::run();
}
