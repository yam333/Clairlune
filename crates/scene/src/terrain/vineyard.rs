//! Vineyard: rows of vines running off to a point on a rise, posts along
//! them, a villa among cypresses on the hill and more hills behind. The
//! focal group stands on a grassy bank between the rows.

use super::layers::{self, Layer, put};
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::clamp01;
use crate::noise::fbm2;

const EARTH: [u8; 4] = [id('.'), id(','), id(':'), id('\'')];
/// Leaves, light to heavy.
const LEAVES: [u8; 5] = [id('\''), id('o'), id('&'), id('%'), id('@')];

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.17,
    amp: 0.06,
    freq: 1.4,
    ridged: false,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.52,
    shade: 0.22,
    outline: Some(0.34),
    snow: None,
    label: "vineyard_hills",
};
const RISE: Layer = Layer {
    family: &EARTH,
    hatch: None,
    base: -0.075,
    amp: 0.04,
    freq: 0.9,
    ridged: false,
    plateau: None,
    fill: (22.0, 24.0),
    threshold: 0.6,
    shade: 0.32,
    outline: Some(0.46),
    snow: None,
    label: "vineyard_rise",
};

const VILLA: &[&str] = &[
    "                 ___      ",
    "                /===\\     ",
    "                |# #|     ",
    "     ___________|   |     ",
    "    /===========\\# #|___  ",
    "   /=============\\  |===\\ ",
    "   | #  #  #  #  |# |# # |",
    "   |   .-.  .-.  |  |    |",
    "   | # | |  | | #|# |# # |",
    "   |___|_|__|_|__|__|____|",
];
const HUT: &[&str] = &["   ____  ", "  /===\\_ ", "  |# #|=\\", "  |__^|_|"];
const CYPRESS: [&[&str]; 2] = [
    &[
        "  .  ", " /|\\ ", " |%| ", " |%| ", "/|%|\\", "|%%%|", "\\%%%/", "  |  ",
    ],
    &[" . ", "/|\\", "|%|", "|%|", "\\%/", " | "],
];

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "vineyard");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x1EE));
    let mut sky = layers::paint(ctx, cells, &[HILLS, RISE]);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let (cols, rows) = (i64::from(ctx.cols), i64::from(ctx.rows));
    let top = |c: i64| layers::row_at(ctx, RISE.top(ctx, co.nx(c.clamp(0, cols - 1) as u32)));

    // The villa on the rise, cypresses about it and along the crest.
    let big = ctx.row_scale() > 0.6 && ctx.aspect >= 1.0;
    let villa = if big { VILLA } else { HUT };
    let home = at(0.26 + 0.08 * pick(1));
    let half = details::width(villa) / 2;
    let foot = (home - half..=home + half).map(top).max().unwrap_or(0);
    let mut tree = |cells: &mut [Cell], c: i64, large: bool, shade: f64| {
        let shape = CYPRESS[usize::from(!large)];
        if details::clear_of_group(ctx, c, 3) {
            details::stamp_solid(ctx, cells, shape, c, top(c), shade);
            details::shelter(ctx, &mut sky, c - 2, c + 2, top(c) - shape.len() as i64 + 1);
        }
    };
    for i in 0..7 {
        tree(
            cells,
            at(-0.48 + 0.13 * i as f64 + 0.06 * pick(10 + i)),
            false,
            0.42,
        );
    }
    for (i, d) in [-half - 4, -half - 9, half + 4, half + 8]
        .into_iter()
        .enumerate()
    {
        tree(cells, home + d, big && i % 2 == 0, 0.56);
    }
    details::stamp_solid(ctx, cells, villa, home, foot, 0.58);
    if lamps_lit(ctx.tod) {
        details::light_up(ctx, cells, villa, (home, foot), "#", 0.98);
    }
    details::shelter(
        ctx,
        &mut sky,
        home - half,
        home + half,
        foot - villa.len() as i64 + 1,
    );

    // The vines: hedges running to a point just over the rise, each a band
    // across the columns it is seen in. Farther ones first.
    let point = at(0.06 + 0.1 * pick(2)) as f64;
    let from = layers::row_at(ctx, ctx.horizon - 0.1);
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let (apart, high) = (1.05 * wide, 0.34);
    let leaf = hash_label(seed, "leaf");
    for c in 0..cols {
        let x = c as f64 - point;
        let crest = top(c) + 1;
        for i in (0..60i64).rev() {
            // Half a row off, so there's a way between them under the point.
            let line = (i as f64 + 0.5) * apart * if x < 0.0 { -1.0 } else { 1.0 };
            // How far down the screen its foot is, in rows from the point.
            let d = x / line;
            if d < 1.5 || from as f64 + d * (1.0 - high) > rows as f64 {
                continue;
            }
            let (head, foot) = (from as f64 + d * (1.0 - high), from as f64 + d);
            let (head, foot) = (head.round() as i64, foot.round() as i64);
            let near = clamp01(d / (rows - from) as f64);
            // Along the hedge, evenly in the distance.
            let along = 60.0 / d;
            for r in head.max(crest)..=foot {
                let up = (foot - r) as f64 / (foot - head).max(1) as f64;
                let n = fbm2(
                    leaf ^ i as u64,
                    along * 2.2 * (1.0 + 3.0 * near),
                    up * 2.4,
                    3,
                );
                let post = (along * 1.3).fract() < 0.05 * (1.0 + near) && near > 0.12;
                let (g, s) = if r == foot {
                    (id('_'), 0.3 + 0.2 * near)
                } else if up < 0.34 {
                    // Stems and posts under the leaves.
                    if post { (id('|'), 0.5) } else { (EMPTY, 0.0) }
                } else if n + 0.24 * up < 0.5 {
                    (EMPTY, 0.0)
                } else {
                    let k = ((n + 0.25 * up - 0.5) * 9.0) as usize;
                    (LEAVES[k.min(4)], 0.36 + 0.28 * near + 0.1 * up)
                };
                put(ctx, cells, c, r, g, s);
            }
        }
    }
    sky
}
