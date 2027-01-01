//! Hot springs: pools ringed with stones steaming in the cold, a wooden
//! bathhouse with its lantern out, snowy hills and pines behind. The focal
//! group stands on a rock ledge by the water.

use super::layers::{self, Layer, Snow, put};
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{TAU, sin};
use crate::noise::fbm1;

const SNOWCAP: [u8; 3] = [id('.'), id('\''), id(':')];

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.19,
    amp: 0.08,
    freq: 1.3,
    ridged: true,
    plateau: None,
    fill: (24.0, 16.0),
    threshold: 0.5,
    shade: 0.26,
    outline: Some(0.42),
    snow: Some(Snow {
        line: 0.1,
        rows: 3.0,
        glyphs: &SNOWCAP,
        shade: 0.5,
    }),
    label: "springs_hills",
};
const GROUND: Layer = Layer {
    family: &glyphs::SNOW,
    hatch: None,
    base: -0.05,
    amp: 0.015,
    freq: 1.6,
    ridged: false,
    plateau: None,
    fill: (18.0, 24.0),
    threshold: 0.62,
    shade: 0.4,
    outline: Some(0.5),
    snow: None,
    label: "springs_ground",
};

const PINE: &[&str] = &["  ^  ", " /|\\ ", " /|\\ ", "//|\\\\", "  |  "];
const PINE_SMALL: &[&str] = &[" ^ ", "/|\\", "/|\\", " | "];
const BATHHOUSE: &[&str] = &[
    "      ________________      ",
    "   _-'=-=-=-=-=-=-=-='-_    ",
    "_-'======================'-_",
    "   |  |#|#|  ____  |#|#| |  ",
    "   |  |#|#| |~~~~| |#|#| |  ",
    "   |________|    |_______|  ",
];

/// A pool: an ellipse of water ringed with stones, steam curling off it.
fn pool(ctx: &Ctx, cells: &mut [Cell], seed: u64, (cx, cy): (i64, i64), rx: i64, ry: i64) {
    let g0 = ctx.co.col_of(f64::from(ctx.gx0)) - 2;
    let g1 = ctx.co.col_of(f64::from(ctx.gx1)) + 2;
    for r in cy - ry - 1..=cy + ry + 1 {
        for c in cx - rx - 2..=cx + rx + 2 {
            let (u, v) = ((c - cx) as f64 / rx as f64, (r - cy) as f64 / ry as f64);
            let d = u * u + v * v;
            let k = hash3(seed, c, r);
            let x = unit_from_hash(k);
            if d <= 0.8 {
                let glyph = match x {
                    x if x < 0.22 => id('~'),
                    x if x < 0.4 => id('-'),
                    _ => EMPTY,
                };
                details::put_bright(ctx, cells, c, r, glyph, 0.5);
            } else if d <= 1.25 {
                let glyph = match x {
                    x if x < 0.35 => id('o'),
                    x if x < 0.7 => id('O'),
                    _ => id('@'),
                };
                details::put_bright(ctx, cells, c, r, glyph, 0.42 + 0.2 * x);
            }
        }
    }
    // Steam: a few strands, swaying more the higher they get.
    for s in 0..(rx * 2 / 3).max(4) {
        let k = hash3(seed, s, 0x57EA);
        let roll = |salt: i64| unit_from_hash(hash3(k, salt, 0x5));
        let x0 = cx as f64 + (roll(1) - 0.5) * 1.5 * rx as f64;
        let tall = ctx.scaled(10.0 + 16.0 * roll(2)).max(5);
        let turn = roll(3);
        for i in 0..tall {
            let up = i as f64 / tall as f64;
            let sway = sin(TAU * (up * 1.3 + turn)) * (1.0 + 4.0 * up)
                + (fbm1(k, up * 4.0, 2) - 0.5) * 3.0
                + 5.0 * up;
            let c = (x0 + sway).round() as i64;
            let r = cy - i + ((roll(4) - 0.5) * ry as f64) as i64;
            // Not across the group, which has its own room to breathe.
            if (g0..=g1).contains(&c) || unit_from_hash(hash3(k, i, 3)) < 0.25 * up {
                continue;
            }
            let glyph = match up {
                u if u < 0.35 => id('~'),
                u if u < 0.7 => id('\''),
                _ => id('.'),
            };
            details::put_bright(ctx, cells, c, r, glyph, 0.66 * (1.0 - up) + 0.26);
        }
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "hot_springs");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x407));
    let evening = lamps_lit(ctx.tod);
    let mut sky = layers::paint(ctx, cells, &[HILLS, GROUND]);
    layers::stamp_along(
        ctx,
        cells,
        &GROUND,
        &[PINE, PINE_SMALL],
        9,
        0.42,
        "springs_pines",
    );

    // The bathhouse on the far side from the group.
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let off = if ctx.aspect < 1.0 { 0.2 } else { 0.24 };
    let hx = 0.5 + side * (off + 0.06 * pick(1));
    let hcol = co.col_of(hx * co.w);
    let hrow = layers::row_at(ctx, ctx.horizon - 0.045);
    details::stamp_solid(ctx, cells, BATHHOUSE, hcol, hrow, 0.58);
    let half = details::width(BATHHOUSE) / 2;
    let top = hrow - BATHHOUSE.len() as i64 + 1;
    details::shelter(ctx, &mut sky, hcol - half, hcol + half, top);
    // Its lantern on a post by the door, and lit windows.
    let post = hcol - side as i64 * (half + 2);
    for r in hrow - 3..=hrow {
        put(ctx, cells, post, r, id('|'), 0.5);
    }
    let lamp = if evening { 1.0 } else { 0.6 };
    put(ctx, cells, post, hrow - 4, id('O'), lamp);
    put(ctx, cells, post, hrow - 5, id('^'), 0.55);
    if evening {
        details::light_up(ctx, cells, BATHHOUSE, (hcol, hrow), "#", 0.95);
    }

    // The pools: one before the bathhouse, a big one nearer, a small one on
    // the group's side.
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let spots = [
        (0.5 - side * (0.36 + 0.05 * pick(2)), 0.06, 8.0),
        (0.5 + side * (0.08 + 0.04 * pick(3)), 0.045, 10.0),
        (0.5 + side * (0.3 + 0.05 * pick(4)), 0.17, 19.0),
    ];
    for (i, (nx, down, r)) in spots.into_iter().enumerate() {
        let c = co.col_of(nx * co.w);
        let row = layers::row_at(ctx, ctx.horizon + down);
        let rx = ((ctx.sized(r) as f64) * wide).round().max(4.0) as i64;
        let ry = ctx.sized(r * 0.38).max(1);
        pool(ctx, cells, hash3(seed, i as i64, 9), (c, row), rx, ry);
    }
    sky
}
