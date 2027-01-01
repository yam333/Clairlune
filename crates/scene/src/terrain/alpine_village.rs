//! Mountain village: snowy roofs in rows up a slope, a church among them,
//! firs about and high peaks behind, the windows lit from golden hour on.
//! The focal group stands on a shelf of snow.

use super::layers::{self, Layer, Snow, put};
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};

const SNOW: [u8; 3] = [id('.'), id(':'), id('\'')];

const PEAKS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.3,
    amp: 0.24,
    freq: 1.5,
    ridged: true,
    plateau: None,
    fill: (22.0, 14.0),
    threshold: 0.42,
    shade: 0.3,
    outline: Some(0.5),
    snow: Some(Snow {
        line: 0.35,
        rows: 2.5,
        glyphs: &SNOW,
        shade: 0.66,
    }),
    label: "village_peaks",
};
const SHOULDER: Layer = Layer {
    family: &SNOW,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.13,
    amp: 0.1,
    freq: 1.7,
    ridged: false,
    plateau: None,
    fill: (20.0, 16.0),
    threshold: 0.58,
    shade: 0.3,
    outline: Some(0.44),
    snow: None,
    label: "village_shoulder",
};
const SLOPE: Layer = Layer {
    family: &SNOW,
    hatch: None,
    base: -0.02,
    amp: 0.04,
    freq: 1.1,
    ridged: false,
    plateau: None,
    fill: (16.0, 20.0),
    threshold: 0.64,
    shade: 0.34,
    outline: Some(0.5),
    snow: None,
    label: "village_slope",
};

const CHURCH: &[&str] = &[
    "     |              ",
    "    -|-             ",
    "     ^              ",
    "    / \\             ",
    "   /   \\            ",
    "  /_____\\           ",
    "   |-o-|            ",
    "   |   |_________   ",
    "   | # /         \\  ",
    "   |  /  '    '   \\ ",
    "   | /_____________\\",
    "   |  | #  #  #  # |",
    "   |  | #  #  #  # |",
    "   |^_|____________|",
];
const CHALET: &[&str] = &[
    "      _      ",
    "    .' '.  _ ",
    "  .'  '  '| |",
    ".'  '   '  '.",
    "'_|-------|_'",
    "  | #   # |  ",
    "  |=======|  ",
    "  |_#_^_#_|  ",
];
const LONG_HOUSE: &[&str] = &[
    "    _           ",
    " __| |_________ ",
    "/  '     '   ' \\",
    "/_______________\\",
    " | #  #  ^  # |  ",
    " |____________|  ",
];
const COTTAGE: &[&str] = &["   _____ ", "  /  '  \\", " /_'____\\", "  |# ^#| "];
const FIRS: [&[&str]; 3] = [
    &["  ^  ", " /'\\ ", " /^\\ ", "/_^_\\", "  |  "],
    &[
        "   ^   ", "  /'\\  ", "  /^\\  ", " /'^ \\ ", " /^ ^\\ ", "/_^_^_\\", "   |   ",
    ],
    &[" ^ ", "/^\\", " | "],
];

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "alpine_village");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0xA17));
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let lit = lamps_lit(ctx.tod);
    let big = ctx.row_scale() > 0.6;
    let tall = ctx.aspect < 1.0;
    let cols = i64::from(ctx.cols);
    let mut sky = layers::paint(ctx, cells, &[PEAKS, SHOULDER]);
    let top =
        |l: &Layer, c: i64| layers::row_at(ctx, l.top(ctx, co.nx(c.clamp(0, cols - 1) as u32)));

    // Firs up the shoulder, thicker in some places.
    for i in 0..(54.0 * ctx.aspect) as i64 {
        let c = (pick(100 + i) * cols as f64) as i64;
        let row = top(&SHOULDER, c) + (pick(200 + i) * 7.0 * ctx.row_scale()) as i64;
        if details::clear_of_group(ctx, c, 3) {
            let shape = if i % 3 == 0 && big { FIRS[0] } else { FIRS[2] };
            details::stamp_solid(ctx, cells, shape, c, row, 0.34);
            details::shelter(ctx, &mut sky, c - 1, c + 1, row - shape.len() as i64 + 1);
        }
    }
    let land = layers::paint(ctx, cells, &[SLOPE]);
    details::lay(ctx, &mut sky, &land);

    // The village, its houses in rows, the nearer ones lower and in front;
    // the church stands in the second row.
    let church = at(0.24 + 0.04 * pick(1));
    let home = |cells: &mut [Cell], sky: &mut [f64], shape: &[&str], c: i64, row: i64, s: f64| {
        let half = details::width(shape) / 2;
        if !details::clear_of_group(ctx, c, half + 2) {
            return;
        }
        details::stamp_solid(ctx, cells, shape, c, row, s);
        if lit {
            details::light_up(ctx, cells, shape, (c, row), "#", 1.0);
        }
        details::shelter(ctx, sky, c - half, c + half, row - shape.len() as i64 + 1);
        // Smoke from some of the chimneys.
        let k = hash3(seed ^ 0x50, c, row);
        if unit_from_hash(k) < 0.45 {
            let (x, up) = (c - half / 2, row - shape.len() as i64);
            for (d, g) in [(0, '\''), (1, '.'), (1, '\''), (2, '.')]
                .into_iter()
                .enumerate()
            {
                let (c, r) = (x + g.0, up - d as i64);
                if details::empty(ctx, cells, c, r) {
                    put(ctx, cells, c, r, id(g.1), 0.34 - 0.05 * d as f64);
                }
            }
        }
    };
    let row_of = |n: usize| [0.0, 6.0, 13.0][n] * ctx.row_scale();
    for n in 0..3usize {
        let shade = [0.42, 0.54, 0.66][n];
        let apart = [13.0, 20.0, 27.0][n];
        let mut c = (pick(10 + n as i64) * apart) as i64 - 4;
        let mut i = 0i64;
        while c < cols {
            i += 1;
            let k = |s: i64| unit_from_hash(hash3(seed ^ n as u64, i, s));
            let shape = match (n, (k(1) * 3.0) as u32) {
                (0, _) => COTTAGE,
                (_, _) if !big => COTTAGE,
                (_, 0) => CHALET,
                (_, 1) => LONG_HOUSE,
                _ => CHALET,
            };
            // Fewer of them toward the edges of the village.
            let off = (co.nx(c.clamp(0, cols - 1) as u32) - 0.5) * side;
            let keep = 0.92 - 1.6 * (off - 0.16).abs();
            let base = top(&SLOPE, c) + 2 + row_of(n) as i64 + (k(2) * 2.0) as i64;
            if n == 1 && (c - church).abs() < 18 {
                if k(9) < 2.0 && (c - church).abs() < (apart / 2.0) as i64 + 1 && big {
                    let base = top(&SLOPE, church) + 2 + row_of(n) as i64;
                    home(cells, &mut sky, CHURCH, church, base, 0.62);
                }
            } else if k(3) < keep {
                home(cells, &mut sky, shape, c, base, shade);
            } else if details::clear_of_group(ctx, c, 5) && k(4) < 0.7 {
                let fir = if big {
                    FIRS[usize::from(n > 0)]
                } else {
                    FIRS[2]
                };
                details::stamp_solid(ctx, cells, fir, c, base, shade * 0.9);
                details::shelter(ctx, &mut sky, c - 3, c + 3, base - fir.len() as i64 + 1);
            }
            c += (apart * (0.75 + 0.5 * k(5))) as i64;
        }
    }
    // Firs in front, at the screen's edges.
    let near: &[f64] = if tall {
        &[0.46]
    } else {
        &[0.46, -0.45, 0.39, -0.39]
    };
    for (i, &off) in near.iter().enumerate() {
        let c = at(off + 0.03 * (pick(40 + i as i64) - 0.5));
        let row = layers::row_at(ctx, ctx.horizon + 0.2 + 0.05 * (i % 2) as f64);
        if details::clear_of_group(ctx, c, 9) {
            fir(
                ctx,
                cells,
                seed ^ i as u64,
                (c, row),
                ctx.sized(25.0 - 4.0 * (i / 2) as f64),
            );
        }
    }
    sky
}

/// A tall fir in front, its boughs heavy with snow.
fn fir(ctx: &Ctx, cells: &mut [Cell], seed: u64, (col, foot): (i64, i64), tall: i64) {
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let tall = tall.max(5);
    for i in 0..tall {
        let down = i as f64 / tall as f64;
        // Boughs step out and in again on the way down.
        let tier = (down * 6.0).fract();
        let half = (tall as f64 * 0.27 * wide * (0.1 + 0.9 * down) * (0.62 + 0.38 * tier)) as i64;
        let row = foot - tall + i;
        for c in col - half..=col + half {
            let k = unit_from_hash(hash3(seed, c, row));
            let edge = c == col - half || c == col + half;
            let (g, s) = match k {
                _ if half == 0 => ('^', 0.7),
                _ if edge && c < col => ('/', 0.66),
                _ if edge => ('\\', 0.66),
                k if tier < 0.34 && k < 0.66 => ('\'', 0.4),
                k if k < 0.34 => ('^', 0.58),
                k if k < 0.52 => ('/', 0.5),
                k if k < 0.7 => ('\\', 0.5),
                k if k < 0.84 => ('%', 0.56),
                _ => (' ', 0.0),
            };
            let g = if g == ' ' { glyphs::EMPTY } else { id(g) };
            details::put_bright(ctx, cells, c, row, g, s);
        }
    }
    for c in col - 1..=col + 1 {
        details::put_bright(ctx, cells, c, foot, id('|'), 0.56);
    }
}
