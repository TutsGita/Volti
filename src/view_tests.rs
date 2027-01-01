// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::{
    battery::{Level, Step, KINDS},
    phrase::tests::{about, charging, live, never, off, CLOCK},
    themes::mix,
    tray,
};
use Kind::*;

fn model<'a>(settings: &'a Settings, status: Vec<Status>, lang: Lang) -> Model<'a> {
    Model {
        settings,
        status: status
            .into_iter()
            .enumerate()
            .map(|(i, s)| Status { device: Device(i as u16), ..s })
            .collect(),
        clock: Clock { lang, ..CLOCK },
        searching: false,
        startup: Startup::On,
        startup_failed: false,
        theme: THEMES[settings.theme(false)],
        update: &Update::Latest,
    }
}
fn usual() -> Vec<Status> {
    vec![live(Headset, 84, Some(4)), live(Mouse, 45, Some(21))]
}
/// The list of the page chosen for GitHub.
fn five() -> Vec<Status> {
    vec![
        live(Keyboard, 12, Some(0)),
        live(Mouse, 39, Some(15)),
        about(Step::Medium),
        live(Earbuds, 82, Some(4)),
        live(Headset, 89, Some(2)),
    ]
}
fn many(n: usize) -> Vec<Status> {
    let more = vec![
        charging(Speaker, 46),
        live(Watch, 64, Some(1)),
        Status { name: "Xbox Wireless Controller".into(), ..live(Controller, 71, None) },
        off(Keyboard, 30, 3000),
        Status { name: "Cloud Stinger".into(), mute: true, ..never(Headset) },
        live(Other, 55, None),
        off(Mouse, 90, 1200),
    ];
    five().into_iter().chain(more).take(n).collect()
}

const TALL: f32 = 1000.;

fn render_in(
    m: &Model,
    page: Page,
    open: Option<Device>,
    s: f32,
    touch: Touch,
    (tallest, scroll): (f32, f32),
) -> (Canvas, Layout) {
    let small = Canvas::new(1, 1, s).unwrap();
    let l = layout(m, page, open, tallest, &|t, w, f| small.measure(t, w, f));
    let px = |v: f32| (v * s).round() as i32;
    let mut c = Canvas::new(px(WIDTH), px(l.height), s).unwrap();
    draw(&mut c, &l, m, touch, scroll.min(l.most()));
    (c, l)
}
fn render(m: &Model, page: Page, open: Option<Device>, s: f32) -> (Canvas, Layout) {
    render_in(m, page, open, s, Touch::default(), (TALL, 0.))
}

/// Every state worth testing: (file name, model, page, open device).
fn each_state(lang: Lang, mut run: impl FnMut(&str, &Model, Page, Option<Device>)) {
    let s = Settings::default();
    let first = Some(Device(0));
    let mut main = |name: &str, all: Vec<Status>, open: Option<Device>| {
        run(name, &model(&s, all, lang), Page::Main, open);
    };
    main("0", vec![], None);
    main("1", vec![live(Mouse, 45, Some(21))], None);
    main("1-open", vec![live(Mouse, 45, Some(21))], first);
    main("2", usual(), None);
    main("3", many(3), None);
    main("5", five(), None);
    main("5-open", five(), first);
    main("5-steps-open", five(), Some(Device(2)));
    main("10", many(10), None);
    main("10-open", many(10), Some(Device(9)));
    main("12", many(12), None);
    main("off", vec![off(Headset, 84, 1200), off(Mouse, 3, 3000)], None);
    main("critical", vec![live(Mouse, 4, None), about(Step::Empty)], None);
    main("two-low", vec![live(Keyboard, 18, Some(0)), live(Headset, 9, None)], None);
    run("settings", &model(&s, usual(), lang), Page::Settings, None);
    let named = Settings { alerts: false, follow: true, number: true, lowest: true, ..s.clone() };
    let long = |s: Status, name: &str| Status { name: name.into(), ..s };
    let names = vec![
        long(live(Headset, 84, Some(4)), "Fone WWWWWWWWWWWWWWWWWWW"),
        long(live(Keyboard, 4, None), "Teclado da mesa do escri"),
    ];
    run("long-names", &model(&named, names, lang), Page::Main, first);
    for (name, startup, failed, update) in [
        ("settings-failed", Startup::Off, true, Update::Ready("2.10.12".into())),
        ("settings-blocked", Startup::Blocked, false, Update::Failed),
        ("settings-elsewhere", Startup::Elsewhere, false, Update::Downloading),
    ] {
        let mut m = model(&named, usual(), lang);
        (m.startup, m.startup_failed, m.update) = (startup, failed, &update);
        run(name, &m, Page::Settings, None);
    }
}

#[test]
fn nothing_overlaps_or_leaves_the_window() {
    for lang in LANGS {
        for scale in [1., 1.25, 1.5, 2.] {
            each_state(lang, |name, m, page, open| {
                let (_, l) = render(m, page, open, scale);
                let bottom = HEAD + l.content;
                for (i, a) in l.items.iter().enumerate() {
                    let r = a.area;
                    assert!(
                        r.x >= 0. && r.y >= 0. && r.right() <= WIDTH && r.bottom() <= bottom,
                        "{name}: {:?} leaves the window",
                        a.id
                    );
                    assert!(a.id.fixed() == (r.y < HEAD), "{name}: {:?}", a.id);
                    for b in &l.items[i + 1..] {
                        let apart = r.right() <= b.area.x
                            || b.area.right() <= r.x
                            || r.bottom() <= b.area.y
                            || b.area.bottom() <= r.y;
                        assert!(apart, "{name}: {:?} and {:?} overlap", a.id, b.id);
                    }
                }
            });
        }
    }
}

/// With the test above: nothing painted can touch what belongs to something else.
#[test]
fn everything_is_painted_inside_its_own_area() {
    for (lang, scale) in
        [(Lang::Pt, 1.), (Lang::En, 1.25), (Lang::Zh, 1.5), (Lang::Pt, 1.75), (Lang::En, 2.)]
    {
        each_state(lang, |name, m, page, open| {
            let (_, l) = render(m, page, open, scale);
            let px = |v: f32| (v * scale).round() as i32;
            let mut c = Canvas::new(px(WIDTH), px(HEAD + l.content), scale).unwrap();
            let (w, bg) = (c.w, m.theme.bg);
            // At 125% an edge may fall in the middle of a pixel.
            let edge = (scale.fract() != 0.) as i32;
            for item in &l.items {
                let r = item.area.pixels(scale);
                for line in &l.lines {
                    let (a, b) = (item.area, line);
                    let apart = b.bottom() <= a.y || a.bottom() <= b.y || b.right() <= a.x;
                    assert!(apart, "{name} at {scale}: a line crosses {:?}", item.id);
                }
                c.clear(bg);
                draw_item(&mut c, item, item.area, m, 0.);
                let out = c.pixels().iter().enumerate().find(|(i, p)| {
                    let (x, y) = (*i as i32 % w, *i as i32 / w);
                    let inside = (r.left - edge..r.right + edge).contains(&x)
                        && (r.top - edge..r.bottom + edge).contains(&y);
                    **p & 0xFFFFFF != bg && !inside
                });
                let out = out.map(|(i, _)| (i as i32 % w, i as i32 / w));
                assert!(
                    out.is_none(),
                    "{name} at {scale}: {:?} paints outside, at {out:?}",
                    item.id
                );
            }
        });
    }
}

#[test]
fn the_limit_says_what_it_still_does_without_warnings() {
    let label = |alerts| {
        let settings = Settings { alerts, ..Settings::default() };
        let m = model(&settings, usual(), Lang::Pt);
        let l = render(&m, Page::Main, Some(Device(1)), 1.).1;
        let find = |id| l.items.iter().find(|i| i.id == id).unwrap().name.clone();
        (find(Id::LimitLabel), find(Id::Limit(Device(1))))
    };
    assert_eq!(label(true), ("Avisar com 20%".into(), "Avisar com".into()));
    assert_eq!(label(false), ("Vermelho com 20%".into(), "Vermelho com".into()));
}

#[test]
fn four_steps_have_no_limit_to_choose() {
    let settings = Settings::default();
    let m = model(&settings, five(), Lang::Pt);
    let ids = |open: u16| {
        let l = render(&m, Page::Main, Some(Device(open)), 1.).1;
        l.items.iter().map(|i| i.id).collect::<Vec<_>>()
    };
    assert!(ids(1).contains(&Id::Limit(Device(1))));
    assert!(!ids(2).contains(&Id::Limit(Device(2))) && ids(2).contains(&Id::InTray(Device(2))));
}

#[test]
fn fixed_texts_fit_without_dots() {
    for lang in LANGS {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            fixed_texts_fit(lang, scale);
        }
    }
}

fn fixed_texts_fit(lang: Lang, scale: f32) {
    use_chinese(lang == Lang::Zh);
    let c = Canvas::new(1, 1, scale).unwrap();
    let wide = |t: &str, font| c.measure(t, 1000., font).0;
    each_state(lang, |name, m, page, open| {
        let (_, l) = render(m, page, open, 1.);
        for i in &l.items {
            let (room, font) = match i.id {
                Id::Title => (i.area.w, STRONG),
                Id::LimitLabel | Id::NameLabel => (i.area.w, BODY),
                Id::Missing => (220., BODY),
                _ if i.kind == Control::Check => (WIDTH - PAD - 32. - i.area.x - 16., BODY),
                _ => continue,
            };
            let w = wide(&i.name, font);
            assert!(w <= room, "{name}: \"{}\" needs {w} and has {room}", i.name);
        }
        for s in &m.status {
            let when = phrase::deadline(s, &m.clock);
            assert!(wide(&when, SMALL) <= WIDTH - PAD - 52. - INDENT, "{when}");
        }
    });
    use phrase::Urgency::*;
    for (kind, _) in KINDS {
        for when in [Now, Today, Before(2, 1), Before(3, 3), Soon] {
            for who in [lang.the(kind, None), lang.devices(10)] {
                let title = lang.charge(&who, when);
                let w = wide(&title, STRONG);
                // The longest speaker title loses its end to three dots.
                let long = kind == Speaker && when == Soon && lang == Lang::Pt;
                assert!(w <= TITLE || long, "at {scale}: \"{title}\" needs {w}");
            }
        }
    }
    for id in [Id::Icon, Id::Theme, Id::Language] {
        let (name, options, _) = choice(id, &Settings::default(), lang);
        for option in options {
            assert!(wide(option, BODY) <= 140. && wide(name, BODY) <= 136., "{name} {option}");
        }
    }
    for step in [Step::Empty, Step::Low, Step::Medium, Step::Full] {
        assert!(wide(lang.step(step), BODY) <= LEVEL_WIDTH[1], "{step:?}");
    }
    for update in [
        Update::Unknown,
        Update::Checking,
        Update::Latest,
        Update::Ready("10.10.10".into()),
        Update::Failed,
    ] {
        assert!(wide(&update_value(&update, lang), STRONG) <= 160., "{update:?}");
    }
}

#[test]
fn options_open_under_their_own_device() {
    let settings = Settings::default();
    let m = model(&settings, usual(), Lang::Pt);
    let (_, closed) = render(&m, Page::Main, None, 1.);
    assert_eq!(closed.height, 136.);
    for (open, order) in [(Device(0), [0, 1, 2]), (Device(1), [0, 2, 1])] {
        let (_, l) = render(&m, Page::Main, Some(open), 1.);
        let y = |id: Id| l.items.iter().find(|i| i.id == id).unwrap().area.y;
        let rows = [Id::Row(Device(0)), Id::Limit(open), Id::Row(Device(1))];
        let rows = order.map(|i| y(rows[i]));
        assert!(rows.is_sorted_by(|a, b| a < b), "{open:?}: {rows:?}");
    }
}

#[test]
fn a_long_list_scrolls_and_shows_half_a_row() {
    let settings = Settings::default();
    let height = |n: usize, open: Option<Device>, tallest: f32| {
        let m = model(&settings, many(n), Lang::Pt);
        let l = render_in(&m, Page::Main, open, 1., Touch::default(), (tallest, 0.)).1;
        (l.height, l.most())
    };
    assert_eq!(height(10, None, TALL), (488., 0.), "ten rows fit");
    let (tall, most) = height(12, None, TALL);
    assert_eq!((tall, most), (HEAD + 10.5 * ROW, 1.5 * ROW + EDGE));
    // A small screen: 400 units hold seven rows and a half, not eight.
    assert_eq!(height(10, None, 400.).0, HEAD + 7.5 * ROW);
    let (_, more) = height(10, Some(Device(0)), 400.);
    assert!(more > 0.);
    for tallest in [60., 90., 120., 300., 555.] {
        for n in 1..12 {
            let (h, _) = height(n, None, tallest);
            assert!(h <= tallest.max(HEAD + ROW), "{n} devices in {tallest}: {h}");
        }
    }
}

#[test]
fn the_scroll_bar_goes_from_end_to_end() {
    let settings = Settings::default();
    let m = model(&settings, many(12), Lang::Pt);
    let (_, l) = render(&m, Page::Main, None, 1.);
    let (top, bottom) = (l.thumb(0.).unwrap(), l.thumb(l.most()).unwrap());
    assert_eq!((top.y, bottom.bottom().round()), (HEAD, l.height));
    let moved = (bottom.y - top.y) * l.pull();
    assert!((moved - l.most()).abs() < 0.01, "{moved}");
    let row = |i: u16| l.items.iter().find(|x| x.id == Id::Row(Device(i))).unwrap();
    assert_eq!(l.reveal(row(0), 50.), 0.);
    assert_eq!(l.reveal(row(3), 0.), 0., "already in sight");
    assert_eq!(l.reveal(row(11), 0.), l.most());
    let (_, short) = render(&model(&settings, usual(), Lang::Pt), Page::Main, None, 1.);
    assert!(short.thumb(0.).is_none());
}

#[test]
fn what_scrolls_never_paints_over_the_top_line() {
    let settings = Settings::default();
    let m = model(&settings, many(12), Lang::Pt);
    for scale in [1., 1.5] {
        let picture = |scroll| {
            let (mut c, _) =
                render_in(&m, Page::Main, None, scale, Touch::default(), (TALL, scroll));
            let top = (c.w as f32 * (HEAD * scale)) as usize;
            (c.pixels()[..top].to_vec(), c.pixels()[top..].to_vec())
        };
        let (still, moved) = (picture(0.), picture(30.));
        assert!(still.0 == moved.0, "the top line changed");
        assert!(still.1 != moved.1, "the list moved");
    }
}

#[test]
fn an_empty_window_says_what_to_do() {
    let settings = Settings::default();
    let m = model(&settings, vec![], Lang::Pt);
    let (_, l) = render(&m, Page::Main, None, 1.);
    assert_eq!(l.items[0].name, "Nenhum aparelho encontrado");
    assert!(
        l.items.iter().any(|i| i.id == Id::Help) && l.items.iter().any(|i| i.id == Id::Missing)
    );
}

#[test]
fn the_top_line_tells_about_a_search_unless_something_must_be_charged() {
    let settings = Settings::default();
    let title = |first: Status| {
        let mut m = model(&settings, vec![first, live(Mouse, 45, Some(21))], Lang::Pt);
        m.searching = true;
        render(&m, Page::Main, None, 1.).1.items[0].name.clone()
    };
    assert_eq!(title(live(Headset, 84, Some(4))), "Procurando aparelhos…");
    assert_eq!(title(live(Headset, 18, Some(0))), "Carregue o Quantum 650 hoje");
}

#[test]
fn slider_ends_reach_the_limits() {
    let r = Rect::new(100., 0., 150., 30.);
    assert_eq!((limit_at(r, 0.), limit_at(r, 900.)), (LIMIT_MIN, LIMIT_MAX));
    let (a, b) = track(r);
    assert_eq!(limit_at(r, a + (b - a) * 15. / 55.), 20);
}

#[test]
fn switches_can_be_told_apart_in_every_theme() {
    for t in THEMES {
        assert!(contrast(knob(&t), t.accent) >= 3., "{} on", t.name);
        assert!(contrast(t.lift(0.55), t.bg) >= 3., "{} off", t.name);
    }
}

fn save(c: &mut Canvas, path: &std::path::Path) {
    let (w, h) = (c.w, c.h);
    let len = (w * h * 4) as u32;
    let mut out = b"BM".to_vec();
    for n in [54 + len, 0, 54, 40, w as u32, (-h) as u32, 0x200001, 0, len, 0, 0, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    out.extend(c.pixels().iter().flat_map(|p| p.to_le_bytes()));
    std::fs::write(path, out).unwrap();
}

/// The sample controller has no name of its own.
fn translate(m: &mut Model, lang: Lang) {
    for s in m.status.iter_mut().filter(|s| s.name == "Controle") {
        s.name = lang.kind(s.kind).into();
    }
}

/// Writes pictures of every state when VOLTI_PICTURES names a folder.
#[test]
fn pictures() {
    let Some(folder) = std::env::var_os("VOLTI_PICTURES") else { return };
    let ready = Update::Ready("2.1.0".into());
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();
    for lang in LANGS {
        each_state(lang, |name, m, page, open| {
            for (kind, theme) in [("dark", m.theme), ("light", THEMES[themes::LIGHT])] {
                let mut m = Model { theme, status: m.status.clone(), ..*m };
                translate(&mut m, lang);
                let (mut c, l) = render(&m, page, open, 2.);
                // In the window the name is a text box of Windows.
                for i in l.items.iter().filter(|i| i.kind == Control::Edit) {
                    let r = Rect::new(i.area.x + 8., i.area.y, i.area.w - 16., i.area.h);
                    c.text(&i.name, r, BODY, m.theme.ink, Align::Left);
                }
                save(&mut c, &folder.join(format!("{}-{name}-{kind}.bmp", lang.code())));
            }
        });
    }
    let s = Settings::default();
    for (i, t) in THEMES.iter().enumerate() {
        for lang in LANGS {
            let mut m = model(&s, five(), lang);
            m.theme = *t;
            translate(&mut m, lang);
            let name = format!("{}-theme-{i}.bmp", lang.code());
            save(&mut render(&m, Page::Main, None, 2.).0, &folder.join(name));
        }
    }
    let mut m = model(&s, usual(), Lang::Pt);
    m.update = &ready;
    save(&mut render(&m, Page::Main, None, 2.).0, &folder.join("update.bmp"));
    let m = model(&s, many(12), Lang::Pt);
    let ring = Touch { ring: Some(Id::Row(Device(3))), ..Touch::default() };
    let (mut c, _) = render_in(&m, Page::Main, None, 2., ring, (TALL, 40.));
    save(&mut c, &folder.join("scrolled.bmp"));

    let low = [
        Low { kind: Headset, name: "Quantum 650".into(), reading: percent(5) },
        Low { kind: Controller, name: "Controle".into(), reading: Reading::About(Step::Empty) },
    ];
    let r = notice_area(low.len()).pixels(2.);
    let mut c = Canvas::new(r.right, r.bottom, 2.).unwrap();
    notice(&mut c, &low, &THEMES[0], Lang::Pt);
    save(&mut c, &folder.join("notice.bmp"));

    // For the page on GitHub: the list and the devices enlarged, white on black.
    for (kind, theme) in [("dark", THEMES[0]), ("light", THEMES[themes::LIGHT])] {
        for lang in LANGS {
            let mut m = model(&s, five(), lang);
            m.theme = theme;
            translate(&mut m, lang);
            let name = format!("{}-large-{kind}.bmp", lang.code());
            save(&mut render(&m, Page::Main, None, 4.).0, &folder.join(name));
        }
    }
    for (kind, word) in KINDS {
        for level in [12, 25, 39, 50, 64, 82, 89] {
            let mut c = Canvas::new(520, 520, 20.).unwrap();
            c.clear(0);
            art::draw(&mut c, kind, Rect::new(1., 1., 24., 24.), Some(level), 1.4, 0xFFFFFF);
            save(&mut c, &folder.join(format!("device-{word}-{level}.bmp")));
        }
    }

    // The card over games and the icons beside the clock.
    let low = [Low { kind: Headset, name: "Quantum 650".into(), reading: percent(5) }];
    let r = notice_area(1).pixels(4.);
    for (kind, theme) in [("dark", THEMES[0]), ("light", THEMES[themes::LIGHT])] {
        for lang in LANGS {
            let mut c = Canvas::new(r.right, r.bottom, 4.).unwrap();
            notice(&mut c, &low, &theme, lang);
            save(&mut c, &folder.join(format!("{}-notice-{kind}.bmp", lang.code())));
        }
        let (light, shown) = (kind == "light", five());
        let mut c = Canvas::new(shown.len() as i32 * 56, 32, 1.).unwrap();
        c.clear(tray::TASKBAR[light as usize]);
        for (i, s) in shown.iter().enumerate() {
            let color = tray::color(light, true, phrase::due(s, &CLOCK));
            let reading = s.last.map(|(reading, _)| reading);
            let icon = tray::pixels(s.kind, reading, false, color, 32);
            let w = c.w as usize;
            for (at, v) in icon.into_iter().enumerate() {
                let p = &mut c.pixels()[at / 32 * w + i * 56 + 12 + at % 32];
                *p = mix(*p, v & 0xFFFFFF, (v >> 24) as f32 / 255.);
            }
        }
        save(&mut c, &folder.join(format!("tray-{kind}.bmp")));
    }

    // Tray icons: real size and enlarged eight times, on both taskbars.
    let mut c = Canvas::new(10 * 150, 2 * 150, 1.).unwrap();
    for (row, light) in [false, true].into_iter().enumerate() {
        let bar = tray::TASKBAR[light as usize];
        c.fill(Rect::new(0., row as f32 * 150., 1500., 150.), 0., bar);
        let kinds = KINDS.map(|(kind, _)| (kind, 55, false));
        let more = [(Headset, 9, false), (Mouse, 45, true)];
        for (i, (kind, p, number)) in kinds.into_iter().chain(more).enumerate() {
            let color = tray::color(light, true, p <= 20);
            let icon = tray::pixels(kind, Some(percent(p)), number, color, 16);
            let mut put = |x0: usize, y0: usize, k: usize| {
                let w = c.w as usize;
                let px = c.pixels();
                for y in 0..16 * k {
                    for x in 0..16 * k {
                        let v = icon[y / k * 16 + x / k];
                        let p = &mut px[(y0 + y) * w + x0 + x];
                        *p = mix(*p, v & 0xFFFFFF, (v >> 24) as f32 / 255.);
                    }
                }
            };
            put(i * 150 + 4, row * 150 + 8, 1);
            put(i * 150 + 22, row * 150 + 11, 8);
        }
    }
    save(&mut c, &folder.join("icons.bmp"));
}

fn percent(percent: u8) -> Reading {
    Reading::Percent(Level { percent, charging: false })
}
