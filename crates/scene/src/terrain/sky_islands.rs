//! Sky islands: green tops and hanging rock adrift at every height, trees
//! and a cottage on them, a rope bridge from one to another, water falling
//! off their edges into the sea of cloud below. The focal group has an
//! island of its own.

use super::layers::{self, Layer, put};
use super::strokes::{line, rope};
use super::{Ctx, details, family_glyph, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{clamp01, pow};
use crate::noise::{fbm1, fbm2};

const CLOUD: [u8; 4] = [id('.'), id('-'), id('~'), id('=')];

const FAR_CLOUDS: Layer = Layer {
    family: &CLOUD,
    hatch: None,
    base: 0.13,
    amp: 0.04,
    freq: 2.2,
    ridged: false,
    plateau: None,
    fill: (7.0, 36.0),
    threshold: 0.6,
    shade: 0.3,
    outline: Some(0.36),
    snow: None,
    label: "isles_far_clouds",
};
const CLOUDS: Layer = Layer {
    family: &CLOUD,
    hatch: None,
    base: 0.25,
    amp: 0.05,
    freq: 1.7,
    ridged: false,
    plateau: None,
    fill: (6.0, 34.0),
    threshold: 0.54,
    shade: 0.5,
    outline: Some(0.62),
    snow: None,
    label: "isles_clouds",
};

const ROUND: &[&str] = &[" &&& ", "&%&%&", "&&%&&", " '|' ", "  |  "];
const TALL: &[&str] = &["  ^  ", " /|\\ ", " /|\\ ", "//|\\\\", "  |  "];
const BUSH: &[&str] = &["&%&"];
const COTTAGE: &[&str] = &[
    "      _   ",
    "  ___| |_ ",
    " /::::::\\ ",
    "/::::::::\\",
    "|# _  _ #|",
    "|#|_||o|#|",
];

/// One island: its middle column, top row and half width in cells.
#[derive(Clone, Copy)]
struct Isle {
    col: i64,
    row: i64,
    half: i64,
    shade: f64,
    seed: u64,
}

impl Isle {
    /// The ground's row at a column: gently uneven.
    fn ground(&self, c: i64) -> i64 {
        let u = (c - self.col) as f64 / self.half.max(1) as f64;
        let bump = 2.4 * (fbm1(self.seed, u * 2.2 + 7.0, 2) - 0.5) + 1.2 * u * u;
        self.row + (bump * (self.half as f64 / 16.0).min(1.3)).round() as i64
    }

    fn paint(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64]) {
        let cell = f64::from(ctx.co.g.cell_w) / f64::from(ctx.co.g.cell_h);
        let deep = (self.half as f64 * 1.15 * cell).max(2.0);
        for c in self.col - self.half..=self.col + self.half {
            let u = (c - self.col) as f64 / (self.half as f64 + 0.5);
            let g = self.ground(c);
            // The rock hangs deepest near the middle, in ragged points.
            let hang = pow(1.0 - u.abs(), 0.75);
            let rough = 0.55 + 0.9 * fbm1(self.seed ^ 5, c as f64 * 0.23, 3);
            let depth = (deep * hang * rough).round().max(1.0) as i64;
            for d in 0..=depth {
                let t = d as f64 / depth as f64;
                let (glyph, s) = match d {
                    0 => {
                        let k = hash3(self.seed, c, 1) % 5;
                        (if k == 0 { id('\'') } else { id('"') }, self.shade + 0.26)
                    }
                    1 if depth > 2 => (id(';'), self.shade + 0.1),
                    _ => {
                        let n = fbm2(self.seed, c as f64 * 0.24, d as f64 * 0.34, 3);
                        // The side away from the light is heavier.
                        let density = clamp01((n - 0.5) * 2.0 + 0.3 + 0.3 * u);
                        let g = if density < 0.2 {
                            EMPTY
                        } else {
                            family_glyph(
                                &glyphs::NEAR,
                                density,
                                0.1,
                                self.seed,
                                c.max(0) as u32,
                                d as u32,
                            )
                        };
                        (g, self.shade * (1.0 - 0.35 * t))
                    }
                };
                put(ctx, cells, c, g + d, glyph, s);
            }
            // A root or a point hanging off it.
            if hash3(self.seed, c, 2).is_multiple_of(4) {
                put(ctx, cells, c, g + depth + 1, id('\''), self.shade * 0.7);
            }
            details::shelter(ctx, sky, c, c, g);
        }
    }

    /// A tree, a house: bottom-centre on the ground at `c`.
    fn plant(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], shape: &[&str], c: i64) -> i64 {
        let row = self.ground(c) - 1;
        let half = details::width(shape) / 2;
        details::stamp_solid(ctx, cells, shape, c, row, self.shade + 0.16);
        details::shelter(ctx, sky, c - half, c + half, row - shape.len() as i64 + 1);
        row
    }

    /// Water off the edge at column `c`, thinning as it falls.
    fn falls(&self, ctx: &Ctx, cells: &mut [Cell], c: i64, wide: i64, tall: i64) {
        let top = self.ground(c) + 1;
        for r in top..top + tall {
            let t = (r - top) as f64 / tall as f64;
            let spread = wide + (2.0 * t) as i64;
            for x in c..c + spread {
                let k = hash3(self.seed ^ 77, x, r);
                let u = unit_from_hash(k);
                if u < 0.1 + 0.75 * t * t {
                    continue;
                }
                let glyph = match t {
                    t if t < 0.5 => {
                        if u > 0.6 {
                            id('|')
                        } else {
                            id('!')
                        }
                    }
                    t if t < 0.8 => id(':'),
                    _ => id('.'),
                };
                put(ctx, cells, x, r, glyph, self.shade + 0.34 * (1.0 - t));
            }
        }
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "sky_islands");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x151E));
    let mut sky = layers::paint(ctx, cells, &[FAR_CLOUDS]);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let isle = |i: i64, off: f64, y: f64, half: f64, shade: f64| Isle {
        col: co.col_of(co.w * (0.5 + side * off)),
        row: layers::row_at(ctx, y),
        half: ((ctx.sized(half) as f64) * wide).round().max(4.0) as i64,
        shade,
        seed: hash3(seed, i, 0xA17),
    };
    let tall = ctx.aspect < 1.0;
    let fit = if tall { 0.8 } else { 1.0 };

    // Small ones far off, fainter the further they are.
    for i in 0..5 {
        let off = -0.46 + 0.92 * (i as f64 + 0.8 * pick(10 + i)) / 5.0;
        let far = isle(
            i,
            off,
            0.09 + 0.2 * pick(20 + i),
            1.6 + 2.2 * pick(30 + i),
            0.2,
        );
        // Nothing small straight above the group's own space.
        if details::clear_of_group(ctx, far.col, far.half) {
            far.paint(ctx, cells, &mut sky);
            if i % 2 == 0 {
                far.plant(ctx, cells, &mut sky, BUSH, far.col);
            }
        }
    }

    // The three that matter: the great one with the cottage, its neighbour
    // across the bridge, and one high on the group's side.
    let great = isle(
        50,
        0.2 + 0.03 * pick(1),
        ctx.horizon - 0.13 - 0.04 * pick(2),
        15.0 * fit,
        0.46,
    );
    let next = isle(
        51,
        0.43,
        ctx.horizon - 0.22 - 0.05 * pick(3),
        7.5 * fit,
        0.42,
    );
    let high = isle(
        52,
        -0.34 - 0.05 * pick(4),
        0.24 + 0.06 * pick(5),
        9.5 * fit,
        0.36,
    );
    for (i, isle) in [&high, &next, &great].into_iter().enumerate() {
        let edge = if i == 0 {
            -1
        } else {
            side as i64 * if i == 1 { 1 } else { -1 }
        };
        let c = isle.col + edge * (isle.half * 7 / 10);
        isle.paint(ctx, cells, &mut sky);
        let long = ctx.scaled(if i == 2 { 34.0 } else { 26.0 }).max(6);
        isle.falls(ctx, cells, c, (isle.half / 9).max(1), long);
        // Trees along the top, leaving the great one's middle to the cottage.
        let mut x = isle.col - isle.half * 8 / 10;
        let mut n = 0;
        while x < isle.col + isle.half * 8 / 10 {
            n += 1;
            let k = hash3(isle.seed, n, 4);
            let clear = i != 2 || (x - isle.col).abs() > 9;
            if clear && unit_from_hash(k) < 0.72 && (x - c).abs() > 2 {
                let shape = [ROUND, TALL, BUSH][(k >> 40) as usize % 3];
                isle.plant(ctx, cells, &mut sky, shape, x);
            }
            x += 5 + (k >> 20) as i64 % 4;
        }
    }
    let row = great.plant(ctx, cells, &mut sky, COTTAGE, great.col);
    if lamps_lit(ctx.tod) {
        details::light_up(ctx, cells, COTTAGE, (great.col, row), "#", 0.98);
    }
    // Smoke from its chimney.
    for i in 0..ctx.scaled(7.0) {
        let c = great.col + 1 + (2.0 * fbm1(seed ^ 8, i as f64 * 0.4, 2)) as i64 + i / 3;
        put(
            ctx,
            cells,
            c,
            row - 6 - i,
            id(if i < 3 { '~' } else { '\'' }),
            0.42 - 0.04 * i as f64,
        );
    }

    // The bridge: planks on two ropes, sagging in the middle.
    let s = side as i64;
    let a = (
        great.col + s * great.half,
        great.ground(great.col + s * great.half),
    );
    let b = (
        next.col - s * next.half,
        next.ground(next.col - s * next.half),
    );
    if (b.0 - a.0) * s > 3 {
        let sag = ((b.0 - a.0).abs() as f64 * 0.13).clamp(1.0, 5.0);
        rope(a, b, sag, |c, r, i| {
            put(ctx, cells, c, r, id('='), 0.7);
            if i % 3 == 0 {
                put(ctx, cells, c, r - 1, id('|'), 0.5);
            }
            put(ctx, cells, c, r - 2, id('-'), 0.56);
            details::shelter(ctx, &mut sky, c, c, r - 2);
        });
        for end in [a, b] {
            line(ctx, cells, (end.0, end.1 - 3), end, 0.66);
        }
    }

    // The sea of cloud goes over the feet of the falls.
    let low = layers::paint(ctx, cells, &[CLOUDS]);
    for (s, l) in sky.iter_mut().zip(low) {
        *s = s.min(l);
    }
    sky
}
