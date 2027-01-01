// SPDX-License-Identifier: AGPL-3.0-only
//! What the little window contains and how it looks. No window handles here, so the tests can
//! draw every state into a bitmap.
use crate::{
    art,
    battery::{Kind, Reading},
    canvas::*,
    lang::{Lang, LANGS},
    phrase::{self, Clock, Device, Status},
    settings::{Settings, Startup, LIMIT_MAX, LIMIT_MIN},
    themes::{self, contrast, Theme, THEMES},
    update::{Update, VERSION},
};

pub const WIDTH: f32 = 328.;
/// Rows reach this close to the window edge; their contents start at PAD.
pub const EDGE: f32 = 8.;
const PAD: f32 = 16.;
pub const HEAD: f32 = 40.;
pub const ROW: f32 = 44.;
const OPTION: f32 = 32.;
/// Where the names of the devices and their options start.
const INDENT: f32 = 50.;
/// Rows shown at once before the list scrolls.
const MOST_ROWS: f32 = 10.;
/// Room for the top line, left of the settings button.
const TITLE: f32 = 264.;
const BODY: Font = regular(13.);
const STRONG: Font = semibold(13.);
const SMALL: Font = regular(12.);
const LEVEL: Font = regular(15.);
/// How much the row of an open device stands out from the background.
pub const OPEN: f32 = 0.07;
const LINE: f32 = 0.13;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Main,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Title,
    Help,
    Row(Device),
    LimitLabel,
    Limit(Device),
    InTray(Device),
    NameLabel,
    Name(Device),
    OpenSettings,
    Back,
    Startup,
    StartupNote,
    Alerts,
    Icon,
    Theme,
    Language,
    Missing,
    Update,
}

impl Id {
    /// Stays on top while the rest scrolls.
    pub fn fixed(self) -> bool {
        matches!(self, Id::Title | Id::OpenSettings | Id::Back)
    }
    /// Opens a menu with its options.
    pub fn is_choice(self) -> bool {
        matches!(self, Id::Icon | Id::Theme | Id::Language)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Label,
    Button,
    Check,
    Slider,
    Edit,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub id: Id,
    pub kind: Control,
    /// Where it is before any scrolling.
    pub area: Rect,
    /// Read aloud by a screen reader; also the visible text of labels and checks.
    pub name: String,
    /// Checked, open or important (0 or 1), or the slider position.
    pub value: i32,
}

pub struct Model<'a> {
    pub settings: &'a Settings,
    /// In the order of the screen.
    pub status: Vec<Status>,
    pub clock: Clock,
    pub searching: bool,
    pub startup: Startup,
    /// Windows refused the last change of "start with Windows".
    pub startup_failed: bool,
    pub theme: Theme,
    pub update: &'a Update,
}

impl Model<'_> {
    fn device(&self, d: Device) -> Option<&Status> {
        self.status.iter().find(|s| s.device == d)
    }
}

pub struct Layout {
    pub items: Vec<Item>,
    lines: Vec<Rect>,
    pub height: f32,
    /// Height of everything that scrolls.
    content: f32,
}

impl Layout {
    /// The part of the window that scrolls.
    pub fn list(&self) -> Rect {
        Rect::new(0., HEAD, WIDTH, self.height - HEAD)
    }
    /// How far the list can scroll. Zero when everything fits.
    pub fn most(&self) -> f32 {
        (self.content - self.list().h).max(0.)
    }
    /// The piece of the scroll bar that moves, when there is one.
    pub fn thumb(&self, scroll: f32) -> Option<Rect> {
        let (view, most) = (self.list().h, self.most());
        if most <= 0. {
            return None;
        }
        let h = (view * view / self.content).max(24.);
        let y = HEAD + (view - h) * (scroll / most).clamp(0., 1.);
        Some(Rect::new(WIDTH - 6., y, 3., h))
    }
    /// How much the list moves for each unit the thumb moves.
    pub fn pull(&self) -> f32 {
        let free = self.thumb(0.).map_or(1., |t| self.list().h - t.h);
        self.most() / free.max(1.)
    }
    /// The smallest scroll that shows the whole item.
    pub fn reveal(&self, item: &Item, scroll: f32) -> f32 {
        if item.id.fixed() {
            return scroll;
        }
        let (top, bottom) = (item.area.y - HEAD, item.area.bottom() - HEAD);
        // The first row shows the very top; the others leave a piece of the next one in sight.
        let least = bottom + EDGE - self.list().h;
        scroll.max(least).min(top).clamp(0., self.most())
    }
}

/// What the pointer and the keyboard are on.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Touch {
    pub hover: Option<Id>,
    pub pressed: Option<Id>,
    /// Focus reached with the keyboard: the ring is visible.
    pub ring: Option<Id>,
}

/// "Quantum 650: 26%, until Thursday". Also the text over the tray icon.
pub fn summary(s: &Status, clock: &Clock) -> String {
    let (name, line) = (&s.name, phrase::deadline(s, clock));
    match s.last {
        Some((reading, _)) => format!("{name}: {}, {line}", clock.lang.level(reading)),
        None => format!("{name}: {line}"),
    }
}

/// A setting picked from a menu: its name, the options and the current one.
pub fn choice(id: Id, s: &Settings, lang: Lang) -> (&'static str, Vec<&'static str>, usize) {
    let words = lang.words();
    match id {
        Id::Icon => {
            let now = if s.lowest { 2 } else { s.number as usize };
            (words.tray, words.tray_options.to_vec(), now)
        }
        Id::Language => {
            let own = LANGS.iter().map(|l| l.own_name());
            let now = s.lang.and_then(|l| LANGS.iter().position(|x| *x == l)).map_or(0, |i| i + 1);
            (words.language, [words.like_windows].into_iter().chain(own).collect(), now)
        }
        _ => {
            let names = THEMES.iter().enumerate().map(|(i, t)| match i {
                themes::LIGHT => words.white,
                themes::COPPER => words.copper,
                _ => t.name,
            });
            let now = if s.follow { 0 } else { 1 + s.theme(false) };
            (words.theme, [words.like_windows].into_iter().chain(names).collect(), now)
        }
    }
}

/// What the version row says and does.
fn update_value(update: &Update, lang: Lang) -> String {
    let words = lang.words();
    match update {
        Update::Unknown => words.check_now.into(),
        Update::Checking => words.checking.into(),
        Update::Latest => words.up_to_date.into(),
        Update::Ready(version) => lang.update_to(version),
        Update::Downloading | Update::Started => words.downloading.into(),
        Update::Failed => words.try_again.into(),
    }
}

struct Builder {
    out: Layout,
    y: f32,
}

impl Builder {
    fn add(&mut self, id: Id, kind: Control, area: Rect, name: impl Into<String>, value: i32) {
        self.out.items.push(Item { id, kind, area, name: name.into(), value });
    }
    /// A row of the settings, with a line over all but the first.
    fn setting(&mut self, id: Id, kind: Control, name: impl Into<String>, value: i32) {
        if self.y > HEAD {
            self.out.lines.push(Rect::new(PAD, self.y, WIDTH - 2. * PAD, 1.));
        }
        self.add(id, kind, Rect::new(EDGE, self.y + 3., WIDTH - 2. * EDGE, ROW - 5.), name, value);
        self.y += ROW;
    }
}

type Measure<'a> = &'a dyn Fn(&str, f32, Font) -> (f32, f32);

/// `tallest` is the height the screen has for the window.
pub fn layout(
    m: &Model,
    page: Page,
    open: Option<Device>,
    tallest: f32,
    measure: Measure,
) -> Layout {
    use_chinese(m.clock.lang == Lang::Zh);
    let out = Layout { items: vec![], lines: vec![], height: 0., content: 0. };
    let mut b = Builder { out, y: HEAD };
    match page {
        Page::Main => main_page(&mut b, m, open, measure),
        Page::Settings => settings_page(&mut b, m, measure),
    }
    // Whole pixels at any scale: the window has no half rows.
    let whole = (b.y + EDGE).ceil();
    // Rows over the limit scroll, and an open device may take the room of its options.
    let rows = match page {
        Page::Main => m.status.len() as f32 * ROW,
        Page::Settings => 0.,
    };
    let extra = (rows - (MOST_ROWS + 0.5) * ROW).max(0.);
    let extra = if rows > MOST_ROWS * ROW { extra.max(ROW / 2. + EDGE) } else { 0. };
    let mut height = (whole - extra).min(tallest);
    if height < whole && rows > 0. && open.is_none() {
        // Half a row at the bottom tells that there is more.
        height = HEAD + (((height - HEAD) / ROW - 0.5).floor().max(0.) + 0.5) * ROW;
    }
    b.out.height = height.max(HEAD + ROW).floor().min(whole);
    b.out.content = whole - HEAD;
    b.out
}

fn main_page(b: &mut Builder, m: &Model, open: Option<Device>, measure: Measure) {
    let (lang, words) = (m.clock.lang, m.clock.lang.words());
    let line = phrase::headline(&m.status, &m.clock);
    let title = if m.searching && !line.urgent {
        words.searching.into()
    } else if measure(&line.text, 1000., STRONG).0 <= TITLE {
        line.text
    } else {
        line.short
    };
    b.add(Id::Title, Control::Label, Rect::new(PAD, 4., TITLE, 36.), title, line.urgent as i32);
    let gear = Rect::new(WIDTH - EDGE - 32., 6., 32., 32.);
    // A newer version leaves a dot on the button.
    let (name, dot) = match m.update {
        Update::Ready(version) => (format!("{}. {}", words.settings, lang.update_to(version)), 1),
        _ => (words.settings.into(), 0),
    };
    b.add(Id::OpenSettings, Control::Button, gear, name, dot);
    for s in &m.status {
        let (d, open) = (s.device, open == Some(s.device));
        let more = if open { format!(". {}", words.options_open) } else { String::new() };
        let name = format!("{}, {}{more}", lang.kind(s.kind), summary(s, &m.clock));
        let area = Rect::new(EDGE, b.y, WIDTH - 2. * EDGE, ROW);
        b.add(Id::Row(d), Control::Button, area, name, open as i32);
        b.y += ROW;
        if open {
            options(b, m, s);
        }
    }
    if m.status.is_empty() {
        let w = WIDTH - 2. * PAD;
        let h = measure(words.empty_help, w, BODY).1;
        b.add(Id::Help, Control::Label, Rect::new(PAD, b.y, w, h), words.empty_help, 0);
        b.y += h + 10.;
        b.setting(Id::Missing, Control::Button, words.missing, 0);
    }
}

/// Under its device and tied to it by a thin line, like a folder in a list of notes.
fn options(b: &mut Builder, m: &Model, s: &Status) {
    let (d, words) = (s.device, m.clock.lang.words());
    b.y += 4.;
    let top = b.y;
    let right = WIDTH - EDGE;
    let label = |y: f32, w: f32| Rect::new(INDENT, y, w, OPTION);
    // Controllers that only tell four steps have no limit to choose.
    let steps = matches!(s.last, Some((Reading::About(_), _)));
    if !steps && !s.mute {
        // Without warnings the limit still decides when the drawing turns red.
        let what = if m.settings.alerts { words.warn_at } else { words.red_at };
        b.add(Id::LimitLabel, Control::Label, label(b.y, 122.), format!("{what} {}%", s.limit), 0);
        let track = Rect::new(176., b.y, right - 176., OPTION);
        b.add(Id::Limit(d), Control::Slider, track, what, s.limit as i32);
        b.y += OPTION;
    }
    if !s.mute {
        let row = Rect::new(INDENT - 8., b.y, right - INDENT + 8., OPTION);
        b.add(Id::InTray(d), Control::Check, row, words.show_in_tray, s.tray as i32);
        b.y += OPTION;
    }
    b.add(Id::NameLabel, Control::Label, label(b.y, 60.), words.name, 0);
    let field = Rect::new(136., b.y + 2., WIDTH - PAD - 136., OPTION - 4.);
    b.add(Id::Name(d), Control::Edit, field, s.name.as_str(), 0);
    b.y += OPTION;
    b.out.lines.push(Rect::new(26., top, 1., b.y - top));
    b.y += 4.;
}

fn settings_page(b: &mut Builder, m: &Model, measure: Measure) {
    let (lang, words) = (m.clock.lang, m.clock.lang.words());
    b.add(Id::Back, Control::Button, Rect::new(EDGE, 6., 32., 32.), words.back, 0);
    b.add(Id::Title, Control::Label, Rect::new(44., 4., 200., 36.), words.settings, 1);
    b.setting(Id::Startup, Control::Check, words.startup, (m.startup == Startup::On) as i32);
    let note = match m.startup {
        _ if m.startup_failed => words.startup_failed,
        Startup::Blocked => words.startup_blocked,
        Startup::Elsewhere => words.startup_elsewhere,
        _ => "",
    };
    if !note.is_empty() {
        let w = WIDTH - 2. * PAD;
        let h = measure(note, w, SMALL).1;
        b.add(Id::StartupNote, Control::Label, Rect::new(PAD, b.y - 2., w, h), note, 0);
        b.y += h + 8.;
    }
    b.setting(Id::Alerts, Control::Check, words.alerts, m.settings.alerts as i32);
    for id in [Id::Icon, Id::Theme, Id::Language] {
        let (name, options, now) = choice(id, m.settings, lang);
        b.setting(id, Control::Button, format!("{name}: {}", options[now]), 0);
    }
    b.setting(Id::Missing, Control::Button, words.missing, 0);
    let name = format!("{} {VERSION}: {}", words.version, update_value(m.update, lang));
    b.setting(Id::Update, Control::Button, name, matches!(m.update, Update::Ready(_)) as i32);
}

/// Background of the name field: the edit control needs the same colour.
pub fn field_color(t: &Theme) -> u32 {
    t.lift(0.06)
}

pub fn draw(c: &mut Canvas, l: &Layout, m: &Model, touch: Touch, scroll: f32) {
    let t = &m.theme;
    use_chinese(m.clock.lang == Lang::Zh);
    c.clear(t.bg);
    let down = |r: Rect| Rect::new(r.x, r.y - scroll, r.w, r.h);
    c.clip(Some(l.list()));
    for line in &l.lines {
        let (line, snap) = (down(*line), |v: f32| (v * c.s).round() / c.s);
        c.fill(Rect::new(snap(line.x), snap(line.y), line.w, line.h), 0., t.lift(LINE));
    }
    for fixed in [false, true] {
        for item in l.items.iter().filter(|i| i.id.fixed() == fixed) {
            let at = |id: Option<Id>| id == Some(item.id);
            let lift = if at(touch.pressed) {
                0.10
            } else if at(touch.hover) {
                0.05
            } else {
                0.
            };
            let area = if fixed { item.area } else { down(item.area) };
            draw_item(c, item, area, m, lift);
            if at(touch.ring) {
                c.outline(area, 5., 2., t.accent);
            }
        }
        c.clip(None);
    }
    if let Some(thumb) = l.thumb(scroll) {
        c.fill(thumb, 1.5, t.lift(0.4));
    }
}

fn draw_item(c: &mut Canvas, item: &Item, r: Rect, m: &Model, lift: f32) {
    let (t, lang) = (&m.theme, m.clock.lang);
    let on = item.value != 0;
    let right = WIDTH - PAD;
    let label = Rect::new(if r.x == EDGE { PAD } else { INDENT }, r.y, 220., r.h);
    match item.id {
        Id::Title if on => c.text(&item.name, r, STRONG, t.ink, Align::Left),
        Id::Title => c.text(&item.name, r, BODY, t.muted, Align::Left),
        Id::LimitLabel | Id::NameLabel => c.text(&item.name, r, BODY, t.ink, Align::Left),
        Id::Help => c.paragraph(&item.name, r, BODY, t.ink),
        Id::StartupNote => {
            c.paragraph(&item.name, r, SMALL, if m.startup_failed { t.low } else { t.muted })
        }
        Id::Limit(_) => slider(c, item, r, t, lift),
        Id::Name(_) => {
            c.fill(r, 5., field_color(t));
            c.outline(r, 5., 1., t.lift(0.16));
        }
        _ => {
            let lift = lift + if matches!(item.id, Id::Row(_)) && on { OPEN } else { 0. };
            if lift > 0. {
                c.fill(r, 5., t.lift(lift));
            }
            let y = r.y + r.h / 2.;
            match item.id {
                Id::Row(d) => {
                    if let Some(s) = m.device(d) {
                        device(c, r, s, m);
                    }
                }
                Id::Icon | Id::Theme | Id::Language => {
                    let (name, options, now) = choice(item.id, m.settings, lang);
                    c.text(name, label, BODY, t.ink, Align::Left);
                    let value = Rect::new(right - 160., r.y, 140., r.h);
                    c.text(options[now], value, BODY, t.ink, Align::Right);
                    c.line((right - 9., y - 1.5), (right - 5., y + 2.5), 1.4, t.muted);
                    c.line((right - 5., y + 2.5), (right - 1., y - 1.5), 1.4, t.muted);
                }
                // An arrow out of the window: it opens the browser.
                Id::Missing => {
                    c.text(&item.name, label, BODY, t.ink, Align::Left);
                    c.line((right - 9., y + 4.), (right - 1., y - 4.), 1.4, t.muted);
                    c.line((right - 7., y - 4.), (right - 1., y - 4.), 1.4, t.muted);
                    c.line((right - 1., y - 4.), (right - 1., y + 2.), 1.4, t.muted);
                }
                Id::Update => {
                    let name = format!("{} {VERSION}", lang.words().version);
                    c.text(&name, label, BODY, t.ink, Align::Left);
                    let value = Rect::new(right - 160., r.y, 160., r.h);
                    let (font, color) = if on { (STRONG, t.ink) } else { (BODY, t.muted) };
                    c.text(&update_value(m.update, lang), value, font, color, Align::Right);
                }
                Id::OpenSettings | Id::Back => {
                    let ink = if lift > 0. { t.ink } else { t.muted };
                    let (x, y) = (r.x + 6., r.y + 6.);
                    if item.id == Id::Back {
                        c.line((x + 4., y + 10.), (x + 16., y + 10.), 1.4, ink);
                        c.line((x + 4., y + 10.), (x + 9., y + 5.), 1.4, ink);
                        c.line((x + 4., y + 10.), (x + 9., y + 15.), 1.4, ink);
                    } else {
                        sliders(c, x, y, ink);
                        if on {
                            c.fill(Rect::new(x + 15., y + 1., 7., 7.), 3.5, t.accent);
                        }
                    }
                }
                _ => {
                    c.text(&item.name, label, BODY, t.ink, Align::Left);
                    switch(c, right - 32., y - 9., on, t);
                }
            }
        }
    }
}

/// Symbol of the settings button: two adjustable lines.
fn sliders(c: &mut Canvas, x: f32, y: f32, ink: u32) {
    for (row, knob) in [(6.5, 12.5), (13.5, 7.5)] {
        c.line((x + 4., y + row), (x + knob - 2.4, y + row), 1.4, ink);
        c.line((x + knob + 2.4, y + row), (x + 16., y + row), 1.4, ink);
        c.outline(Rect::new(x + knob - 2.7, y + row - 2.7, 5.4, 5.4), 2.7, 1.4, ink);
    }
}

/// Colour of the knob of a switch that is on.
fn knob(t: &Theme) -> u32 {
    let good = [0xFFFFFF, t.bg].into_iter().find(|c| contrast(*c, t.accent) >= 3.);
    good.unwrap_or(0x000000)
}

fn switch(c: &mut Canvas, x: f32, y: f32, on: bool, t: &Theme) {
    let area = Rect::new(x, y, 32., 18.);
    if on {
        c.fill(area, 9., t.accent);
        c.fill(Rect::new(x + 17., y + 3., 12., 12.), 6., knob(t));
    } else {
        c.outline(area, 9., 1.2, t.lift(0.55));
        c.fill(Rect::new(x + 4., y + 4., 10., 10.), 5., t.lift(0.55));
    }
}

/// Ends of the slider track inside its area.
pub fn track(area: Rect) -> (f32, f32) {
    (area.x + 12., area.right() - 14.)
}

pub fn limit_at(area: Rect, x: f32) -> u8 {
    let (a, b) = track(area);
    let f = ((x - a) / (b - a)).clamp(0., 1.);
    LIMIT_MIN + (f * (LIMIT_MAX - LIMIT_MIN) as f32).round() as u8
}

fn slider(c: &mut Canvas, item: &Item, r: Rect, t: &Theme, lift: f32) {
    let (a, b) = track(r);
    let f = (item.value - LIMIT_MIN as i32) as f32 / (LIMIT_MAX - LIMIT_MIN) as f32;
    let (x, y) = (a + (b - a) * f, r.y + r.h / 2.);
    c.line((a, y), (b, y), 2., t.lift(0.35));
    c.line((a, y), (x, y), 2., t.accent);
    let k = if lift > 0. { 7. } else { 6. };
    c.fill(Rect::new(x - k, y - k, 2. * k, 2. * k), k, t.accent);
}

/// Colour of a device: grey when the level is old, red when it is time to charge.
fn ink(s: &Status, m: &Model) -> u32 {
    match (s.live, phrase::due(s, &m.clock)) {
        (false, _) => m.theme.muted,
        (_, true) => m.theme.low,
        _ => m.theme.ink,
    }
}

/// Room for the level at the right end of a row: a number or the name of a step.
const LEVEL_WIDTH: [f32; 2] = [48., 58.];

fn device(c: &mut Canvas, r: Rect, s: &Status, m: &Model) {
    let (t, ink) = (&m.theme, ink(s, m));
    let percent = s.last.map(|(reading, _)| reading.percent());
    // Half a unit to the right and down puts the edges of the drawing on whole pixels.
    art::draw(c, s.kind, Rect::new(14.5, r.y + 10.5, 24., 24.), percent, 1.4, ink);
    let step = matches!(s.last, Some((Reading::About(_), _)));
    let room = LEVEL_WIDTH[step as usize];
    let wide = WIDTH - PAD - room - 4. - INDENT;
    let text = |y: f32, h: f32| Rect::new(INDENT, r.y + y, wide, h);
    c.text(&s.name, text(4., 19.), BODY, t.ink, Align::Left);
    c.text(&phrase::deadline(s, &m.clock), text(22., 17.), SMALL, t.muted, Align::Left);
    let level = s.last.map_or("–".into(), |(reading, _)| m.clock.lang.level(reading));
    let font = if step { BODY } else { LEVEL };
    let area = Rect::new(WIDTH - PAD - room, r.y, room, r.h);
    c.text(&level, area, font, ink, Align::Right);
}

/// One line of the card shown over a full-screen game.
pub struct Low {
    pub kind: Kind,
    pub name: String,
    pub reading: Reading,
}

pub fn notice(c: &mut Canvas, low: &[Low], t: &Theme, lang: Lang) {
    use_chinese(lang == Lang::Zh);
    c.clear(t.bg);
    for (i, d) in low.iter().enumerate() {
        let y = i as f32 * NOTICE_ROW;
        let percent = Some(d.reading.percent());
        art::draw(c, d.kind, Rect::new(16., y + 16., 40., 40.), percent, 2., t.low);
        let title = lang.low(&d.name, d.reading);
        c.text(&title, Rect::new(72., y + 14., 216., 24.), semibold(16.), t.low, Align::Left);
        let text = Rect::new(72., y + 38., 216., 20.);
        c.text(lang.words().charge_now, text, BODY, t.ink, Align::Left);
    }
}
const NOTICE_ROW: f32 = 60.;
pub fn notice_area(devices: usize) -> Rect {
    Rect::new(0., 0., 300., 12. + NOTICE_ROW * devices as f32)
}

#[cfg(test)]
#[path = "view_tests.rs"]
pub mod tests;
