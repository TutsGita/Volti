// SPDX-License-Identifier: AGPL-3.0-only
//! Icons beside the clock: white or black like those of Windows, red when it is time to charge.
use crate::{
    art,
    battery::{Kind, Reading},
    canvas::{colorref, font, Canvas},
    wide,
};
use std::{mem::zeroed, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};

/// What one icon shows. Equal looks are not redrawn.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    /// Number of the icon. Windows remembers by it where the icon was put.
    pub icon: u32,
    /// None is the Volti symbol, used when there is no device to show.
    pub kind: Option<Kind>,
    pub reading: Option<Reading>,
    /// Writes the level instead of drawing the device.
    pub number: bool,
    pub color: u32,
    pub tip: String,
}

/// Approximate Windows 11 taskbar, dark and light.
#[cfg(test)]
pub const TASKBAR: [u32; 2] = [0x1C1C1C, 0xEEEEEE];
const INK: [u32; 2] = [0xFFFFFF, 0x1B1B1B];
const OLD: [u32; 2] = [0x9A9A9A, 0x6B6B6B];
pub const LOW: [u32; 2] = [0xFF6B70, 0xB3202C];

/// Colour of an icon: grey when the level is old, red when it is time to charge.
pub fn color(light_bar: bool, live: bool, due: bool) -> u32 {
    let colors = match (live, due) {
        (false, _) => OLD,
        (_, true) => LOW,
        _ => INK,
    };
    colors[light_bar as usize]
}

/// Straight-alpha pixels of an icon with `size` pixels a side.
pub fn pixels(
    kind: Kind,
    reading: Option<Reading>,
    number: bool,
    color: u32,
    size: i32,
) -> Vec<u32> {
    let paint = |alpha: f32| ((alpha * 255.).round() as u32) << 24 | color;
    // Four steps are not a number.
    let level = reading.and_then(Reading::level);
    let Some(number) = level.filter(|_| number).map(|l| l.percent) else {
        let percent = reading.map(Reading::percent);
        let s = size as f32 / 16.;
        return (0..size * size)
            .map(|i| {
                let (x, y) = ((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
                paint(art::alpha(kind, percent, 1.3, s, x / s, y / s))
            })
            .collect();
    };
    // White text on black gives the coverage of each pixel.
    let Some(mut c) = Canvas::new(size, size, size as f32 / 16.) else {
        return vec![0; (size * size) as usize];
    };
    c.clear(0);
    let text = number.to_string();
    unsafe {
        let height = [15., 14., 11.][text.len() - 1] * c.s;
        let font = font(height.round() as i32, "Segoe UI", 700, ANTIALIASED_QUALITY);
        let before = SelectObject(c.dc, font);
        SetTextColor(c.dc, colorref(0xFFFFFF));
        SetTextCharacterExtra(c.dc, if text.len() > 2 { -1 } else { 0 });
        let mut r = RECT { left: -8, top: -8, right: size + 8, bottom: size + 8 };
        let flags = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP;
        DrawTextW(c.dc, wide(&text).as_ptr(), -1, &mut r, flags);
        SelectObject(c.dc, before);
        DeleteObject(font);
    }
    c.pixels().iter().map(|p| paint((p >> 8 & 255) as f32 / 255.)).collect()
}

/// The caller destroys the icon.
pub fn icon(kind: Kind, reading: Option<Reading>, number: bool, color: u32, size: i32) -> HICON {
    let pixels = pixels(kind, reading, number, color, size);
    unsafe {
        let mask = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
        let mut info: ICONINFO = zeroed();
        info.fIcon = 1;
        info.hbmMask = CreateBitmap(size, size, 1, 1, mask.as_ptr().cast());
        info.hbmColor = CreateBitmap(size, size, 1, 32, pixels.as_ptr().cast());
        let icon = CreateIconIndirect(&info);
        DeleteObject(info.hbmMask);
        DeleteObject(info.hbmColor);
        icon
    }
}

/// Size of a tray icon on the main taskbar.
fn icon_size() -> i32 {
    unsafe {
        let bar = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null_mut());
        let dpi = if bar.is_null() { 96 } else { GetDpiForWindow(bar).max(96) };
        GetSystemMetricsForDpi(SM_CXSMICON, dpi).clamp(16, 64)
    }
}

/// Number of the icon with the Volti symbol.
pub const SYMBOL: u32 = 1;
/// Number of the icon that shows only the lowest level.
pub const LOWEST: u32 = 2;
/// First number for the icon of a device.
pub const FIRST: u32 = 3;

pub struct Tray {
    window: HWND,
    message: u32,
    shown: Vec<(Look, i32)>,
    /// Picture of the last warning.
    picture: HICON,
}

fn copy(to: &mut [u16], text: &str) {
    // Keeps the final zero and never cuts an emoji in half.
    let mut n = 0;
    for c in text.chars() {
        if n + c.len_utf16() >= to.len() {
            break;
        }
        n += c.encode_utf16(&mut to[n..]).len();
    }
}

impl Tray {
    pub fn new(window: HWND, message: u32) -> Self {
        Self { window, message, shown: vec![], picture: null_mut() }
    }

    fn data(&self, icon: u32) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { zeroed() };
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.window;
        d.uID = icon;
        d
    }

    /// Explorer restarted: every icon is gone.
    pub fn forget(&mut self) {
        self.shown.clear();
    }

    pub fn show(&mut self, looks: Vec<Look>) {
        let size = icon_size();
        let before = std::mem::take(&mut self.shown);
        // New icons first, so that there is always at least one beside the clock.
        for look in &looks {
            let old = before.iter().find(|(l, _)| l.icon == look.icon);
            if old.is_some_and(|(l, s)| l == look && *s == size)
                || self.put(look, old.is_none(), size)
            {
                self.shown.push((look.clone(), size));
            }
            // On failure (Explorer still starting) the next round tries again.
        }
        for (old, _) in before {
            if !looks.iter().any(|l| l.icon == old.icon) {
                unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(old.icon)) };
            }
        }
    }

    fn put(&self, look: &Look, new: bool, size: i32) -> bool {
        let mut d = self.data(look.icon);
        d.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE;
        d.uCallbackMessage = self.message;
        copy(&mut d.szTip, &look.tip);
        unsafe {
            d.hIcon = match look.kind {
                Some(kind) => icon(kind, look.reading, look.number, look.color, size),
                None => symbol(size),
            };
            // Windows may announce a new taskbar and still have the icon (the screen scale
            // changed), or lose it without a word: the other request settles both cases.
            let added = new && Shell_NotifyIconW(NIM_ADD, &d) != 0;
            let ok = added || Shell_NotifyIconW(NIM_MODIFY, &d) != 0;
            if ok && new {
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &d);
            }
            DestroyIcon(d.hIcon);
            ok
        }
    }

    /// Hangs a warning on the icon of the device, or on any other. Returns false when Windows did
    /// not take it.
    pub fn notify(&mut self, title: &str, text: &str, near: u32, picture: (Kind, Reading)) -> bool {
        let same = self.shown.iter().find(|(l, _)| l.icon == near);
        let Some((look, _)) = same.or(self.shown.first()) else { return false };
        let mut d = self.data(look.icon);
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        copy(&mut d.szInfoTitle, title);
        copy(&mut d.szInfo, text);
        unsafe {
            let size = GetSystemMetrics(SM_CXICON).clamp(16, 128);
            let light = crate::app::windows_light("SystemUsesLightTheme");
            // Windows draws the picture a moment later: it has to live until the next warning.
            DestroyIcon(self.picture);
            let (kind, reading) = picture;
            self.picture = icon(kind, Some(reading), false, LOW[light as usize], size);
            d.hBalloonIcon = self.picture;
            Shell_NotifyIconW(NIM_MODIFY, &d) != 0
        }
    }

    /// Screen rectangle of a visible icon.
    pub fn place(&self) -> Option<RECT> {
        self.shown.iter().find_map(|(look, _)| unsafe {
            let id = NOTIFYICONIDENTIFIER {
                cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
                hWnd: self.window,
                uID: look.icon,
                guidItem: zeroed(),
            };
            let mut r = zeroed();
            (Shell_NotifyIconGetRect(&id, &mut r) == 0).then_some(r)
        })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        for (look, _) in &self.shown {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(look.icon)) };
        }
        unsafe { DestroyIcon(self.picture) };
    }
}

/// The Volti symbol from the program itself.
pub fn symbol(size: i32) -> HICON {
    unsafe {
        LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            1 as *const u16,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        battery::{Level, Step, KINDS},
        themes::contrast,
    };

    fn percent(percent: u8) -> Option<Reading> {
        Some(Reading::Percent(Level { percent, charging: false }))
    }

    #[test]
    fn device_icon_has_one_colour_and_smooth_lines() {
        for (d, _) in KINDS {
            for size in [16, 20, 24, 32] {
                let px = pixels(d, percent(84), false, 0x8FE388, size);
                assert!(px.iter().all(|p| p & 0xFFFFFF == 0x8FE388), "one colour, no grey");
                let alpha: Vec<u32> = px.iter().map(|p| p >> 24).collect();
                let solid = alpha.iter().filter(|a| **a == 255).count();
                let edge = alpha.iter().filter(|a| (1..255).contains(*a)).count();
                assert!(solid * 6 > alpha.len(), "{d:?} {size}: {solid} full");
                assert!(edge >= 12, "{d:?} {size}: {edge} smooth");
            }
        }
    }

    #[test]
    fn icons_only_get_a_colour_when_it_is_time_to_charge() {
        for (light, bar) in [false, true].into_iter().zip(TASKBAR) {
            let (fine, due, old) =
                (color(light, true, false), color(light, true, true), color(light, false, false));
            let grey = |c: u32| c >> 16 == c & 255 && c >> 8 & 255 == c & 255;
            assert!(grey(fine) && grey(old) && !grey(due));
            for c in [fine, due, old] {
                assert!(contrast(c, bar) >= 4.5, "{c:06X} on a light bar={light}");
            }
        }
    }

    #[test]
    fn numbers_fit() {
        for size in [16, 24, 32] {
            for n in [0, 7, 45, 88, 100] {
                let px = pixels(Kind::Mouse, percent(n), true, 0xFFFFFF, size);
                let on = |x: i32, y: i32| px[(y * size + x) as usize] >> 24 > 100;
                let ink = (0..size * size).filter(|i| on(i % size, i / size)).count();
                assert!(ink > size as usize, "{n} at {size}: {ink}");
                let cut = (0..size).filter(|i| on(*i, 0) || on(*i, size - 1)).count();
                assert_eq!(cut, 0, "{n} at {size} touches the edge");
            }
        }
    }

    #[test]
    fn four_steps_never_become_a_number() {
        let medium = Some(Reading::About(Step::Medium));
        let draw = |number| pixels(Kind::Controller, medium, number, 0xFFFFFF, 16);
        assert_eq!(draw(true), draw(false));
    }

    #[test]
    fn long_tips_are_cut_safely() {
        let mut to = [1u16; 5];
        to[4] = 0;
        copy(&mut to, "abc🎧");
        assert_eq!(to[..3], [97, 98, 99]);
        assert_ne!(to[3], 0xD83C);
    }
}
