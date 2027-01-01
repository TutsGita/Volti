// SPDX-License-Identifier: AGPL-3.0-only
//! Off-screen bitmap with smooth shapes (signed distances) and GDI text.
//! Coordinates are in 96-dpi units; `s` converts them to pixels.
use crate::{themes::mix, wide};
use std::{cell::Cell, mem::zeroed, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    /// Grows (or shrinks, when negative) on every side.
    pub fn grow(self, by: f32) -> Self {
        Self::new(self.x - by, self.y - by, self.w + 2. * by, self.h + 2. * by)
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn pixels(self, s: f32) -> RECT {
        let px = |v: f32| (v * s).round() as i32;
        RECT {
            left: px(self.x),
            top: px(self.y),
            right: px(self.right()),
            bottom: px(self.bottom()),
        }
    }
    /// Signed distance to this rectangle with rounded corners. Negative inside.
    pub fn distance(self, r: f32, x: f32, y: f32) -> f32 {
        let r = r.min(self.w / 2.).min(self.h / 2.);
        let u = (x - self.x - self.w / 2.).abs() - self.w / 2. + r;
        let v = (y - self.y - self.h / 2.).abs() - self.h / 2. + r;
        u.max(0.).hypot(v.max(0.)) + u.max(v).min(0.) - r
    }
}

pub fn segment(a: (f32, f32), b: (f32, f32), x: f32, y: f32) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = ((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy);
    let t = along.clamp(0., 1.);
    (x - a.0 - dx * t).hypot(y - a.1 - dy * t)
}

/// Turns the distance to a shape into the distance to a line just inside its edge.
pub fn inside(distance: f32, width: f32) -> f32 {
    (distance + width / 2.).abs() - width / 2.
}

/// How much of a pixel a shape covers.
pub fn coverage(distance: f32, s: f32) -> f32 {
    (0.5 - distance * s).clamp(0., 1.)
}

pub fn colorref(c: u32) -> COLORREF {
    c.swap_bytes() >> 8
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Font {
    pub size: f32,
    pub bold: bool,
}
pub const fn regular(size: f32) -> Font {
    Font { size, bold: false }
}
pub const fn semibold(size: f32) -> Font {
    Font { size, bold: true }
}

thread_local! {
    static CHINESE: Cell<bool> = const { Cell::new(false) };
}
/// Segoe UI has no Chinese, and what Windows puts in its place mixes two fonts in one line.
pub fn use_chinese(on: bool) {
    CHINESE.set(on);
}

impl Font {
    /// The caller deletes the font.
    pub fn create(self, s: f32) -> HFONT {
        let (face, weight) = match (CHINESE.get(), self.bold) {
            (true, false) => ("Microsoft YaHei UI", 400),
            (true, true) => ("Microsoft YaHei UI", 700),
            (false, false) => ("Segoe UI", 400),
            (false, true) => ("Segoe UI Semibold", 600),
        };
        font((self.size * s).round() as i32, face, weight, CLEARTYPE_QUALITY)
    }
}

/// `height` in pixels. The caller deletes the font.
pub fn font(height: i32, face: &str, weight: i32, quality: FONT_QUALITY) -> HFONT {
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            quality as u32,
            0,
            wide(face).as_ptr(),
        )
    }
}

pub struct Canvas {
    pub dc: HDC,
    pub s: f32,
    /// Size in pixels.
    pub w: i32,
    pub h: i32,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u32,
    /// In pixels. Nothing is painted outside.
    clip: RECT,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

impl Canvas {
    pub fn new(w: i32, h: i32, s: f32) -> Option<Self> {
        if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let before = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT as i32);
            let clip = RECT { left: 0, top: 0, right: w, bottom: h };
            Some(Self { dc, s, w, h, bitmap, before, bits: bits.cast(), clip })
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }

    /// From now on paints only inside `area`. None is the whole bitmap.
    pub fn clip(&mut self, area: Option<Rect>) {
        let mut r = RECT { left: 0, top: 0, right: self.w, bottom: self.h };
        if let Some(a) = area.map(|a| a.pixels(self.s)) {
            r = RECT {
                left: a.left.max(0),
                top: a.top.max(0),
                right: a.right.min(self.w),
                bottom: a.bottom.min(self.h),
            };
        }
        self.clip = r;
        unsafe {
            SelectClipRgn(self.dc, null_mut());
            IntersectClipRect(self.dc, r.left, r.top, r.right, r.bottom);
        }
    }

    pub fn clear(&mut self, color: u32) {
        self.pixels().fill(color);
    }

    /// Paints `color` over `area` with the strength given by `alpha(x, y)`.
    pub fn paint(&mut self, area: Rect, color: u32, alpha: impl Fn(f32, f32) -> f32) {
        let (s, w, clip) = (self.s, self.w, self.clip);
        let r = area.grow(1. / s).pixels(s);
        let bits = self.pixels();
        for j in r.top.max(clip.top)..r.bottom.min(clip.bottom) {
            for i in r.left.max(clip.left)..r.right.min(clip.right) {
                let alpha = alpha((i as f32 + 0.5) / s, (j as f32 + 0.5) / s);
                if alpha > 0. {
                    let p = &mut bits[(j * w + i) as usize];
                    *p = mix(*p, color, alpha);
                }
            }
        }
    }

    pub fn fill(&mut self, area: Rect, radius: f32, color: u32) {
        let s = self.s;
        self.paint(area, color, |x, y| coverage(area.distance(radius, x, y), s));
    }

    /// Line of `width` just inside the edge of `area`.
    pub fn outline(&mut self, area: Rect, radius: f32, width: f32, color: u32) {
        let s = self.s;
        self.paint(area, color, |x, y| coverage(inside(area.distance(radius, x, y), width), s));
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, color: u32) {
        let area = Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
        let s = self.s;
        self.paint(area.grow(width), color, |x, y| coverage(segment(a, b, x, y) - width / 2., s));
    }

    fn draw(&self, text: &str, area: &mut RECT, font: Font, color: u32, flags: DRAW_TEXT_FORMAT) {
        unsafe {
            let handle = font.create(self.s);
            let before = SelectObject(self.dc, handle);
            SetTextColor(self.dc, colorref(color));
            DrawTextW(self.dc, wide(text).as_ptr(), -1, area, flags | DT_NOPREFIX);
            SelectObject(self.dc, before);
            DeleteObject(handle);
        }
    }

    /// One line, vertically centred, with "..." when it does not fit.
    pub fn text(&mut self, text: &str, area: Rect, font: Font, color: u32, align: Align) {
        let side = match align {
            Align::Left => DT_LEFT,
            Align::Right => DT_RIGHT,
        };
        let flags = side | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
        self.draw(text, &mut area.pixels(self.s), font, color, flags);
    }

    pub fn paragraph(&mut self, text: &str, area: Rect, font: Font, color: u32) {
        self.draw(text, &mut area.pixels(self.s), font, color, DT_WORDBREAK);
    }

    /// Size of a text broken at `width`.
    pub fn measure(&self, text: &str, width: f32, font: Font) -> (f32, f32) {
        let mut r = Rect::new(0., 0., width, 0.).pixels(self.s);
        self.draw(text, &mut r, font, 0, DT_WORDBREAK | DT_CALCRECT);
        (r.right as f32 / self.s, r.bottom as f32 / self.s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_smooth() {
        let mut c = Canvas::new(20, 20, 1.).unwrap();
        c.clear(0);
        c.fill(Rect::new(2., 2., 16., 16.), 8., 0xFFFFFF);
        let w = c.w as usize;
        let px = c.pixels();
        assert_eq!(px[10 * w + 10], 0xFFFFFF);
        assert_eq!(px[0], 0);
        let between = px.iter().filter(|p| **p != 0 && **p != 0xFFFFFF).count();
        assert!(between > 12, "sem bordas suavizadas: {between}");
    }

    #[test]
    fn text_wraps() {
        let c = Canvas::new(10, 10, 1.).unwrap();
        let one = c.measure("Carregue", 300., semibold(19.));
        let two = c.measure("Carregue o headset e o mouse nos próximos dias", 200., semibold(19.));
        assert!(one.1 > 15. && two.1 > one.1 * 1.8, "{one:?} {two:?}");
    }
}
