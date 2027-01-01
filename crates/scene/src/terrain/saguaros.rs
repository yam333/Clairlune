//! Saguaros: a desert valley full of giant cacti, arms up, small on the far
//! rise and far taller than you up close, with prickly pears and barrels
//! between them, buttes behind and a big sun or moon.

use super::layers::{self, Layer, put};
use super::{Ctx, details};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};

const GRIT: [u8; 4] = [id('.'), id(','), id('\''), id(':')];

const BUTTES: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.07,
    amp: 0.07,
    freq: 1.5,
    ridged: false,
    plateau: Some(0.62),
    fill: (22.0, 30.0),
    threshold: 0.5,
    shade: 0.28,
    outline: Some(0.44),
    snow: None,
    label: "saguaro_buttes",
};
const RISE: Layer = Layer {
    family: &GRIT,
    hatch: None,
    base: -0.01,
    amp: 0.025,
    freq: 1.2,
    ridged: false,
    plateau: None,
    fill: (18.0, 26.0),
    threshold: 0.6,
    shade: 0.4,
    outline: Some(0.5),
    snow: None,
    label: "saguaro_rise",
};
const NEAR: Layer = Layer {
    family: &GRIT,
    hatch: None,
    base: 0.11,
    amp: 0.025,
    freq: 1.5,
    ridged: false,
    plateau: None,
    fill: (16.0, 24.0),
    threshold: 0.6,
    shade: 0.6,
    outline: Some(0.62),
    snow: None,
    label: "saguaro_near",
};

const FAR_ONES: [&[&str]; 3] = [
    &["  |  ", "| | |", "'-|-'", "  |  "],
    &[" | ", " |'", "'| ", " | "],
    &["  | |", "| |-'", "'-|  ", "  |  "],
];
const PEAR: &[&str] = &["  O O ", " O&OO ", "  OO& ", "   \"  "];
const BARREL: &[&str] = &[" .*. ", "/|||\\", "\\|||/"];
const BRUSH: &[&str] = &["\\\\|//", " \\|/ "];

/// One giant: a ribbed trunk `half` columns either side of `col`, rounded
/// at the top, and arms that go out and up.
struct Giant {
    col: i64,
    foot: i64,
    tall: i64,
    half: i64,
    shade: f64,
    seed: u64,
}

impl Giant {
    /// A ribbed column from `top` down to `foot`, its head rounded.
    fn stem(&self, ctx: &Ctx, cells: &mut [Cell], col: i64, half: i64, top: i64, foot: i64) {
        for c in col - half + 1..col + half {
            put(ctx, cells, c, top, id('_'), self.shade);
        }
        for r in top + 1..=foot {
            for c in col - half..=col + half {
                let edge = (c - col).abs() == half;
                let (g, s) = if edge && r == top + 1 {
                    (id(if c < col { '/' } else { '\\' }), self.shade)
                } else if edge {
                    (id('|'), self.shade)
                } else if (c - col).rem_euclid(2) == 0 {
                    // Ribs, with spines here and there.
                    let u = unit_from_hash(hash3(self.seed, c, r));
                    (id(if u < 0.2 { '\'' } else { ':' }), self.shade * 0.6)
                } else {
                    (EMPTY, 0.0)
                };
                put(ctx, cells, c, r, g, s);
            }
        }
    }

    fn paint(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64]) {
        let pick = |i: i64| unit_from_hash(hash3(self.seed, i, 0xA4));
        let top = self.foot - self.tall;
        let arm_half = (self.half - 1).max(1);
        let arms = 1 + (pick(1) * 2.99) as i64;
        let first = if pick(2) < 0.5 { 1 } else { -1 };
        for a in 0..arms {
            let way = if a % 2 == 0 { first } else { -first };
            // Out at the elbow, then up, never above the trunk's head.
            let elbow = self.foot - (self.tall as f64 * (0.34 + 0.24 * pick(10 + a))) as i64;
            let out = self.half + 2 + arm_half + (a / 2) * (2 * arm_half + 3);
            let col = self.col + way * (out + 1);
            let high = (self.tall as f64 * (0.24 + 0.2 * pick(20 + a))) as i64;
            let head = (elbow - high).max(top + 1);
            self.stem(ctx, cells, col, arm_half, head, elbow);
            // The elbow: a bend under it, back to the trunk.
            let lo = (self.col + way * self.half).min(col - way * arm_half);
            let hi = (self.col + way * self.half).max(col - way * arm_half);
            for c in lo..=hi {
                put(ctx, cells, c, elbow - 1, id('_'), self.shade * 0.9);
                put(ctx, cells, c, elbow, id('='), self.shade * 0.7);
                put(ctx, cells, c, elbow + 1, id('\''), self.shade * 0.7);
            }
            put(
                ctx,
                cells,
                col + way * arm_half,
                elbow,
                id(if way > 0 { '/' } else { '\\' }),
                self.shade,
            );
            details::shelter(ctx, sky, col - arm_half, col + arm_half, head);
        }
        self.stem(ctx, cells, self.col, self.half, top, self.foot);
        details::shelter(ctx, sky, self.col - self.half, self.col + self.half, top);
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "saguaros");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x5A6));
    let air = details::low_sun(ctx, cells);
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    let land = layers::paint(ctx, cells, &[BUTTES, RISE]);
    details::lay(ctx, &mut sky, &land);

    // The far ones, all along the rise.
    let cols = i64::from(ctx.cols);
    let mut c = (pick(1) * 9.0) as i64;
    let mut i = 0;
    while c < cols {
        i += 1;
        let shape = FAR_ONES[(pick(100 + i) * 3.0) as usize % 3];
        let row = layers::row_at(ctx, RISE.top(ctx, co.nx(c as u32)))
            + (pick(200 + i) * 4.0 * ctx.row_scale()) as i64;
        if details::clear_of_group(ctx, c, 3) {
            layers::stamp(ctx, cells, shape, c, row, 0.52);
            details::shelter(ctx, &mut sky, c - 2, c + 2, row - shape.len() as i64 + 1);
        }
        c += 7 + (pick(300 + i) * 15.0) as i64;
    }

    // The giants: a few in the middle distance, then the biggest, standing
    // on the near ground, never in front of the group.
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let giant = |off: f64, tall: f64, half: f64, drop: f64, shade: f64, k: i64| Giant {
        col: co.col_of(co.w * (0.5 + side * off)),
        foot: layers::row_at(ctx, ctx.horizon) + ctx.scaled(drop),
        tall: ctx.sized(tall).max(6),
        half: ((ctx.sized(half) as f64 * wide) as i64).max(1),
        shade,
        seed: hash_label(seed, "giant") ^ k as u64,
    };
    let mut middle = vec![
        giant(-0.08 - 0.05 * pick(2), 16.0, 0.6, 5.0, 0.56, 1),
        giant(0.1 + 0.05 * pick(3), 20.0, 0.7, 6.0, 0.58, 2),
        giant(-0.42 - 0.03 * pick(4), 18.0, 0.6, 5.0, 0.56, 3),
    ];
    if ctx.aspect >= 1.0 {
        middle.push(giant(0.22 + 0.04 * pick(5), 14.0, 0.5, 4.0, 0.54, 4));
    }
    let clear = |g: &Giant| details::clear_of_group(ctx, g.col, 5 * g.half + 7);
    for g in middle.iter().filter(|g| clear(g)) {
        g.paint(ctx, cells, &mut sky);
    }
    let land = layers::paint(ctx, cells, &[NEAR]);
    details::lay(ctx, &mut sky, &land);
    let near = [
        giant(
            0.36 + 0.05 * pick(6),
            40.0 + 8.0 * pick(7),
            2.4,
            17.0,
            0.82,
            5,
        ),
        giant(
            -0.3 - 0.06 * pick(8),
            32.0 + 6.0 * pick(9),
            1.6,
            15.0,
            0.76,
            6,
        ),
    ];
    for g in near.iter().filter(|g| clear(g)) {
        g.paint(ctx, cells, &mut sky);
    }
    // Prickly pears, barrels and brush on the near ground.
    for i in 0..12 {
        let c = (pick(400 + i) * cols as f64) as i64;
        let top = NEAR.top(ctx, co.nx(c as u32));
        let row = layers::row_at(ctx, top + 0.015 + (0.95 - top) * pick(420 + i));
        let shape = [PEAR, BARREL, BRUSH][(pick(440 + i) * 3.0) as usize % 3];
        let under = near.iter().any(|g| (g.col - c).abs() < g.half + 6);
        if details::clear_of_group(ctx, c, 9) && !under {
            details::stamp_solid(ctx, cells, shape, c, row, 0.6);
        }
    }
    details::aloft(ctx, sky, &air)
}
