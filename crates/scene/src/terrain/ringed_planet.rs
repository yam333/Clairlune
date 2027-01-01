//! Ringed planet: another world under a sky filled by a banded giant and
//! its rings, a moon or two beside it, spires of worn rock along the plain.
//! The focal group stands on a rock ledge.

use super::layers::{self, Layer, put};
use super::{Ctx, details, family_glyph};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{clamp01, smoothstep};
use crate::noise::{fbm1, fbm2};

const DUST: [u8; 4] = [id('.'), id(':'), id('\''), id('o')];
/// The giant's bands, light to heavy.
const BANDS: [u8; 6] = [id('.'), id(':'), id('-'), id('='), id('%'), id('#')];
const STONE: [u8; 5] = [id('.'), id(':'), id(';'), id('x'), id('%')];

const FAR: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.05,
    amp: 0.06,
    freq: 1.9,
    ridged: true,
    plateau: None,
    fill: (26.0, 16.0),
    threshold: 0.5,
    shade: 0.28,
    outline: Some(0.46),
    snow: None,
    label: "ringed_far",
};
const PLAIN: Layer = Layer {
    family: &DUST,
    hatch: None,
    base: 0.05,
    amp: 0.03,
    freq: 1.7,
    ridged: false,
    plateau: None,
    fill: (14.0, 24.0),
    threshold: 0.58,
    shade: 0.5,
    outline: Some(0.58),
    snow: None,
    label: "ringed_plain",
};

/// The giant: a disc of `r` pixels round `(cx, cy)`, its rings an ellipse
/// tilted across it, in front below and behind above, their gap dark and
/// its shadow on them.
fn giant(ctx: &Ctx, cells: &mut [Cell], air: &mut [f64], (cx, cy): (f64, f64), r: f64) {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "ringed_giant");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x6A5));
    let lit = if pick(1) < 0.5 { -1.0 } else { 1.0 };
    // The rings' tilt and how far open they are.
    let lean = (0.16 + 0.16 * pick(2)) * if pick(3) < 0.5 { -1.0 } else { 1.0 };
    let open = 0.2 + 0.1 * pick(4);
    let (inner, outer) = (1.32, 2.2);
    for col in 0..ctx.cols {
        let x = (co.nx(col) * co.w - cx) / r;
        let mut highest: Option<i64> = None;
        for row in 0..ctx.rows {
            let y = (co.ny(row) * co.h - cy) / r;
            // Along and across the rings.
            let (u, v) = (x + y * lean, (y - x * lean) / open);
            let d = (u * u + v * v).sqrt();
            let ring = (inner..=outer).contains(&d);
            let ball = x * x + y * y <= 1.0;
            let front = v > 0.0;
            if !(ball || ring) {
                continue;
            }
            let (glyph, s) = if ring && (front || !ball) {
                let t = (d - inner) / (outer - inner);
                // The gap between the two rings, and finer ones.
                let gap = (0.56..0.66).contains(&t);
                let fine = fbm1(seed ^ 3, t * 22.0, 2);
                // The giant's shadow falls across the rings behind it.
                let shadow = !front && u * lit < 0.0 && u.abs() < 1.05;
                let k = hash3(seed ^ 4, i64::from(col), i64::from(row));
                let edge = !(0.045..=0.955).contains(&t);
                if edge && !shadow {
                    (id('-'), 0.62)
                } else if gap || shadow || unit_from_hash(k) > 0.62 + 0.62 * fine {
                    (EMPTY, 0.0)
                } else {
                    let g = match fine {
                        f if f > 0.6 => '=',
                        f if f > 0.46 => '-',
                        _ => '.',
                    };
                    (id(g), if ball { 0.62 } else { 0.5 } + 0.3 * fine)
                }
            } else {
                let round = (1.0 - x * x - y * y).max(0.0).sqrt();
                // Lit from one side and a little above.
                let day = 0.8 * x * lit - 0.3 * y + 0.5 * round;
                let rim = x * x + y * y > 0.9;
                // Bands along the rings' plane, stirred a little.
                let stir = (fbm2(seed, u * 2.0, v * open * 7.0, 3) - 0.5) * 0.3;
                let band = fbm1(seed ^ 5, (y - x * lean + stir) * 5.0 + 7.0, 3);
                // (Darker where the rings' shadow falls, just above them.)
                let under = v < 0.0 && (0.72..1.2).contains(&d);
                let light = clamp01(0.18 + day) * if under { 0.45 } else { 1.0 };
                let n = clamp01((band - 0.5) * 2.0 + 0.5) * (0.35 + 0.65 * light);
                if light < 0.14 && !rim {
                    (EMPTY, 0.0)
                } else if rim {
                    (id(if light > 0.3 { ':' } else { '.' }), 0.3 + 0.3 * light)
                } else {
                    let g = family_glyph(&BANDS, n, 0.0, seed, col, row);
                    (g, (0.26 + 0.34 * light) * (0.75 + 0.25 * round))
                }
            };
            details::float(ctx, cells, i64::from(col), i64::from(row), glyph, s);
            highest.get_or_insert(i64::from(row));
        }
        if let Some(h) = highest {
            details::hang(ctx, air, (i64::from(col), i64::from(col)), h);
        }
    }
}

/// A spire of worn rock: a stem narrower than its cap.
#[allow(clippy::too_many_arguments)]
fn spire(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    (col, foot): (i64, i64),
    tall: i64,
    half: f64,
    shade: f64,
    k: i64,
) {
    let seed = hash_label(ctx.terrain, "ringed_spires") ^ k as u64;
    let left = unit_from_hash(seed) < 0.5;
    for i in 0..=tall {
        let up = i as f64 / tall as f64;
        // Wide at the foot, drawn in below the cap, rounded on top.
        let w = 0.5 + 0.9 * (1.0 - smoothstep(0.0, 0.5, up)) + 0.55 * smoothstep(0.6, 0.8, up);
        let w =
            w * (1.0 - smoothstep(0.86, 1.06, up)) + 0.1 * (fbm1(seed, i as f64 * 0.5, 2) - 0.5);
        let w = (w * half).round().max(0.0) as i64;
        let row = foot - i;
        for c in col - w..=col + w {
            let u = (c - col) as f64 / (w.max(1)) as f64;
            let away = if left { u } else { -u };
            let n = fbm2(seed, c as f64 * 0.2, row as f64 * 0.5, 2);
            let g = if c == col - w {
                id('/')
            } else if c == col + w {
                id('\\')
            } else if i == tall {
                id('_')
            } else if away > 0.1 || n > 0.6 {
                let d = clamp01(0.3 + 0.6 * away + (n - 0.5));
                family_glyph(&STONE, d, 0.0, seed, c.max(0) as u32, row.max(0) as u32)
            } else if row % 3 == 0 {
                id('-')
            } else {
                EMPTY
            };
            let g = if g == id('/') && up > 0.5 && up < 0.72 {
                id('\\')
            } else if g == id('\\') && c == col + w && up > 0.5 && up < 0.72 {
                id('/')
            } else {
                g
            };
            put(ctx, cells, c, row, g, shade);
        }
        details::shelter(ctx, sky, col - w, col + w, row);
    }
}

const CRATER: &[&str] = &[" .--. ", "<____>"];

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "ringed_planet");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x916));
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    let tall = ctx.aspect < 1.0;
    // (What hangs in the sky is no shape standing against it.)
    let mut air = sky.clone();

    // A moon or two, then the giant.
    for i in 0..2 {
        if i == 1 && pick(1) < 0.35 {
            continue;
        }
        let off = [-0.3, -0.02][i as usize] - 0.08 * pick(2 + i);
        let (cx, cy) = (co.w * (0.5 + side * off), co.h * (0.1 + 0.16 * pick(4 + i)));
        let r = ctx.unit * (0.016 + 0.014 * pick(6 + i));
        let (a, b, top) = details::disc(ctx, cx, cy, r, |c, row, u, v| {
            let rim = u * u + v * v > 0.7;
            let g = if u * side > 0.35 {
                id('.')
            } else if rim {
                id('o')
            } else {
                id('O')
            };
            details::float(ctx, cells, c, row, g, 0.55);
        });
        details::hang(ctx, &mut air, (a, b), top);
    }
    let r = ctx.unit * (0.2 + 0.05 * pick(8)) * if tall { 0.82 } else { 1.0 };
    let middle = (
        co.w * (0.5 + side * if tall { 0.12 } else { 0.2 + 0.06 * pick(9) }),
        co.h * (ctx.horizon * (0.42 + 0.1 * pick(10))),
    );
    giant(ctx, cells, &mut air, middle, r);

    let land = layers::paint(ctx, cells, &[FAR]);
    details::lay(ctx, &mut sky, &land);
    // Spires, small ones far off and a couple nearer.
    let foot = |off: f64| layers::row_at(ctx, ctx.horizon + off);
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    for i in 0..7 {
        let c = at(-0.5 + 0.15 * i as f64 + 0.08 * pick(20 + i));
        let tall = ctx.sized(6.0 + 7.0 * pick(30 + i)).max(3);
        let half = (tall as f64 * 0.16 * wide).max(1.0);
        if details::clear_of_group(ctx, c, half as i64 * 2 + 2) {
            spire(ctx, cells, &mut sky, (c, foot(0.03)), tall, half, 0.36, i);
        }
    }
    let land = layers::paint(ctx, cells, &[PLAIN]);
    details::lay(ctx, &mut sky, &land);
    let near: &[f64] = if tall { &[0.42] } else { &[0.42, -0.4, 0.31] };
    for (i, &off) in near.iter().enumerate() {
        let i = i as i64;
        let c = at(off + 0.04 * pick(40 + i));
        let tall = ctx
            .sized([27.0, 20.0, 14.0][i as usize] + 6.0 * pick(50 + i))
            .max(5);
        let half = (tall as f64 * 0.17 * wide).max(2.0);
        if details::clear_of_group(ctx, c, half as i64 * 2 + 3) {
            spire(
                ctx,
                cells,
                &mut sky,
                (c, foot(0.12)),
                tall,
                half,
                0.58,
                10 + i,
            );
        }
    }
    for i in 0..(7.0 * ctx.aspect) as i64 {
        let c = (pick(60 + i) * f64::from(ctx.cols)) as i64;
        let top = PLAIN.top(ctx, co.nx(c as u32));
        if details::clear_of_group(ctx, c, 8) {
            let row = layers::row_at(ctx, top + 0.04 + (0.95 - top) * pick(80 + i));
            layers::stamp(ctx, cells, CRATER, c, row, 0.56);
        }
    }
    details::aloft(ctx, sky, &air)
}
