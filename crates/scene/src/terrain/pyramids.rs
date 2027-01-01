//! Pyramids: three of them over the dunes, one face in the light and one in
//! shadow, courses of stone across both, a big sun or moon behind and a
//! camel caravan on the crest. The focal group stands on a dune.

use super::layers::{self, Layer, put};
use super::{Ctx, details, family_glyph};
use crate::glyphs::{self, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::clamp01;
use crate::noise::fbm2;

const LIT: [u8; 3] = [id('`'), id('.'), id(',')];
const SHADED: [u8; 4] = [id('.'), id(':'), id(';'), id('~')];
/// The face in shadow, light to heavy.
const SHADOW: [u8; 5] = [id(':'), id(';'), id('x'), id('%'), id('#')];

const DUNES: Layer = Layer {
    family: &glyphs::SAND,
    hatch: Some((&LIT, &SHADED)),
    base: -0.01,
    amp: 0.03,
    freq: 1.5,
    ridged: false,
    plateau: None,
    fill: (5.0, 48.0),
    threshold: 0.46,
    shade: 0.45,
    outline: Some(0.55),
    snow: None,
    label: "pyramid_dunes",
};
const NEAR: Layer = Layer {
    family: &glyphs::SAND,
    hatch: Some((&LIT, &SHADED)),
    base: 0.1,
    amp: 0.05,
    freq: 2.1,
    ridged: false,
    plateau: None,
    fill: (4.0, 44.0),
    threshold: 0.44,
    shade: 0.65,
    outline: Some(0.72),
    snow: None,
    label: "pyramid_near",
};

const CAMEL: &[&str] = &["    _,", " _^/ '", "/|_|  ", " | |  "];
const CAMEL_LEFT: &[&str] = &[",_    ", "' \\^_ ", "  |_|\\", "  | | "];
const PALM: &[&str] = &["\\\\|//", " '|' ", "  |  ", "  |  "];

/// One pyramid, `tall` rows high with its base centred on `(col, base)`; the
/// edge between its two faces comes down toward the light.
fn pyramid(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    (col, base): (i64, i64),
    tall: i64,
    lit_left: bool,
    shade: f64,
) {
    // As steep as the real ones, whatever the cell's shape.
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w) / 1.15;
    let seed = hash_label(ctx.terrain, "pyramid_stone");
    for i in 0..=tall {
        let row = base - i;
        let up = i as f64 / tall as f64;
        let half = ((tall - i) as f64 * wide).round() as i64;
        let ridge =
            col + ((1.0 - up) * half as f64 * if lit_left { 0.28 } else { -0.28 }).round() as i64;
        for c in col - half..=col + half {
            let lit = (c < ridge) == lit_left;
            let (glyph, s) = if half == 0 {
                (id('^'), shade + 0.2)
            } else if c == col - half {
                (id('/'), shade + 0.18)
            } else if c == col + half {
                (id('\\'), shade + 0.18)
            } else if lit {
                // Courses of stone: a joint here and there.
                if (c + (row & 1) * 3).rem_euclid(7) == 0 {
                    (id('|'), shade - 0.1)
                } else if row.rem_euclid(2) == 0 {
                    (id('_'), shade - 0.14)
                } else {
                    (glyphs::EMPTY, 0.0)
                }
            } else {
                let n = fbm2(seed, c as f64 * 0.16, row as f64 * 0.5, 3);
                let d = clamp01((n - 0.5) * 1.6 + 0.5);
                (
                    family_glyph(&SHADOW, d, 0.0, seed, c.max(0) as u32, row.max(0) as u32),
                    shade,
                )
            };
            put(ctx, cells, c, row, glyph, s);
        }
        details::shelter(ctx, sky, col - half, col + half, row);
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "pyramids");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x9124));
    let disc = details::desert_sky(ctx, cells);
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    if let Some(d) = disc {
        d.shelter(ctx, &mut sky);
    }
    // The biggest on the far side from the group, the others stepping down
    // toward it and behind.
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let base = layers::row_at(ctx, ctx.horizon) + ctx.sized(2.0);
    let lit_left = pick(1) < 0.5;
    let mut row_of_them = [
        (0.03 - 0.03 * pick(2), 15.0 + 3.0 * pick(3), 0.36),
        (0.38 + 0.03 * pick(4), 20.0 + 3.0 * pick(5), 0.4),
        (0.2 + 0.03 * pick(6), 30.0 + 5.0 * pick(7), 0.5),
    ];
    if ctx.aspect < 1.0 {
        // No room for three side by side on a tall screen.
        row_of_them[1].0 = 0.44;
    }
    for (off, tall, shade) in row_of_them {
        let tall = ctx.sized(tall).max(4);
        pyramid(ctx, cells, &mut sky, (at(off), base), tall, lit_left, shade);
    }
    // (The pyramids stand in the sky: the land starts at the dunes.)
    let land = layers::paint(ctx, cells, &[DUNES, NEAR]);
    {
        let mut u = ctx.unsheltered.borrow_mut();
        for ((s, l), u) in sky.iter_mut().zip(land).zip(u.iter_mut()) {
            if u.is_some() {
                *u = Some(l);
            }
            *s = s.min(l);
        }
    }

    // The caravan along the far crest, heading for the pyramids.
    let camel = if side > 0.0 { CAMEL } else { CAMEL_LEFT };
    let lead = at(-0.06 - 0.06 * pick(8));
    for i in 0..3 {
        let c = lead - side as i64 * i * 9;
        if !details::clear_of_group(ctx, c, 5) || c < 4 || c > i64::from(ctx.cols) - 5 {
            continue;
        }
        let top = DUNES.top(ctx, co.nx(c as u32));
        if NEAR.top(ctx, co.nx(c as u32)) < top + 0.02 {
            continue;
        }
        layers::stamp(ctx, cells, camel, c, layers::row_at(ctx, top), 0.68);
    }
    // A couple of palms where the near dunes dip.
    for i in 0..2 {
        let c = at(0.3 + 0.1 * i as f64 + 0.05 * pick(10 + i));
        if c > 3 && c < i64::from(ctx.cols) - 4 && details::clear_of_group(ctx, c, 3) {
            let row = layers::row_at(ctx, NEAR.top(ctx, co.nx(c as u32)));
            layers::stamp(ctx, cells, PALM, c, row, 0.66);
        }
    }
    sky
}
