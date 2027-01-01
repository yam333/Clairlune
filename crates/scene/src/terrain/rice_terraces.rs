//! Rice terraces: a hillside cut into flooded steps that curve round it, each
//! with its earth wall and its rows of shoots, misty mountains behind, a hut
//! on stilts and a few farmers in straw hats. The focal group stands on a
//! grassy bank among them.

use super::layers::{self, Layer, put};
use super::strokes::slope_glyph;
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{lerp, smoothstep};
use crate::noise::{fbm1, value2};

const PEAKS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.3,
    amp: 0.11,
    freq: 1.6,
    ridged: true,
    plateau: None,
    fill: (22.0, 16.0),
    threshold: 0.58,
    shade: 0.2,
    outline: Some(0.34),
    snow: None,
    label: "terrace_peaks",
};
const SPUR: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.2,
    amp: 0.07,
    freq: 1.3,
    ridged: false,
    plateau: None,
    fill: (26.0, 20.0),
    threshold: 0.56,
    shade: 0.28,
    outline: Some(0.42),
    snow: None,
    label: "terrace_spur",
};

const HUT: &[&str] = &[
    "     _^_     ",
    "   _/ : \\_   ",
    " _/ : : : \\_ ",
    "/___________\\",
    "  |#| _ |#|  ",
    "  |__| |__|  ",
    "  |  |/|  |  ",
];
const PALM: &[&str] = &["\\\\|//", "/ | \\", "  |  ", "  |  "];
const FARMERS: [&[&str]; 3] = [
    &["_^_", "/|'", "/ \\"],
    &["    ", "_^_ ", " |\\,", "/ \\ "],
    &["_^_ ", "'|\\_", "/ \\ "],
];

/// The slope: how high the hillside starts and how many steps down a point
/// of it is.
struct Hill {
    seed: u64,
    /// -1 when the hill rises to the left, 1 to the right.
    side: f64,
}

impl Hill {
    /// Where the hillside starts (normalised y).
    fn top(&self, ctx: &Ctx, nx: f64) -> f64 {
        let along = 0.5 + self.side * (nx - 0.5);
        ctx.horizon
            - lerp(0.07, 0.27, smoothstep(0.1, 0.95, along))
            - 0.05 * (fbm1(self.seed, nx * 2.3 * ctx.aspect.min(1.6), 2) - 0.5)
    }

    /// Steps down from the top at a cell: whole numbers are the rims, closer
    /// together up the slope than down by the viewer.
    fn steps(&self, ctx: &Ctx, col: f64, row: f64) -> f64 {
        let g = &ctx.co.g;
        let nx = (f64::from(g.origin_x) + (col + 0.5) * f64::from(g.cell_w)) / ctx.co.w;
        let ny = (f64::from(g.origin_y) + (row + 0.5) * f64::from(g.cell_h)) / ctx.co.h;
        let d = (ny - self.top(ctx, nx)).max(0.0);
        // Rims about 0.025 of the height apart at the top, 0.09 at the foot.
        let down = 20.0 * (1.0 - crate::math::pow(0.5, d * 2.6));
        let (x, y) = (nx * ctx.aspect, ny);
        down + 2.6 * (value2(self.seed ^ 5, x * 2.1, y * 3.1) - 0.5)
            + 0.9 * (value2(self.seed ^ 6, x * 5.3, y * 6.1) - 0.5)
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "rice_terraces");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x21CE));
    let mut sky = layers::paint(ctx, cells, &[PEAKS, SPUR]);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let hill = Hill { seed, side };

    for col in 0..i64::from(ctx.cols) {
        let nx = co.nx(col as u32);
        let top = hill.top(ctx, nx);
        let first = layers::row_at(ctx, top);
        sky[col as usize] = sky[col as usize].min(top);
        for row in first.max(0)..i64::from(ctx.rows) {
            let idx = ctx.idx(col as u32, row as u32);
            cells[idx] = Cell::default();
            let near = ((row - first) as f64 / (0.5 * f64::from(ctx.rows))).min(1.0);
            if row == first {
                put(ctx, cells, col, row, id('_'), 0.5);
                continue;
            }
            let (c, r) = (col as f64, row as f64);
            let s = hill.steps(ctx, c, r);
            let (right, under) = (hill.steps(ctx, c + 1.0, r), hill.steps(ctx, c, r + 1.0));
            let (dx, dy) = (right - s, (under - s).max(0.02));
            let here = s.floor();
            let rim = if dy >= dx.abs() {
                under.floor() > here
            } else {
                right.floor() != here
            };
            if rim {
                let glyph = match slope_glyph(1.0, -dx / dy) {
                    g if g == id('-') => {
                        // Where the rim crosses the cell.
                        if (here + 1.0 - s) / dy > 0.6 {
                            id('_')
                        } else {
                            id('-')
                        }
                    }
                    g => g,
                };
                put(ctx, cells, col, row, glyph, 0.52 + 0.3 * near);
                continue;
            }
            // Rows below this step's upper rim: the earth wall, then water.
            let down = (s - here) / dy;
            let rows = 1.0 / dy;
            let wall = (rows * 0.26).max(if rows > 2.5 { 1.0 } else { 0.0 });
            let k = hash3(seed ^ 9, col, row);
            let u = unit_from_hash(k);
            if down < wall {
                let glyph = match u {
                    u if u < 0.4 => id(':'),
                    u if u < 0.72 => id(';'),
                    u if u < 0.9 => id('|'),
                    _ => EMPTY,
                };
                put(ctx, cells, col, row, glyph, 0.3 + 0.16 * near);
                continue;
            }
            // Some steps are planted in rows, the rest lie open to the sky.
            let plot = hash3(seed ^ 11, here as i64, 3);
            let planted = plot % 5 < 3;
            let (glyph, shade) = if planted && (col + row * 2).rem_euclid(4) == 0 && u < 0.86 {
                let g = if near > 0.45 { id('"') } else { id('\'') };
                (g, 0.42 + 0.22 * near)
            } else if !planted && u < 0.1 {
                (id('~'), 0.34 + 0.2 * near)
            } else if !planted && u < 0.24 {
                (id('-'), 0.3 + 0.16 * near)
            } else {
                (EMPTY, 0.0)
            };
            put(ctx, cells, col, row, glyph, shade);
        }
    }

    // Palms along the crest, and the hut up there.
    let hut_nx = 0.5 + side * (0.24 + 0.1 * pick(1));
    let hut = co.col_of(hut_nx * co.w);
    let crest = |c: i64| {
        layers::row_at(
            ctx,
            hill.top(ctx, co.nx(c.clamp(0, i64::from(ctx.cols) - 1) as u32)),
        )
    };
    for i in 0..7 {
        let c = co.col_of(co.w * (0.03 + 0.94 * pick(10 + i)));
        if (c - hut).abs() < 12 || !details::clear_of_group(ctx, c, 4) {
            continue;
        }
        let row = crest(c);
        layers::stamp(ctx, cells, PALM, c, row, 0.46);
        details::shelter(ctx, &mut sky, c - 2, c + 2, row - 3);
    }
    let row = crest(hut) + 2;
    details::stamp_solid(ctx, cells, HUT, hut, row, 0.62);
    details::shelter(ctx, &mut sky, hut - 6, hut + 6, row - HUT.len() as i64 + 1);
    if lamps_lit(ctx.tod) {
        details::light_up(ctx, cells, HUT, (hut, row), "#", 0.98);
    }

    // Farmers bent over their rows.
    for i in 0..5 {
        let c = co.col_of(co.w * (0.06 + 0.88 * pick(30 + i)));
        let (lo, hi) = (crest(c) + 6, i64::from(ctx.platform_row) + ctx.scaled(8.0));
        if hi <= lo || !details::clear_of_group(ctx, c, 5) || (c - hut).abs() < 9 {
            continue;
        }
        let r = lo + ((hi - lo) as f64 * pick(40 + i)) as i64;
        let who = FARMERS[(pick(50 + i) * 3.0) as usize % 3];
        details::stamp_solid(ctx, cells, who, c, r, 0.78);
    }
    sky
}
