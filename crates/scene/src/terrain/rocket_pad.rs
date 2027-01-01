//! Rocket pad: a rocket standing by its tower on a wide plain, vapour
//! rolling off it, floodlights on it after dark, tanks and masts about. The
//! focal group watches from a grassy bank.

use super::layers::{self, Layer, put};
use super::strokes::line;
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::clamp01;
use crate::noise::fbm2;

const GRASS: [u8; 4] = [id('.'), id(','), id('\''), id('"')];

const FAR: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.045,
    amp: 0.03,
    freq: 1.2,
    ridged: false,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.56,
    shade: 0.22,
    outline: Some(0.34),
    snow: None,
    label: "pad_far",
};
const PLAIN: Layer = Layer {
    family: &GRASS,
    hatch: None,
    base: 0.02,
    amp: 0.012,
    freq: 0.9,
    ridged: false,
    plateau: None,
    fill: (15.0, 30.0),
    threshold: 0.6,
    shade: 0.4,
    outline: Some(0.46),
    snow: None,
    label: "pad_plain",
};

const TANK: &[&str] = &[
    "   ___   ",
    " .'   '. ",
    "/  ___  \\",
    "|=======|",
    "\\       /",
    " '.___.' ",
    "  /| |\\  ",
];
const HANGAR: &[&str] = &[
    "  ______________  ",
    " /=============/\\ ",
    "/_____________/  \\",
    "|  | # | # |  |##|",
    "|__|___|___|__|##|",
];

/// The rocket: a tall core with a booster either side, `tall` rows from the
/// pad to its tip. Returns its half width and the row of its tip.
fn rocket(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    (col, foot): (i64, i64),
    tall: i64,
    left: bool,
) -> (i64, i64) {
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let t = tall as f64;
    let core = (t * 0.055 * wide).round().max(1.0) as i64;
    let side = (t * 0.036 * wide).round().max(1.0) as i64;
    let seed = hash_label(ctx.terrain, "pad_rocket");
    let mut body = |mid: i64, half: i64, base: i64, high: i64, nose: i64, main: bool| {
        for i in 0..=high {
            let row = base - i;
            let up = high - i;
            // The nose comes in to a point in a curve.
            let w = if up < nose {
                let x = up as f64 / nose as f64;
                (half as f64 * x.max(0.0).sqrt()).round() as i64
            } else {
                half
            };
            for x in -w..=w {
                let u = x as f64 / (half.max(1)) as f64;
                let away = if left { u } else { -u };
                let at = i as f64 / high as f64;
                let n = unit_from_hash(hash3(seed, mid + x, row));
                let (g, s) = if up == 0 {
                    ('^', 0.9)
                } else if x == -w {
                    (if up < nose { '/' } else { '|' }, 0.86)
                } else if x == w {
                    (if up < nose { '\\' } else { '|' }, 0.86)
                } else if up == nose || i == high / 3 || (main && i == high * 2 / 3) {
                    ('=', 0.7)
                } else if main && (0.44..0.6).contains(&at) && x == 0 {
                    // Its name down the side.
                    (['+', 'X', 'O', '+'][(i % 4) as usize], 0.8)
                } else if i == 0 {
                    ('#', 0.7)
                } else if (at < 0.1 && main) || away > 0.55 {
                    ('%', 0.46)
                } else if away > 0.15 && n < 0.8 {
                    (':', 0.36)
                } else {
                    (' ', 0.0)
                };
                let g = if g == ' ' { EMPTY } else { id(g) };
                details::put_bright(ctx, cells, mid + x, row, g, s);
            }
            details::shelter(ctx, sky, mid - w, mid + w, row);
        }
        // The engine's bell.
        for (d, g) in [(1, '/'), (1, '\\')] {
            let x = if g == '/' {
                -half / 2 - 1
            } else {
                half / 2 + 1
            };
            details::put_bright(ctx, cells, mid + x, base + d, id(g), 0.7);
        }
    };
    let gap = core + side + 1;
    for d in [-gap, gap] {
        body(
            col + d,
            side,
            foot,
            tall * 56 / 100,
            (tall / 9).max(2),
            false,
        );
    }
    body(col, core, foot, tall, (tall / 6).max(2), true);
    (gap + side, foot - tall)
}

/// The tower beside it: a lattice with floors, arms across to the rocket.
fn tower(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    (col, foot): (i64, i64),
    half: i64,
    top: i64,
    reach: i64,
) {
    let lit = lamps_lit(ctx.tod);
    let floor = ctx.sized(6.0).max(3);
    for row in top..=foot {
        let d = foot - row;
        for x in -half..=half {
            let w = (half * 2).max(1);
            let r = d % floor * w / floor;
            let (g, s) = if x.abs() == half {
                ('|', 0.66)
            } else if d % floor == 0 {
                ('=', 0.56)
            } else if x + half == r || half - x == r {
                (if x + half == r { '/' } else { '\\' }, 0.44)
            } else {
                (' ', 0.0)
            };
            let g = if g == ' ' { EMPTY } else { id(g) };
            details::put_bright(ctx, cells, col + x, row, g, s);
        }
    }
    // The arms, and a walkway to the door at the top.
    let way = reach.signum();
    for t in [0.24, 0.52, 0.84] {
        let row = foot - ((foot - top) as f64 * t) as i64 / floor * floor;
        for x in half + 1..reach.abs() {
            details::put_bright(ctx, cells, col + way * x, row, id('='), 0.66);
            if x % 3 == 1 {
                details::put_bright(ctx, cells, col + way * x, row + 1, id('\''), 0.5);
            }
        }
    }
    // The crane and the rod on top.
    for x in 0..(reach.abs() * 3 / 4) {
        details::put_bright(ctx, cells, col + way * x, top - 2, id('-'), 0.66);
    }
    let rod = ctx.sized(9.0).max(3);
    for d in 1..=rod {
        details::put_bright(ctx, cells, col, top - d, id('|'), 0.6);
    }
    let (g, s) = if lit { ('*', 1.0) } else { ('\'', 0.6) };
    details::put_bright(ctx, cells, col, top - rod - 1, id(g), s);
    if lit {
        for d in (floor..foot - top).step_by(floor as usize * 2) {
            details::put_bright(ctx, cells, col - way * half, foot - d, id('o'), 0.9);
        }
    }
    details::shelter(ctx, sky, col - half, col + half, top - rod - 1);
    let (a, b) = (col, col + way * reach.abs() * 3 / 4);
    details::shelter(ctx, sky, a.min(b), a.max(b), top - 2);
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "rocket_pad");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x40C));
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let lit = lamps_lit(ctx.tod);
    let narrow = ctx.aspect < 1.0;
    let mut sky = layers::paint(ctx, cells, &[FAR]);
    let foot = layers::row_at(ctx, ctx.horizon) + 1;

    let tall = ctx
        .sized(if narrow { 38.0 } else { 46.0 } + 4.0 * pick(1))
        .min(foot - 6)
        .max(8);
    let c = at(if narrow { 0.2 } else { 0.24 + 0.03 * pick(2) });
    let pad = foot - ctx.sized(3.0).max(1);

    // Beams on it from either side after dark.
    if lit {
        for (i, off) in [-0.17, 0.14].into_iter().enumerate() {
            let from = (
                c + (off * co.w / f64::from(co.g.cell_w)) as i64,
                foot - ctx.sized(3.0),
            );
            for row in (foot - tall)..from.1 {
                let t = (from.1 - row) as f64 / (from.1 - (foot - tall)) as f64;
                let mid = from.0 as f64 + (c - from.0) as f64 * t;
                let half = (1.0 + 9.0 * t) * wide * 0.5 * ctx.row_scale();
                for x in (mid - half) as i64..=(mid + half) as i64 {
                    let k = unit_from_hash(hash3(seed ^ 0x51, x, row * 2 + i as i64));
                    if k < 0.34 * (1.0 - 0.75 * t) && details::empty(ctx, cells, x, row) {
                        put(ctx, cells, x, row, id('.'), 0.5 - 0.3 * t);
                    }
                }
                details::shelter(ctx, &mut sky, mid as i64, mid as i64, row);
            }
        }
    }

    // The rocket, its tower on the far side from the group.
    let left = pick(3) < 0.5;
    let gap = (tall as f64 * 0.16 * wide) as i64 + 4;
    let half = (tall as f64 * 0.06 * wide).round().max(2.0) as i64;
    let way = side as i64;
    let top = pad - tall * 92 / 100;
    tower(
        ctx,
        cells,
        &mut sky,
        (c + way * (gap + half + 1), foot),
        half,
        top,
        -way * (gap + half + 1),
    );
    let (reach, tip) = rocket(ctx, cells, &mut sky, (c, pad), tall, left);
    let _ = tip;
    // Masts against lightning, wires between them.
    let masts = [
        c - way * (gap + half + 8),
        c + way * (gap * 2 + half * 2 + 8),
    ];
    let head = pad - tall - ctx.sized(1.0);
    for m in masts {
        if details::clear_of_group(ctx, m, 2) {
            for row in head.max(1)..=foot {
                put(
                    ctx,
                    cells,
                    m,
                    row,
                    id(if row % 4 == 0 { '+' } else { '|' }),
                    0.36,
                );
            }
            details::shelter(ctx, &mut sky, m, m, head.max(1));
        }
    }
    // The pad it stands on, and the trench under it.
    let w = reach + half * 2 + gap / 2;
    for row in pad + 1..=foot {
        let d = row - pad;
        for x in -w - d..=w + d {
            let edge = x.abs() == w + d;
            let g = if edge {
                if x < 0 { '/' } else { '\\' }
            } else if d == 1 {
                '='
            } else if x.abs() < reach / 2 {
                ' '
            } else if (x + d).rem_euclid(3) == 0 {
                '#'
            } else {
                '-'
            };
            let g = if g == ' ' { EMPTY } else { id(g) };
            details::put_bright(ctx, cells, c + x, row, g, 0.6);
        }
    }
    // Vapour rolling off it.
    for row in pad - ctx.sized(6.0)..=foot {
        let low = clamp01((row - (pad - ctx.sized(6.0))) as f64 / ctx.sized(9.0).max(1) as f64);
        for x in -w * 2..=w * 2 {
            let off = (x as f64 / (w as f64 * 1.9)).abs();
            let n = fbm2(seed ^ 0x77, (c + x) as f64 * 0.07, row as f64 * 0.24, 3);
            let d = n - 0.34 - 0.5 * off - 0.2 * (1.0 - low);
            if d > 0.0 && (x.abs() > reach || row > pad) {
                let g = [id('.'), id(':'), id('o'), id('O')][((d * 14.0) as usize).min(3)];
                put(ctx, cells, c + x, row, g, 0.34 + d.min(0.3));
            }
        }
    }

    let land = layers::paint(ctx, cells, &[PLAIN]);
    details::lay(ctx, &mut sky, &land);
    let big = ctx.row_scale() > 0.6;
    let mut stand = |shape: &[&str], off: f64, down: i64, s: f64| {
        let c = at(off);
        let half = details::width(shape) / 2;
        if big && details::clear_of_group(ctx, c, half + 2) {
            details::stamp_solid(ctx, cells, shape, c, foot + down, s);
            if lit {
                details::light_up(ctx, cells, shape, (c, foot + down), "#", 0.9);
            }
            let top = foot + down - shape.len() as i64 + 1;
            details::shelter(ctx, &mut sky, c - half, c + half, top);
        }
    };
    stand(HANGAR, -0.38 + 0.05 * pick(5), 0, 0.5);
    stand(TANK, 0.44, 1, 0.56);
    stand(TANK, 0.405, 2, 0.6);
    // The road out to it, and a fence along the near side.
    let from = (at(0.02), foot + ctx.scaled(26.0));
    for d in [-3, 3] {
        line(ctx, cells, (from.0 + d * 4, from.1), (c + d, foot + 1), 0.4);
    }
    let fence = foot + ctx.scaled(8.0).max(2);
    for x in 0..i64::from(ctx.cols) {
        if details::clear_of_group(ctx, x, 8) {
            if x % 9 == 0 {
                for d in 0..3 {
                    put(ctx, cells, x, fence - d, id('|'), 0.72);
                }
            } else {
                put(ctx, cells, x, fence - 2, id('-'), 0.46);
                put(ctx, cells, x, fence - 1, id('-'), 0.34);
            }
        }
    }
    sky
}
