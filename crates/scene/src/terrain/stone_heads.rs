//! Stone heads: a row of them on a grassy slope above the sea, long noses
//! and heavy brows, some sunk to the chin, one fallen over. The focal group
//! stands on a grassy bank in front.

use super::layers::{self, Layer, put};
use super::{Ctx, details};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::noise::fbm2;

const TURF: [u8; 5] = [id('.'), id(','), id('\''), id('"'), id(';')];

const HEADLAND: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.09,
    amp: 0.04,
    freq: 1.1,
    ridged: false,
    plateau: None,
    fill: (22.0, 18.0),
    threshold: 0.52,
    shade: 0.24,
    outline: Some(0.38),
    snow: None,
    label: "heads_headland",
};
const SLOPE: Layer = Layer {
    family: &TURF,
    hatch: None,
    base: 0.0,
    amp: 0.03,
    freq: 1.1,
    ridged: false,
    plateau: None,
    fill: (20.0, 26.0),
    threshold: 0.58,
    shade: 0.42,
    outline: Some(0.52),
    snow: None,
    label: "heads_slope",
};

/// Where the strip of sea beyond the slope starts, above the horizon.
const SEA: f64 = 0.055;

const BIG: &[&str] = &[
    "     __________     ",
    "   .'          '.   ",
    "  /             :\\  ",
    "  |             :|  ",
    "  |.-------------|  ",
    "  |%%%%%\\  /%%%%%|  ",
    " .|#@@#' || '#@@#|. ",
    " ||'--'  ||  '--'|| ",
    " ||      ||     :|| ",
    " ||      ||     :|| ",
    " ||     /  \\    :|| ",
    " '|    /_.._\\   :|' ",
    "  |     '  '   ::|  ",
    "  |  .________. :|  ",
    "  |  '--------'::|  ",
    "  |      ''    ::|  ",
    "  \\            ::/  ",
    "   |'-.____.-' :|   ",
    "   |          ::|   ",
    "  /           :::\\  ",
];
const MIDDLE: &[&str] = &[
    "    _______    ",
    "  .'       '.  ",
    "  |         |  ",
    "  |.-------.|  ",
    "  |%%%\\ /%%%|  ",
    " .|@@' | '@@|. ",
    " ||    |   :|| ",
    " ||   / \\  :|| ",
    " '|   '-'  :|' ",
    "  | .____.::|  ",
    "  | '----'::|  ",
    "  \\       ::/  ",
    "   |'-._.-':|  ",
    "  /        ::\\ ",
];
const SMALL: &[&str] = &[
    "  ____  ",
    " /    \\ ",
    " |%%%%| ",
    ".|@||@|.",
    "'| || |'",
    " |.__:| ",
    " \\ -- / ",
    " /   :\\ ",
];
const TINY: &[&str] = &[" __ ", "|%%|", "|''|", "|=:|"];
const FALLEN: &[&str] = &[
    "  .------.______.---. ",
    " /  %@  /   __  |   :\\",
    "|   %@ <____  | |  ::|",
    " \\__%@_______\\|_|_::/ ",
];

/// A head standing on the turf at `(col, row)`: the stamp, its stone pitted
/// with age, grass over its foot.
fn head(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    shape: &[&str],
    (col, row): (i64, i64),
    sunk: i64,
    shade: f64,
) {
    let seed = hash_label(ctx.terrain, "heads_stone");
    let shape = &shape[..shape.len() - (sunk as usize).min(shape.len() / 3)];
    details::stamp_solid(ctx, cells, shape, col, row, shade);
    let (half, high) = (details::width(shape) / 2, shape.len() as i64);
    for r in row - high + 1..=row {
        for c in col - half..=col + half {
            let bare = details::empty(ctx, cells, c, r);
            // (Only what is inside it: its outline is either side.)
            let line = shape[(r - (row - high + 1)) as usize];
            let x = (c - (col - details::width(shape) / 2)) as usize;
            let inside = line.find(|g| g != ' ').is_some_and(|a| a < x)
                && line.rfind(|g| g != ' ').is_some_and(|b| b > x);
            if bare && inside && unit_from_hash(hash3(seed, c, r)) < 0.1 {
                put(ctx, cells, c, r, id('.'), shade * 0.6);
            }
        }
    }
    details::shelter(ctx, sky, col - half, col + half, row - high + 1);
    for c in col - half - 1..=col + half + 1 {
        let k = hash3(seed, c, row);
        let g = TURF[(k % 5) as usize];
        if unit_from_hash(k >> 7) < 0.8 {
            put(ctx, cells, c, row, g, 0.55);
        }
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "stone_heads");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x4EAD));
    let air = details::low_sun(ctx, cells);
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    // A strip of sea, a headland at one end of it.
    let (sea, land) = (ctx.horizon - SEA, ctx.horizon + 0.06);
    for r in layers::row_at(ctx, sea).max(0)..layers::row_at(ctx, land) {
        for c in 0..i64::from(ctx.cols) {
            let n = fbm2(seed, co.nx(c as u32) * ctx.aspect * 8.0, r as f64 * 0.7, 3);
            let (g, s) = match n {
                _ if r == layers::row_at(ctx, sea) => (id('-'), 0.42),
                n if n > 0.62 => (id('~'), 0.36),
                n if n > 0.54 => (id('-'), 0.28),
                _ => (EMPTY, 0.0),
            };
            put(ctx, cells, c, r, g, s);
        }
    }
    for s in sky.iter_mut() {
        *s = s.min(sea);
    }
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let edge = 0.3 + 0.12 * pick(1);
    for c in 0..i64::from(ctx.cols) {
        let nx = co.nx(c as u32);
        let d = 0.5 - side * (nx - 0.5);
        if d > edge {
            continue;
        }
        let high = (1.0 - d / edge) * 0.6 + 0.4;
        let top = sea - (sea - HEADLAND.top(ctx, nx)).max(0.01) * high;
        for r in layers::row_at(ctx, top)..=layers::row_at(ctx, sea) {
            let u = unit_from_hash(hash3(seed ^ 9, c, r));
            let g = match u {
                _ if r == layers::row_at(ctx, top) => id('_'),
                u if u < 0.3 => glyphs::DISTANT[(u * 13.0) as usize % 4],
                _ => EMPTY,
            };
            put(ctx, cells, c, r, g, if g == id('_') { 0.4 } else { 0.24 });
        }
        sky[c as usize] = sky[c as usize].min(top);
    }

    let land = layers::paint(ctx, cells, &[SLOPE]);
    let land: Vec<f64> = land.iter().map(|l| l.min(sea)).collect();
    details::lay(ctx, &mut sky, &land);

    // The row of them, smaller up the slope; then the big ones in front.
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let stand = |c: i64, down: f64| {
        let nx = co.nx(c.clamp(0, i64::from(ctx.cols) - 1) as u32);
        layers::row_at(ctx, SLOPE.top(ctx, nx) + down)
    };
    let tiny = ctx.row_scale() < 0.6;
    for i in 0..9 {
        let c = at(-0.5 + 0.12 * i as f64 + 0.05 * pick(20 + i));
        let shape = if i % 3 == 1 && !tiny { SMALL } else { TINY };
        if details::clear_of_group(ctx, c, details::width(shape) / 2 + 2) {
            let sunk = (pick(40 + i) * 2.0) as i64;
            head(ctx, cells, &mut sky, shape, (c, stand(c, 0.012)), sunk, 0.5);
        }
    }
    let wide = ctx.aspect >= 1.0;
    let (big, middle) = if tiny { (MIDDLE, SMALL) } else { (BIG, MIDDLE) };
    let front: &[(f64, f64, bool)] = if wide {
        &[
            (0.1, 0.05, false),
            (0.38, 0.1, true),
            (-0.34, 0.07, false),
            (0.24, 0.08, true),
        ]
    } else {
        &[(0.34, 0.16, true), (-0.1, 0.05, false)]
    };
    for (i, &(off, down, large)) in front.iter().enumerate() {
        let i = i as i64;
        let c = at(off + 0.04 * (pick(60 + i) - 0.5));
        let shape = if large { big } else { middle };
        if details::clear_of_group(ctx, c, details::width(shape) / 2 + 3) {
            let sunk = (pick(70 + i) * 5.0) as i64;
            let shade = if large { 0.72 } else { 0.62 };
            head(
                ctx,
                cells,
                &mut sky,
                shape,
                (c, stand(c, down)),
                sunk,
                shade,
            );
        }
    }
    let c = at(-0.24 - 0.1 * pick(80));
    if details::clear_of_group(ctx, c, 14) && pick(81) < 0.7 {
        let row = stand(c, 0.17 + 0.05 * pick(82));
        details::stamp_solid(ctx, cells, FALLEN, c, row, 0.6);
    }
    details::aloft(ctx, sky, &air)
}
