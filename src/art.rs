// SPDX-License-Identifier: AGPL-3.0-only
//! Line drawings of the devices on a 16 x 16 grid, filled from below as the battery is.
use crate::{
    battery::Kind,
    canvas::{coverage, inside, segment, Canvas, Rect},
};

/// Distances from a point to the parts of a drawing. Negative inside.
struct Parts {
    /// The part that fills.
    body: f32,
    /// A line that never fills.
    line: f32,
    /// A detail: drawn as a line over the empty part and as a gap in the full one.
    detail: f32,
    /// Top and bottom of the part that fills: 100% and 0%.
    span: (f32, f32),
}

const FAR: f32 = 99.;

/// `w` is the width of the lines.
fn parts(kind: Kind, w: f32, x: f32, y: f32) -> Parts {
    let rect = |x0: f32, y0: f32, w: f32, h: f32, r: f32| Rect::new(x0, y0, w, h).distance(r, x, y);
    let stroke = |a: (f32, f32), b: (f32, f32)| segment(a, b, x, y) - w / 2.;
    let dot = |cx: f32, cy: f32| (x - cx).hypot(y - cy) - w / 2. - 0.05;
    let ring = |cx: f32, cy: f32, r: f32| ((x - cx).hypot(y - cy) - r).abs() - w / 2.;
    // The left half of a drawing with two equal halves.
    let half = if x > 8. { 16. - x } else { x };
    match kind {
        Kind::Mouse => Parts {
            body: rect(3., 1., 10., 14., 5.),
            line: FAR,
            detail: stroke((8., 4.2), (8., 6.2)),
            span: (1., 15.),
        },
        Kind::Headset => {
            let cup = Rect::new(1., 8., 5., 7.).distance(1.8, half, y);
            let r = 7. - w / 2.;
            let band = if y <= 8. {
                ((x - 8.).hypot(y - 8.) - r).abs()
            } else {
                segment((8. - r, 8.), (8. - r, 10.), half, y)
            };
            Parts { body: cup, line: band - w / 2., detail: FAR, span: (8., 15.) }
        }
        Kind::Keyboard => {
            let keys = [3.5, 6.5, 9.5, 12.5].map(|k| dot(k, 6.5));
            let space = stroke((5.1, 9.5), (10.9, 9.5));
            Parts {
                body: rect(0., 3., 16., 10., 2.2),
                line: FAR,
                detail: keys.into_iter().fold(space, f32::min),
                span: (3., 13.),
            }
        }
        Kind::Controller => {
            let shell = rect(1., 3., 14., 8., 3.9);
            let grip = segment((3.5, 7.4), (2.5, 11.), half, y) - 2.2;
            let cross = stroke((3.9, 7.), (6.5, 7.)).min(stroke((5.2, 5.7), (5.2, 8.3)));
            Parts {
                body: shell.min(grip),
                line: FAR,
                detail: cross.min(dot(10.2, 7.9)).min(dot(12., 6.1)),
                span: (3., 13.2),
            }
        }
        Kind::Speaker => Parts {
            body: rect(3., 1., 10., 14., 2.6),
            line: FAR,
            detail: ring(8., 10., 2.3).min(dot(8., 4.5)),
            span: (1., 15.),
        },
        Kind::Earbuds => {
            let head = Rect::new(1., 1., 6., 6.4).distance(2.9, half, y);
            let stem = Rect::new(4., 3., 3., 12.).distance(1.5, half, y);
            Parts { body: head.min(stem), line: FAR, detail: FAR, span: (1., 15.) }
        }
        Kind::Watch => {
            let strap = rect(5., 1., 6., 14., 1.2);
            let hands = stroke((8., 5.7), (8., 8.)).min(stroke((8., 8.), (9.8, 8.)));
            Parts {
                body: rect(3., 3.5, 10., 9., 2.8).min(strap),
                line: FAR,
                detail: hands,
                span: (1., 15.),
            }
        }
        // A plain battery.
        Kind::Other => {
            let tip = rect(6., 1., 4., 3., 0.8);
            Parts {
                body: rect(4., 2.4, 8., 12.6, 2.).min(tip),
                line: FAR,
                detail: FAR,
                span: (2.4, 15.),
            }
        }
    }
}

/// How strongly the point (x, y) of the grid is painted. `line` is the width of the lines and `s`
/// the pixels per unit. Without a level only the lines show.
pub fn alpha(kind: Kind, percent: Option<u8>, line: f32, s: f32, x: f32, y: f32) -> f32 {
    let p = parts(kind, line, x, y);
    let (top, bottom) = p.span;
    let level = bottom - (bottom - top) * percent.unwrap_or(0) as f32 / 100.;
    let full = coverage(level - y, s);
    let detail = coverage(p.detail, s);
    let filled = coverage(p.body, s) * full * (1. - detail);
    let lines = coverage(inside(p.body, line).min(p.line), s);
    lines.max(filled).max(detail * (1. - full))
}

/// Paints the device inside the square `area`, with lines of `line`.
pub fn draw(c: &mut Canvas, kind: Kind, area: Rect, percent: Option<u8>, line: f32, color: u32) {
    let k = area.w / 16.;
    let s = c.s * k;
    c.paint(area, color, |x, y| {
        alpha(kind, percent, line / k, s, (x - area.x) / k, (y - area.y) / k)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battery::KINDS;

    fn painted(kind: Kind, percent: Option<u8>) -> usize {
        let mut c = Canvas::new(64, 64, 1.).unwrap();
        c.clear(0);
        draw(&mut c, kind, Rect::new(0., 0., 64., 64.), percent, 4., 0xFFFFFF);
        c.pixels().iter().filter(|p| **p == 0xFFFFFF).count()
    }

    #[test]
    fn drawing_fills_with_the_level() {
        for (kind, _) in KINDS {
            let lines = painted(kind, None);
            assert!(lines > 400, "{kind:?}: the outline shows without a level ({lines})");
            assert_eq!(painted(kind, Some(0)), lines);
            let levels = [20, 50, 80, 100].map(|p| painted(kind, Some(p)));
            assert!(lines < levels[0] && levels.is_sorted_by(|a, b| a < b), "{kind:?} {levels:?}");
        }
    }

    #[test]
    fn nothing_is_cut_at_the_edges() {
        for (kind, _) in KINDS {
            for i in 0..160 {
                let at = i as f32 / 10.;
                for (x, y) in [(-0.1, at), (16.1, at), (at, -0.1), (at, 16.1)] {
                    let p = parts(kind, 1.3, x, y);
                    assert!(p.body > 0. && p.line > 0. && p.detail > 0., "{kind:?} at {x},{y}");
                }
            }
        }
    }
}
