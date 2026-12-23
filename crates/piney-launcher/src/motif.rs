//! Each volume's mark, flat line work in its own colour at the head of its
//! row: rings round a point for Infection, parallel slants for Mutation, a
//! burst for Outbreak, nested squares sealed by a bar for Quarantine. Plain
//! geometry made here; nothing is taken from the discs or their covers.

use gpui::{Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, Rgba, Styled, Window, canvas, point, px};
use piney_data::volume::{Game, Volume};

use crate::theme;

/// A line of `points` in `color`, `width` wide.
fn stroke(window: &mut Window, points: &[Point<Pixels>], closed: bool, width: f32, color: Rgba) {
    let mut b = PathBuilder::stroke(px(width));
    b.add_polygon(points, closed);
    if let Ok(path) = b.build() {
        window.paint_path(path, Hsla::from(color));
    }
}

/// A filled shape.
fn fill(window: &mut Window, points: &[Point<Pixels>], color: Rgba) {
    let mut b = PathBuilder::fill();
    b.add_polygon(points, true);
    if let Ok(path) = b.build() {
        window.paint_path(path, Hsla::from(color));
    }
}

fn circle(c: Point<Pixels>, r: f32) -> Vec<Point<Pixels>> {
    (0..72)
        .map(|i| {
            let a = i as f32 / 72.0 * std::f32::consts::TAU;
            point(c.x + px(r * a.cos()), c.y + px(r * a.sin()))
        })
        .collect()
}

fn paint(v: Volume, b: Bounds<Pixels>, window: &mut Window) {
    let color = theme::volume(v);
    let (o, w, h) = (b.origin, f32::from(b.size.width), f32::from(b.size.height));
    let at = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
    let (cx, cy) = (w * 0.5, h * 0.5);
    match v.game() {
        // Three rings round a point.
        Game::Infection => {
            let c = at(cx, cy);
            for r in [12.0, 24.0, 36.0] {
                stroke(window, &circle(c, r), true, 1.5, color);
            }
            fill(window, &circle(c, 4.0), color);
        }
        // Parallel slants, every third heavier.
        Game::Mutation => {
            for i in -4i32..12 {
                let x = i as f32 * 14.0;
                let width = if i.rem_euclid(3) == 0 { 3.0 } else { 1.2 };
                stroke(window, &[at(x, h), at(x + h * 0.55, 0.0)], false, width, color);
            }
        }
        // Lines bursting from one point, long and short in turn.
        Game::Outbreak => {
            let c = (cx, cy);
            for i in 0..16 {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                let (r0, r1) = if i % 2 == 0 { (10.0, 40.0) } else { (10.0, 26.0) };
                let p = |r: f32| at(c.0 + r * a.cos(), c.1 + r * a.sin());
                stroke(window, &[p(r0), p(r1)], false, 1.5, color);
            }
            fill(window, &circle(at(c.0, c.1), 4.0), color);
        }
        // Nested squares, sealed by a bar across.
        Game::Quarantine => {
            for r in [8.0, 20.0, 32.0] {
                let sq = [at(cx - r, cy - r), at(cx + r, cy - r), at(cx + r, cy + r), at(cx - r, cy + r)];
                stroke(window, &sq, true, 1.5, color);
            }
            stroke(window, &[at(cx - 44.0, cy), at(cx + 44.0, cy)], false, 3.0, color);
        }
    }
}

/// Volume `v`'s motif, filling its parent.
pub fn motif(v: Volume) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, (), window, _| paint(v, bounds, window)).size_full()
}
