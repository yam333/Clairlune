//! Icebergs: blocks of ice adrift on a still, cold sea, faceted above the
//! water and pale below it, loose floes between them with a few penguins
//! aboard. The focal group stands on an ice shelf.

use super::layers::{self, Layer, put};
use super::{Ctx, details, family_glyph, shade_u8};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::clamp01;
use crate::noise::fbm2;

const COAST: Layer = Layer {
    family: &glyphs::SNOW,
    hatch: None,
    base: -0.08,
    amp: 0.02,
    freq: 1.4,
    ridged: true,
    plateau: None,
    fill: (26.0, 18.0),
    threshold: 0.55,
    shade: 0.26,
    outline: Some(0.4),
    snow: None,
    label: "iceberg_coast",
};

/// Where the sea starts, above the horizon (the platform line).
const SEA: f64 = 0.06;
/// The side of a berg away from the light.
const SHADE: [u8; 4] = [id('.'), id(':'), id('='), id('x')];

const PENGUIN: &[&str] = &[" o ", "/#\\", " \" "];

/// Where the sea starts (normalised y).
pub(crate) fn sea_top(ctx: &Ctx) -> f64 {
    ctx.horizon - SEA
}

/// One berg: how wide and tall, in rows, standing in the water at `row`.
struct Berg {
    col: i64,
    row: i64,
    half: i64,
    tall: f64,
    shade: f64,
    seed: u64,
}

impl Berg {
    /// The height of corner `i` of its outline, 0..1.
    fn corner(&self, i: i64) -> f64 {
        0.35 + 0.65 * unit_from_hash(hash3(self.seed, i, 0xBE6))
    }

    /// Its outline at `u` across it (-1..1): straight facets between
    /// corners, falling to the water at the ends. Also whether the facet
    /// there goes up (toward +u).
    fn top(&self, u: f64) -> (f64, bool) {
        const FACETS: f64 = 7.0;
        let x = (u + 1.0) * 0.5 * FACETS;
        let i = x.floor();
        let (a, b) = (self.corner(i as i64), self.corner(i as i64 + 1));
        let ends = clamp01((1.0 - u.abs()) * 3.2);
        ((a + (b - a) * (x - i)) * ends, b * ends > a * ends)
    }
}

fn berg(ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], b: &Berg) {
    let stone = hash_label(b.seed, "ice");
    for c in b.col - b.half..=b.col + b.half {
        let u = (c - b.col) as f64 / b.half as f64;
        let (t, rising) = b.top(u);
        let (next, _) = b.top(u + 1.0 / b.half as f64);
        let high = (t * b.tall).round() as i64;
        if high <= 0 {
            continue;
        }
        let top = b.row - high;
        for r in top..=b.row {
            let n = fbm2(stone, c as f64 * 0.12 + r as f64 * 0.1, r as f64 * 0.3, 3);
            let (glyph, s) = if r == top {
                let g = match (next - t) * b.tall {
                    d if d > 0.45 => id('/'),
                    d if d < -0.45 => id('\\'),
                    _ => id('_'),
                };
                (g, b.shade + 0.25)
            } else if rising {
                // The facets in the light: bare ice, a crack now and then.
                if n > 0.62 {
                    (id('/'), b.shade)
                } else {
                    (EMPTY, 0.0)
                }
            } else {
                let d = clamp01((n - 0.5) * 1.8 + 0.5);
                (
                    family_glyph(&SHADE, d, 0.0, stone, c.max(0) as u32, r.max(0) as u32),
                    b.shade,
                )
            };
            put(ctx, cells, c, r, glyph, s);
        }
        details::shelter(ctx, sky, c, c, top);
        // Below the water: deeper than it is tall, pale, lost in the dark.
        let deep = (high as f64 * 1.1) as i64;
        for d in 1..=deep {
            let fade = 1.0 - d as f64 / (deep + 1) as f64;
            let k = hash3(stone, c, d);
            if unit_from_hash(k) < 0.25 + 0.5 * fade {
                let r = b.row + d;
                if r >= 0 && r < i64::from(ctx.rows) && (0..i64::from(ctx.cols)).contains(&c) {
                    cells[ctx.idx(c as u32, r as u32)] = Cell {
                        glyph: if k & 1 == 0 { id(':') } else { id('-') },
                        shade: shade_u8(b.shade * 0.6 * fade + 0.08),
                    };
                }
            }
        }
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "icebergs");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x1CE));
    let mut sky = layers::paint(ctx, cells, &[COAST]);
    let sea = sea_top(ctx);
    let first = layers::row_at(ctx, sea).max(0);
    let rows = i64::from(ctx.rows);

    // The sea: nearly still.
    let waves = hash_label(seed, "waves");
    for row in first..rows {
        let near = (row - first) as f64 / (rows - first).max(1) as f64;
        for col in 0..i64::from(ctx.cols) {
            let n = fbm2(
                waves,
                co.nx(col as u32) * ctx.aspect * 7.0,
                co.ny(row as u32) * 80.0,
                3,
            );
            let glyph = match n {
                _ if row == first => id('-'),
                n if n > 0.72 => id('~'),
                n if n > 0.65 => id('-'),
                _ => EMPTY,
            };
            put(ctx, cells, col, row, glyph, 0.26 + 0.2 * near);
        }
    }

    // The bergs, far ones first; the great one on the far side from the group.
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let spots = [
        (-0.1 + 0.05 * pick(1), 0.0, 7.0, 7.0, 0.3),
        (0.42 + 0.04 * pick(2), 0.01, 10.0, 11.0, 0.36),
        (-0.4 - 0.05 * pick(3), 0.02, 9.0, 9.0, 0.36),
        (0.2 + 0.06 * pick(4), 0.06, 19.0, 26.0 + 5.0 * pick(5), 0.48),
    ];
    for (i, (off, down, half, tall, shade)) in spots.into_iter().enumerate() {
        let b = Berg {
            col: co.col_of(co.w * (0.5 + side * off)),
            row: layers::row_at(ctx, sea + down),
            half: ((ctx.sized(half) as f64) * wide).round().max(4.0) as i64,
            tall: ctx.sized(tall).max(3) as f64,
            shade,
            seed: hash3(seed, i as i64, 0xF10E),
        };
        berg(ctx, cells, &mut sky, &b);
    }

    // Floes, flat and loose, with penguins on some.
    for i in 0..6 {
        let c = co.col_of(co.w * (0.04 + 0.92 * pick(20 + i)));
        let r = first + 3 + ((rows - first - 6).max(1) as f64 * pick(30 + i) * 0.8) as i64;
        let half = 4 + (5.0 * pick(40 + i)) as i64;
        if !details::clear_of_group(ctx, c, half + 6) {
            continue;
        }
        let near = (r - first) as f64 / (rows - first) as f64;
        for x in c - half..=c + half {
            let edge = x == c - half || x == c + half;
            put(ctx, cells, x, r, id('_'), 0.55 + 0.3 * near);
            put(
                ctx,
                cells,
                x,
                r + 1,
                if edge { id('\'') } else { id('=') },
                0.4 + 0.3 * near,
            );
        }
        if i % 2 == 0 {
            for p in 0..1 + (pick(50 + i) * 2.5) as i64 {
                layers::stamp(ctx, cells, PENGUIN, c - 3 + 4 * p, r, 0.7 + 0.2 * near);
            }
        }
    }
    sky
}
