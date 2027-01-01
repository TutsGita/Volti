// SPDX-License-Identifier: AGPL-3.0-only
//! The little window beside the clock. Everything is painted into one bitmap; each control is
//! also a real child window, so focus, Tab and screen readers work like in any Windows program.
//!
//! The window procedures keep no pointers to Rust data: they paint from the bitmap, answer
//! questions from their own window memory and post everything else back to the message loop.
use crate::{
    canvas::{colorref, Canvas, Rect},
    lang::{Lang, LANGS},
    phrase::Device,
    settings::{LIMIT_MAX, LIMIT_MIN, NAME_MAX},
    uia,
    view::{self, *},
    wide,
};
use std::{mem::zeroed, ptr::null, ptr::null_mut, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::{
        LibraryLoader::*,
        SystemInformation::{GetVersionExW, OSVERSIONINFOW},
    },
    UI::{Controls::*, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const WINDOW: &str = "Volti.Window";
/// Cuts what scrolled out of sight.
const LIST: &str = "Volti.List";
const CONTROL: &str = "Volti.Control";
/// Posted by the window procedures to the message loop.
const LEAVE: u32 = WM_APP + 20;
const DPI: u32 = WM_APP + 21;
const CLICKED: u32 = WM_APP + 22;
const MOVED: u32 = WM_APP + 23;
const RENAMED: u32 = WM_APP + 24;
const MARGIN: f32 = 12.;

// Window memory of the panel.
const BITMAP: i32 = 0;
const BRUSH: i32 = 8;
const INK: i32 = 16;
const FIELD: i32 = 24;
// Window memory of a control.
const KIND: i32 = 0;
const VALUE: i32 = 8;

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Close,
    Scan,
    /// The last value says whether the slider was let go.
    Limit(Device, u8, bool),
    InTray(Device, bool),
    Name(Device, String),
    Startup(bool),
    Alerts(bool),
    Follow,
    /// The device, its number, or only the lowest level.
    Icon(usize),
    Theme(usize),
    Language(Option<Lang>),
    /// The device I have does not show up.
    Missing,
    Update,
    /// Nothing to change, but messages were lost while a menu was open.
    Refresh,
}

pub fn register() -> bool {
    unsafe {
        let mut c: WNDCLASSW = zeroed();
        c.hInstance = GetModuleHandleW(null());
        c.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        let (window, list, control) = (wide(WINDOW), wide(LIST), wide(CONTROL));
        c.lpfnWndProc = Some(window_proc);
        c.lpszClassName = window.as_ptr();
        c.cbWndExtra = 32;
        if RegisterClassW(&c) == 0 {
            return false;
        }
        c.lpfnWndProc = Some(list_proc);
        c.lpszClassName = list.as_ptr();
        c.cbWndExtra = 0;
        if RegisterClassW(&c) == 0 {
            return false;
        }
        c.lpfnWndProc = Some(control_proc);
        c.lpszClassName = control.as_ptr();
        c.cbWndExtra = 16;
        RegisterClassW(&c) != 0
    }
}

/// Copies this window's piece of the panel bitmap, which is always what the screen shows.
unsafe fn paint(h: HWND) {
    let panel = GetAncestor(h, GA_ROOT);
    let mut ps = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let source = GetWindowLongPtrW(panel, BITMAP) as HDC;
    if !source.is_null() {
        let mut at = POINT { x: 0, y: 0 };
        MapWindowPoints(h, panel, &mut at, 1);
        let r = ps.rcPaint;
        let (w, tall) = (r.right - r.left, r.bottom - r.top);
        BitBlt(dc, r.left, r.top, w, tall, source, at.x + r.left, at.y + r.top, SRCCOPY);
    }
    EndPaint(h, &ps);
}

unsafe extern "system" fn window_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_ACTIVATE if w & 0xFFFF == WA_INACTIVE as usize => {
            PostMessageW(h, LEAVE, 0, 0);
        }
        WM_CLOSE => {
            PostMessageW(h, LEAVE, 1, 0);
        }
        WM_DPICHANGED => {
            PostMessageW(h, DPI, 0, 0);
        }
        WM_COMMAND if (w >> 16) as u32 == EN_KILLFOCUS => {
            PostMessageW(h, RENAMED, 0, 0);
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(w as HDC, GetWindowLongPtrW(h, INK) as COLORREF);
            SetBkColor(w as HDC, GetWindowLongPtrW(h, FIELD) as COLORREF);
            return GetWindowLongPtrW(h, BRUSH);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

/// The list only cuts its controls: what they tell their parent goes on to the window.
unsafe extern "system" fn list_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => return HTTRANSPARENT as LRESULT,
        WM_COMMAND | WM_CTLCOLOREDIT => return SendMessageW(GetParent(h), m, w, l),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

/// Kind and value of a control, from its own window memory.
pub fn peek(control: HWND) -> (Control, i32) {
    const KINDS: [Control; 5] =
        [Control::Label, Control::Button, Control::Check, Control::Slider, Control::Edit];
    unsafe {
        let kind = GetWindowLongPtrW(control, KIND).clamp(0, 4);
        (KINDS[kind as usize], GetWindowLongPtrW(control, VALUE) as i32)
    }
}
/// Clicks a control on behalf of a screen reader.
pub fn press(control: HWND) {
    unsafe { PostMessageW(control, CLICKED, 0, 0) };
}
pub fn slide(control: HWND, value: i32) {
    unsafe { PostMessageW(control, MOVED, value as WPARAM, 0) };
}

unsafe extern "system" fn control_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST if peek(h).0 == Control::Label => return HTTRANSPARENT as LRESULT,
        // Screen readers name the edit field after the static text right before it.
        WM_GETDLGCODE if peek(h).0 == Control::Label => return DLGC_STATIC as LRESULT,
        // UiaRootObjectId
        WM_GETOBJECT if l as i32 == -25 => return uia::answer(h, w, l),
        WM_DESTROY => uia::forget(h),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

struct Child {
    id: Id,
    kind: Control,
    window: HWND,
    name: String,
}

pub struct Panel {
    pub window: HWND,
    list: HWND,
    /// Language of the font.
    lang: Lang,
    /// How far the list is scrolled.
    scroll: f32,
    /// Where the scroll bar was held: pointer and scroll at that moment.
    drag: Option<(f32, f32)>,
    canvas: Canvas,
    page: Page,
    open: Option<Device>,
    layout: Layout,
    children: Vec<Child>,
    touch: Touch,
    /// When a row opened or closed and moved everything under the pointer.
    moved: Option<Instant>,
    /// Where on the screen the last press was.
    press: POINT,
    keyboard: bool,
    /// Near this corner: work area and whether the taskbar is on top.
    area: RECT,
    top: bool,
    brush: HBRUSH,
    font: HFONT,
    /// A new name was handed over: the field shows what was accepted.
    renamed: bool,
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.window, BITMAP, 0);
            DestroyWindow(self.window);
            DeleteObject(self.brush);
            DeleteObject(self.font);
        }
    }
}

fn focusable(kind: Control) -> bool {
    kind != Control::Label
}

impl Panel {
    /// `near` is the tray icon. `keyboard` shows the focus ring from the start.
    pub fn open(m: &Model, near: Option<RECT>, keyboard: bool) -> Option<Self> {
        unsafe {
            let monitor = match near {
                Some(r) => MonitorFromRect(&r, MONITOR_DEFAULTTOPRIMARY),
                None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
            };
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(monitor, &mut info);
            let (area, whole) = (info.rcWork, info.rcMonitor);
            let top = match near {
                Some(r) => r.bottom < (whole.top + whole.bottom) / 2,
                None => false,
            };
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                wide(WINDOW).as_ptr(),
                wide("Volti").as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                area.right - 10,
                if top { area.top } else { area.bottom - 10 },
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if window.is_null() {
                return None;
            }
            // Windows 11 rounds and shades the window; older versions ignore this.
            DwmSetWindowAttribute(window, 33, (&2i32 as *const i32).cast(), 4);
            let list = CreateWindowExW(
                0,
                wide(LIST).as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                0,
                1,
                1,
                window,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let mut me = Self {
                window,
                list,
                lang: m.clock.lang,
                scroll: 0.,
                drag: None,
                canvas: Canvas::new(1, 1, 1.)?,
                page: Page::Main,
                open: None,
                layout: view::layout(m, Page::Main, None, 600., &|_, _, _| (0., 0.)),
                children: vec![],
                touch: Touch::default(),
                moved: None,
                press: POINT { x: 0, y: 0 },
                keyboard,
                area,
                top,
                brush: null_mut(),
                font: null_mut(),
                renamed: false,
            };
            me.render(m);
            ShowWindow(window, SW_SHOW);
            SetForegroundWindow(window);
            me.focus(m.status.first().map_or(Id::Missing, |s| Id::Row(s.device)), m);
            UpdateWindow(window);
            Some(me)
        }
    }

    fn in_front(&self) -> bool {
        unsafe { GetActiveWindow() == self.window }
    }

    fn child(&self, id: Id) -> Option<&Child> {
        self.children.iter().find(|c| c.id == id)
    }

    fn item(&self, id: Id) -> Option<&Item> {
        self.layout.items.iter().find(|i| i.id == id)
    }

    /// Lays out, paints and synchronises the child windows with `m`.
    pub fn render(&mut self, m: &Model) {
        unsafe {
            let s = GetDpiForWindow(self.window).max(96) as f32 / 96.;
            let new_scale = s != self.canvas.s;
            if new_scale {
                if let Some(c) = Canvas::new(1, 1, s) {
                    self.canvas = c;
                }
            }
            // The screen may have changed while the window was open.
            let monitor = MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                self.area = info.rcWork;
            }
            if !m.status.iter().any(|s| Some(s.device) == self.open) {
                self.open = None;
            }
            let canvas = &self.canvas;
            let measure = |t: &str, w: f32, f| canvas.measure(t, w, f);
            let tallest = (self.area.bottom - self.area.top) as f32 / s - 2. * MARGIN;
            self.layout = view::layout(m, self.page, self.open, tallest, &measure);
            self.scroll = self.scroll.clamp(0., self.layout.most());
            let r = Rect::new(0., 0., WIDTH, self.layout.height).pixels(s);
            if (r.right, r.bottom) != (self.canvas.w, self.canvas.h) {
                match Canvas::new(r.right, r.bottom, s) {
                    Some(c) => self.canvas = c,
                    None => return,
                }
            }
            self.touch.ring = self.focused().filter(|_| self.keyboard);
            // Whole pixels, or the texts would change shape while the list moves.
            self.scroll = (self.scroll * s).round() / s;
            view::draw(&mut self.canvas, &self.layout, m, self.touch, self.scroll);

            let t = &m.theme;
            DeleteObject(self.brush);
            self.brush = CreateSolidBrush(colorref(field_color(t)));
            if new_scale || self.lang != m.clock.lang || self.font.is_null() {
                self.lang = m.clock.lang;
                DeleteObject(self.font);
                self.font = crate::canvas::regular(13.).create(s);
            }
            for (slot, value) in [
                (BITMAP, self.canvas.dc as isize),
                (BRUSH, self.brush as isize),
                (INK, colorref(t.ink) as isize),
                (FIELD, colorref(field_color(t)) as isize),
            ] {
                SetWindowLongPtrW(self.window, slot, value);
            }
            let border = colorref(t.lift(0.18));
            DwmSetWindowAttribute(self.window, 34, (&border as *const u32).cast(), 4);
            let edge = (MARGIN * s) as i32;
            let x = (self.area.right - r.right - edge).max(self.area.left);
            let y = if self.top {
                self.area.top + edge
            } else {
                (self.area.bottom - r.bottom - edge).max(self.area.top)
            };
            let quiet = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            self.sync(s, new_scale);
            SetWindowPos(self.window, null_mut(), x, y, r.right, r.bottom, quiet | SWP_NOCOPYBITS);
            RedrawWindow(self.window, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
            // Read aloud when the window opens.
            let title = self.item(Id::Title).map_or("", |i| &i.name);
            SetWindowTextW(self.window, wide(&format!("Volti. {title}")).as_ptr());
        }
    }

    unsafe fn sync(&mut self, s: f32, new_scale: bool) {
        let items = &self.layout.items;
        self.children.retain(|c| {
            let keep = items.iter().any(|i| i.id == c.id);
            if !keep {
                // The list would inherit the focus, and it does not listen to the keyboard.
                if GetFocus() == c.window {
                    SetFocus(self.window);
                }
                DestroyWindow(c.window);
            }
            keep
        });
        let quiet = SWP_NOACTIVATE | SWP_NOREDRAW;
        // The scroll bar at the right edge belongs to the window itself.
        let list = self.layout.list();
        let list = Rect::new(0., list.y, WIDTH - EDGE, list.h);
        let r = list.pixels(s);
        let origin = (r.left, r.top);
        // After the controls of the top line, for screen readers.
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        SetWindowPos(self.list, HWND_BOTTOM, r.left, r.top, w, h, quiet);
        // Last control placed on top and inside the list.
        let mut last: [HWND; 2] = [null_mut(); 2]; // HWND_TOP
        for i in items {
            let (parent, origin, scroll) = match i.id.fixed() {
                true => (self.window, (0, 0), 0.),
                false => (self.list, origin, self.scroll),
            };
            let area = Rect::new(i.area.x, i.area.y - scroll, i.area.w, i.area.h);
            let edit = i.kind == Control::Edit;
            // The edit control draws itself inside the painted field.
            let r = if edit {
                let line = 18.;
                Rect::new(area.x + 8., area.y + (area.h - line) / 2., area.w - 16., line)
            } else {
                area
            }
            .pixels(s);
            let (x, y) = (r.left - origin.0, r.top - origin.1);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let k = match self.children.iter().position(|c| c.id == i.id) {
                Some(k) => k,
                None => {
                    let style = WS_CHILD
                        | WS_VISIBLE
                        | if focusable(i.kind) { WS_TABSTOP } else { 0 }
                        | if edit { ES_AUTOHSCROLL as u32 } else { 0 };
                    let window = CreateWindowExW(
                        0,
                        wide(if edit { "EDIT" } else { CONTROL }).as_ptr(),
                        wide(&i.name).as_ptr(),
                        style,
                        x,
                        y,
                        w,
                        h,
                        parent,
                        null_mut(),
                        GetModuleHandleW(null()),
                        null(),
                    );
                    if window.is_null() {
                        continue;
                    }
                    if edit {
                        SendMessageW(window, WM_SETFONT, self.font as WPARAM, 0);
                        SendMessageW(window, EM_SETLIMITTEXT, NAME_MAX, 0);
                    } else {
                        SetWindowLongPtrW(window, KIND, i.kind as isize);
                    }
                    let name = i.name.clone();
                    self.children.push(Child { id: i.id, kind: i.kind, window, name });
                    self.children.len() - 1
                }
            };
            let c = &mut self.children[k];
            let last = &mut last[i.id.fixed() as usize];
            SetWindowPos(c.window, *last, x, y, w, h, quiet);
            *last = c.window;
            if edit {
                if new_scale {
                    SendMessageW(c.window, WM_SETFONT, self.font as WPARAM, 0);
                }
                // Never replaces what is being typed.
                if self.renamed || c.name != i.name && GetFocus() != c.window {
                    self.renamed = false;
                    SetWindowTextW(c.window, wide(&i.name).as_ptr());
                }
            } else {
                let old = SetWindowLongPtrW(c.window, VALUE, i.value as isize);
                if c.name != i.name {
                    SetWindowTextW(c.window, wide(&i.name).as_ptr());
                }
                if old != i.value as isize {
                    uia::changed(c.window, old as i32, i.value);
                }
            }
            c.name.clone_from(&i.name);
        }
    }

    fn focused(&self) -> Option<Id> {
        let h = unsafe { GetFocus() };
        self.children.iter().find(|c| c.window == h).map(|c| c.id)
    }

    fn focus(&mut self, id: Id, m: &Model) {
        if let Some(c) = self.child(id) {
            unsafe { SetFocus(c.window) };
            if c.kind == Control::Edit && self.keyboard {
                unsafe { SendMessageW(c.window, EM_SETSEL, 0, -1) };
            }
        }
        if let Some(i) = self.item(id).filter(|_| self.keyboard) {
            self.scroll = self.layout.reveal(i, self.scroll);
        }
        self.render(m);
    }

    fn step(&mut self, back: bool, m: &Model) {
        let stops: Vec<Id> =
            self.layout.items.iter().filter(|i| focusable(i.kind)).map(|i| i.id).collect();
        let now = self.focused().and_then(|f| stops.iter().position(|s| *s == f));
        // The first Tab only reveals where the focus is.
        let next = match now {
            Some(i) if !self.keyboard => i,
            Some(i) => (i + if back { stops.len() - 1 } else { 1 }) % stops.len(),
            None => 0,
        };
        self.keyboard = true;
        self.focus(stops[next], m);
    }

    /// The name typed, when it differs from the one shown.
    fn typed_name(&mut self) -> Option<Action> {
        let action = self.new_name();
        self.renamed |= action.is_some();
        action
    }

    fn new_name(&self) -> Option<Action> {
        let c = self.children.iter().find(|c| c.kind == Control::Edit)?;
        let Id::Name(d) = c.id else { return None };
        let mut text = [0u16; 512];
        unsafe { GetWindowTextW(c.window, text.as_mut_ptr(), text.len() as i32) };
        typed(&c.name, &crate::string(&text)).map(|text| Action::Name(d, text))
    }

    fn show(&mut self, page: Page, first: Id, m: &Model) {
        self.page = page;
        self.scroll = 0.;
        self.touch = Touch::default();
        self.render(m);
        self.focus(first, m);
    }

    fn activate(&mut self, id: Id, m: &Model) -> Option<Action> {
        let on = self.item(id).is_some_and(|i| i.value != 0);
        match id {
            Id::Row(d) => {
                // The options may go away with the focus and with a name still being typed.
                let name = self.typed_name();
                self.open = (self.open != Some(d)).then_some(d);
                self.moved = Some(Instant::now());
                self.focus(id, m);
                self.show_options(d, m);
                return name;
            }
            Id::OpenSettings => self.show(Page::Settings, Id::Back, m),
            Id::Back => self.show(Page::Main, Id::OpenSettings, m),
            Id::InTray(d) => return Some(Action::InTray(d, !on)),
            Id::Startup => return Some(Action::Startup(!on)),
            Id::Alerts => return Some(Action::Alerts(!on)),
            Id::Icon | Id::Theme | Id::Language => return Some(self.menu(id, m)),
            Id::Missing => return Some(Action::Missing),
            Id::Update => return Some(Action::Update),
            _ => {}
        }
        None
    }

    /// The options that just opened have to be in sight.
    fn show_options(&mut self, d: Device, m: &Model) {
        let last = self.item(Id::Name(d)).map(|i| self.layout.reveal(i, self.scroll));
        let Some(scroll) = last.filter(|_| self.open == Some(d)) else { return };
        let row = self.item(Id::Row(d)).map_or(scroll, |i| self.layout.reveal(i, scroll));
        if row != self.scroll {
            self.scroll = row;
            self.render(m);
        }
    }

    /// Shows the options of `id` in a Windows menu.
    fn menu(&mut self, id: Id, m: &Model) -> Action {
        let Some(area) = self.item(id).map(|i| i.area) else { return Action::Refresh };
        let area = Rect::new(area.x, area.y - self.scroll, area.w, area.h);
        let (_, options, now) = view::choice(id, m.settings, m.clock.lang);
        let picked = unsafe {
            menu_colors(if m.theme.is_light() { 3 } else { 2 }); // ForceLight, ForceDark
            let menu = CreatePopupMenu();
            for (i, option) in options.iter().enumerate() {
                let check = if i == now { MF_CHECKED } else { 0 };
                AppendMenuW(menu, MF_STRING | check, i + 1, wide(option).as_ptr());
                if id != Id::Icon && i == 0 {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
            }
            let mut place: TPMPARAMS = zeroed();
            place.cbSize = size_of::<TPMPARAMS>() as u32;
            place.rcExclude = area.pixels(self.canvas.s);
            MapWindowPoints(self.window, null_mut(), (&raw mut place.rcExclude).cast(), 2);
            let (x, y) = (place.rcExclude.right, place.rcExclude.bottom);
            let flags = TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_VERTICAL;
            let picked = TrackPopupMenuEx(menu, flags, x, y, self.window, &place);
            DestroyMenu(menu);
            picked as usize
        };
        self.touch = Touch::default();
        match (picked, id) {
            // The click that closed the menu was outside the window.
            (0, _) if !self.in_front() => Action::Close,
            (0, _) => Action::Refresh,
            (n, Id::Icon) => Action::Icon(n - 1),
            (n, Id::Language) => Action::Language(LANGS.get(n.wrapping_sub(2)).copied()),
            (1, _) => Action::Follow,
            (n, _) => Action::Theme(n - 2),
        }
    }

    fn key(&mut self, id: Option<Id>, key: VIRTUAL_KEY, m: &Model) -> Option<Action> {
        let arrow = match key {
            VK_LEFT => (-1, 0),
            VK_RIGHT => (1, 0),
            VK_UP => (0, -1),
            VK_DOWN => (0, 1),
            _ => (0, 0),
        };
        match (key, id) {
            (VK_TAB, _) => {
                let back = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
                self.step(back, m);
            }
            (VK_F5, _) => return Some(Action::Scan),
            (VK_ESCAPE, _) if self.page == Page::Settings => {
                self.keyboard = true;
                self.show(Page::Main, Id::OpenSettings, m);
            }
            (VK_ESCAPE, _) => return Some(Action::Close),
            (VK_RETURN | VK_SPACE, Some(id)) => {
                self.keyboard = true;
                return self.activate(id, m);
            }
            (_, Some(Id::Limit(d))) => {
                let limit = m.status.iter().find(|s| s.device == d).map_or(LIMIT_MIN, |s| s.limit);
                let value = limit as i32;
                let value = match key {
                    VK_PRIOR => value + 5,
                    VK_NEXT => value - 5,
                    VK_HOME => LIMIT_MIN as i32,
                    VK_END => LIMIT_MAX as i32,
                    _ => value + arrow.0 - arrow.1,
                };
                self.keyboard = true;
                let value = value.clamp(LIMIT_MIN as i32, LIMIT_MAX as i32) as u8;
                return Some(Action::Limit(d, value, true));
            }
            // Like a list with folders: up and down walk, right opens and left closes.
            (_, Some(Id::Row(d))) if arrow != (0, 0) => {
                self.keyboard = true;
                if arrow.0 != 0 {
                    self.open = match self.open {
                        Some(open) if open == d && arrow.0 < 0 => None,
                        _ if arrow.0 > 0 => Some(d),
                        open => open,
                    };
                }
                let now = m.status.iter().position(|s| s.device == d).unwrap_or(0) as i32;
                let to = (now + arrow.1).clamp(0, m.status.len() as i32 - 1) as usize;
                self.focus(Id::Row(m.status[to].device), m);
                if arrow.0 > 0 {
                    self.show_options(d, m);
                }
            }
            (VK_DOWN, Some(id)) if id.is_choice() => {
                self.keyboard = true;
                return Some(self.menu(id, m));
            }
            _ => {}
        }
        None
    }

    fn hover(&mut self, id: Option<Id>, m: &Model) {
        if self.touch.hover != id {
            self.touch.hover = id;
            self.render(m);
        }
    }

    /// The list follows the wheel and the scroll bar.
    fn scroll_to(&mut self, scroll: f32, m: &Model) {
        let scroll = scroll.clamp(0., self.layout.most());
        if scroll != self.scroll {
            self.scroll = scroll;
            // Another row may be under the pointer now.
            self.touch.hover = None;
            self.render(m);
        }
    }

    /// Mouse on the scroll bar. True when the message was for it.
    fn bar(&mut self, msg: &MSG, m: &Model) -> bool {
        let Some(thumb) = self.layout.thumb(self.scroll) else { return false };
        let s = self.canvas.s;
        let (x, y) = (msg.lParam as i16 as f32 / s, (msg.lParam >> 16) as i16 as f32 / s);
        match (msg.message, self.drag) {
            (WM_LBUTTONDOWN, _) if x >= WIDTH - EDGE && y >= HEAD => {
                if !(thumb.y..thumb.bottom()).contains(&y) {
                    // A press outside the thumb brings its middle there.
                    let to = (y - thumb.h / 2. - HEAD) * self.layout.pull();
                    self.scroll_to(to, m);
                }
                self.drag = Some((y, self.scroll));
                unsafe { SetCapture(self.window) };
            }
            (WM_MOUSEMOVE, Some((from, scroll))) => {
                self.scroll_to(scroll + (y - from) * self.layout.pull(), m);
            }
            (WM_LBUTTONUP | WM_CAPTURECHANGED, Some(_)) => {
                self.drag = None;
                unsafe { ReleaseCapture() };
            }
            _ => return false,
        }
        true
    }

    /// Handles a message of this window. The first value says whether it was used up.
    pub fn message(&mut self, msg: &MSG, m: &Model) -> (bool, Option<Action>) {
        if msg.message == WM_MOUSEWHEEL && self.layout.most() > 0. {
            let notches = (msg.wParam >> 16) as i16 as f32 / 120.;
            self.scroll_to(self.scroll - notches * ROW * 1.5, m);
            return (true, None);
        }
        if msg.hwnd == self.window && self.bar(msg, m) {
            return (true, None);
        }
        if msg.message == WM_LBUTTONDOWN {
            let (x, y) = (msg.lParam as i16 as i32, (msg.lParam >> 16) as i16 as i32);
            let mut at = POINT { x, y };
            unsafe { ClientToScreen(msg.hwnd, &mut at) };
            // The second press of a double click would hit whatever the first one brought there.
            let same = (at.x - self.press.x).abs() <= 8 && (at.y - self.press.y).abs() <= 8;
            if same && self.moved.is_some_and(|t| t.elapsed().as_millis() < 400) {
                return (true, None);
            }
            self.press = at;
        }
        if msg.hwnd == self.window {
            match msg.message {
                // A screen reader moving the focus makes the window lose and regain its place in
                // a blink: that is not a click outside.
                LEAVE if msg.wParam == 0 && self.in_front() => {}
                LEAVE => {
                    // The name first, so that clicking outside keeps what was typed.
                    let name = self.typed_name();
                    if name.is_some() {
                        unsafe { PostMessageW(self.window, LEAVE, 1, 0) };
                    }
                    return (true, name.or(Some(Action::Close)));
                }
                DPI => self.render(m),
                RENAMED => return (true, self.typed_name()),
                WM_LBUTTONDOWN => {
                    self.keyboard = false;
                    unsafe { SetFocus(self.window) };
                    self.render(m);
                }
                WM_KEYDOWN => return (true, self.key(None, msg.wParam as VIRTUAL_KEY, m)),
                _ => return (false, None),
            }
            return (true, None);
        }
        let Some(c) = self.children.iter().find(|c| c.window == msg.hwnd) else {
            return (false, None);
        };
        let (id, kind, window) = (c.id, c.kind, c.window);
        if kind == Control::Edit {
            return self.edit_message(msg, id, window, m);
        }
        let point = (msg.lParam as i16 as f32, (msg.lParam >> 16) as i16 as f32);
        let limit = |me: &Self, done: bool| {
            let (Id::Limit(d), Some(i)) = (id, me.item(id)) else { return None };
            let x = i.area.x + point.0 / me.canvas.s;
            Some(Action::Limit(d, limit_at(i.area, x), done))
        };
        match msg.message {
            WM_MOUSEMOVE => {
                if self.touch.pressed == Some(id) && kind == Control::Slider {
                    return (true, limit(self, false));
                }
                if self.touch.hover != Some(id) {
                    unsafe {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: window,
                            dwHoverTime: 0,
                        })
                    };
                    self.hover(Some(id), m);
                }
            }
            WM_MOUSELEAVE if self.touch.hover == Some(id) => self.hover(None, m),
            WM_LBUTTONDOWN => {
                self.keyboard = false;
                self.touch.pressed = Some(id);
                unsafe { SetCapture(window) };
                self.focus(id, m);
                if kind == Control::Slider {
                    return (true, limit(self, false));
                }
            }
            WM_LBUTTONUP if self.touch.pressed == Some(id) => {
                self.touch.pressed = None;
                unsafe { ReleaseCapture() };
                if kind == Control::Slider {
                    return (true, limit(self, true));
                }
                self.render(m);
                let mut r: RECT = unsafe { zeroed() };
                unsafe { GetClientRect(window, &mut r) };
                let inside = (0. ..r.right as f32).contains(&point.0)
                    && (0. ..r.bottom as f32).contains(&point.1);
                if inside {
                    return (true, self.activate(id, m));
                }
            }
            CLICKED => return (true, self.activate(id, m)),
            MOVED => {
                let Id::Limit(d) = id else { return (true, None) };
                let value = (msg.wParam as i32).clamp(LIMIT_MIN as i32, LIMIT_MAX as i32);
                return (true, Some(Action::Limit(d, value as u8, true)));
            }
            WM_KEYDOWN => return (true, self.key(Some(id), msg.wParam as VIRTUAL_KEY, m)),
            _ => return (false, None),
        }
        (true, None)
    }

    fn edit_message(
        &mut self,
        msg: &MSG,
        id: Id,
        window: HWND,
        m: &Model,
    ) -> (bool, Option<Action>) {
        match msg.message {
            WM_LBUTTONDOWN if self.keyboard => {
                self.keyboard = false;
                self.render(m);
                (false, None)
            }
            WM_KEYDOWN => match msg.wParam as VIRTUAL_KEY {
                VK_RETURN => {
                    let action = self.typed_name();
                    unsafe { SendMessageW(window, EM_SETSEL, 0, -1) };
                    (true, action)
                }
                VK_ESCAPE => {
                    // The first Esc gives the name back; the next one closes.
                    let shown = self.child(id).map(|c| c.name.clone()).unwrap_or_default();
                    if self.new_name().is_none() {
                        return (true, Some(Action::Close));
                    }
                    unsafe { SetWindowTextW(window, wide(&shown).as_ptr()) };
                    (true, None)
                }
                VK_TAB => (true, self.key(Some(id), VK_TAB, m)),
                VK_F5 => (true, Some(Action::Scan)),
                _ => (false, None),
            },
            _ => (false, None),
        }
    }
}

/// The name somebody typed over the one that was `shown`, which may be longer than names can be.
fn typed(shown: &str, text: &str) -> Option<String> {
    (text.trim() != shown.trim()).then(|| crate::settings::short_name(text))
}

/// Dark or light Windows menus: 1 follows Windows, 2 is dark and 3 is light. The two functions
/// have no public name; where they are missing the menus stay light.
pub fn menu_colors(mode: i32) {
    unsafe {
        let mut version: OSVERSIONINFOW = zeroed();
        version.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        // Before Windows 10 1903 these numbers belonged to other functions.
        if GetVersionExW(&mut version) == 0 || version.dwBuildNumber < 18362 {
            return;
        }
        let library =
            LoadLibraryExW(wide("uxtheme.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if library.is_null() {
            return;
        }
        let find = |ordinal: usize| GetProcAddress(library, ordinal as *const u8);
        if let (Some(set), Some(flush)) = (find(135), find(136)) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            set(mode);
            flush();
        }
    }
}

/// Small card over a full-screen game: Windows hides its own notifications there.
pub struct Notice {
    pub window: HWND,
    _canvas: Canvas,
}

impl Drop for Notice {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.window, BITMAP, 0);
            DestroyWindow(self.window);
        }
    }
}

impl Notice {
    pub fn open(low: &[Low], theme: &crate::themes::Theme, lang: Lang) -> Option<Self> {
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(monitor, &mut info);
            // Layered and transparent together let the clicks through to the game.
            let through = WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let style = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | through;
            let window = CreateWindowExW(
                style,
                wide(WINDOW).as_ptr(),
                wide(lang.words().almost_out).as_ptr(),
                WS_POPUP,
                info.rcMonitor.right - 10,
                info.rcMonitor.top,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if window.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
            DwmSetWindowAttribute(window, 33, (&2i32 as *const i32).cast(), 4);
            let s = GetDpiForWindow(window).max(96) as f32 / 96.;
            let r = view::notice_area(low.len()).pixels(s);
            let mut canvas = Canvas::new(r.right, r.bottom, s)?;
            view::notice(&mut canvas, low, theme, lang);
            SetWindowLongPtrW(window, BITMAP, canvas.dc as isize);
            let edge = (24. * s) as i32;
            let (x, y) = (info.rcMonitor.right - r.right - edge, info.rcMonitor.top + edge);
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(window, HWND_TOPMOST, x, y, r.right, r.bottom, flags);
            Some(Self { window, _canvas: canvas })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_model_is_not_a_typed_name() {
        let long = "Bose QuietComfort 35 Series 2";
        assert_eq!(typed(long, long), None);
        assert_eq!(typed("M800", " M800 "), None);
        assert_eq!(typed("M800", ""), Some(String::new()));
        assert_eq!(typed(long, "Fone"), Some("Fone".into()));
        assert_eq!(typed("M800", long), Some("Bose QuietComfort 35 Ser".into()));
    }
}
