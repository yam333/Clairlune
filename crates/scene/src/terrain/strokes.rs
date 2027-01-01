//! Strokes the busier landscapes share: straight lines, hanging ropes and
//! rings drawn in cells, with a glyph that follows their direction.

use super::Ctx;
use super::layers::put;
use crate::glyphs::id;
use crate::graph::Cell;
use crate::math::{TAU, sin};

/// The glyph for a stroke going `dx` columns and `dy` rows (a cell is about
/// twice as tall as wide).
pub(crate) fn slope_glyph(dx: f64, dy: f64) -> u8 {
    let (ax, ay) = (dx.abs(), dy.abs() * 1.8);
    if ay < ax * 0.4 {
        id('-')
    } else if ay > ax * 2.6 {
        id('|')
    } else if dx * dy < 0.0 {
        id('/')
    } else {
        id('\\')
    }
}

/// A straight line from `a` to `b` (column, row), both ends drawn.
pub(crate) fn line(ctx: &Ctx, cells: &mut [Cell], a: (i64, i64), b: (i64, i64), shade: f64) {
    let (dx, dy) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
    let glyph = slope_glyph(dx, dy);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let c = (a.0 as f64 + dx * t).round() as i64;
        let r = (a.1 as f64 + dy * t).round() as i64;
        put(ctx, cells, c, r, glyph, shade);
    }
}

/// A rope hanging from `a` to `b`, `sag` rows below the straight line in the
/// middle: calls `f(column, row, steps from a)` for each column between.
pub(crate) fn rope(a: (i64, i64), b: (i64, i64), sag: f64, mut f: impl FnMut(i64, i64, i64)) {
    let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
    let n = (b.0 - a.0).max(1);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let y = a.1 as f64 + (b.1 - a.1) as f64 * t + sag * 4.0 * t * (1.0 - t);
        f(a.0 + i, y.round() as i64, i);
    }
}

/// A point on a ring `r` rows in radius (round on screen) round `(col, row)`,
/// `turn` of the way round from the right, going down first.
pub(crate) fn on_ring(ctx: &Ctx, centre: (i64, i64), r: f64, turn: f64) -> (i64, i64) {
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    (
        centre.0 + (r * wide * sin(TAU * (turn + 0.25))).round() as i64,
        centre.1 + (r * sin(TAU * turn)).round() as i64,
    )
}

/// A ring `r` rows in radius round `(col, row)`.
pub(crate) fn ring(ctx: &Ctx, cells: &mut [Cell], centre: (i64, i64), r: f64, shade: f64) {
    let n = ((r * 14.0).round() as i64).max(8);
    for i in 0..n {
        let turn = i as f64 / n as f64;
        let (c, row) = on_ring(ctx, centre, r, turn);
        // The ring's direction here, a quarter turn on from the way out.
        let glyph = slope_glyph(sin(TAU * (turn + 0.5)) * 1.8, sin(TAU * (turn + 0.25)));
        put(ctx, cells, c, row, glyph, shade);
    }
}
