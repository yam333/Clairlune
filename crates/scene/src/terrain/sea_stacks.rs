//! Sea arches: a cliff running out into the sea, a great arch worn through
//! its end, and stacks left standing beyond it, surf round their feet and
//! gulls about. The focal group stands on a rock ledge above the water.

use super::layers::{self, put};
use super::{Ctx, details, family_glyph};
use crate::glyphs::{EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{clamp01, smoothstep};
use crate::noise::{fbm1, fbm2};
use crate::recipe::TimeOfDay;

/// Where the sea starts, above the horizon (the platform line).
const SEA: f64 = 0.07;
/// Rock in shadow, light to heavy, and in the light.
const SHADED: [u8; 6] = [id(':'), id(';'), id('='), id('x'), id('%'), id('#')];

/// Where the sea starts (normalised y).
pub(crate) fn sea_top(ctx: &Ctx) -> f64 {
    ctx.horizon - SEA
}

/// A mass of rock in the sea: its columns, its height in rows at a place
/// across it (0..1), and the hole through it, if any (its middle and half
/// width across, and its height).
struct Rock<'a> {
    c0: i64,
    c1: i64,
    foot: i64,
    tall: f64,
    top: &'a dyn Fn(f64) -> f64,
    hole: Option<(f64, f64, f64)>,
    shade: f64,
    seed: u64,
    /// Light from the left.
    left: bool,
}

impl Rock<'_> {
    fn paint(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64]) {
        let n = (self.c1 - self.c0).max(1) as f64;
        // The top, rough, and the underside of the arch, per column.
        let rough = |c: i64| (fbm1(self.seed, c as f64 * 0.11, 3) - 0.5) * self.tall * 0.22;
        let high = |c: i64| {
            let u = (c - self.c0) as f64 / n;
            (((self.top)(u) * self.tall + rough(c)).round() as i64).max(0)
        };
        let under = |c: i64| -> i64 {
            let Some((mid, half, up)) = self.hole else {
                return 0;
            };
            let u = ((c - self.c0) as f64 / n - mid) / half;
            let ragged = (fbm1(self.seed ^ 5, c as f64 * 0.2, 2) - 0.5) * 2.5;
            let open = (1.0 - u * u).max(0.0).sqrt() * up * self.tall;
            if u.abs() >= 1.0 {
                0
            } else {
                (open + ragged).round().max(0.0) as i64
            }
        };
        for c in self.c0..=self.c1 {
            let (h, gap) = (high(c), under(c));
            if h == 0 || gap >= h {
                continue;
            }
            let u = (c - self.c0) as f64 / n;
            for k in gap..=h {
                let row = self.foot - k;
                let g = fbm2(self.seed, c as f64 * 0.09, row as f64 * 0.34, 3);
                // The face turned from the light, and the roof of the arch.
                let away = if self.left { u } else { 1.0 - u };
                let roof = self.hole.is_some() && gap > 0 && k < gap + 3;
                let dark = clamp01(
                    (g - 0.5) * 1.9
                        + 0.08
                        + 0.62 * smoothstep(0.25, 0.9, away)
                        + if roof { 0.5 } else { 0.0 },
                );
                let edge = |d: i64| {
                    let (a, b) = (high(c + d), under(c + d));
                    let out = c + d < self.c0 || c + d > self.c1;
                    out || k > a || (b > 0 && k < b)
                };
                let (glyph, s) = if k == h {
                    let slope = high(c + 1) - high(c - 1);
                    let g = match slope {
                        s if s > 1 => '/',
                        s if s < -1 => '\\',
                        _ => '_',
                    };
                    (id(g), self.shade + 0.2)
                } else if gap > 0 && k == gap {
                    (id('-'), self.shade + 0.1)
                } else if edge(-1) || edge(1) {
                    (id('|'), self.shade + 0.12)
                } else if dark < 0.34 {
                    // Beds of rock across the lit face.
                    if row.rem_euclid(4) == 0 && g > 0.44 {
                        (id('_'), self.shade * 0.75)
                    } else if unit_from_hash(hash3(self.seed, c, row)) < 0.05 {
                        (id('\''), self.shade * 0.75)
                    } else {
                        (EMPTY, 0.0)
                    }
                } else {
                    let d = (dark - 0.34) / 0.66;
                    let (c, r) = (c.max(0) as u32, row.max(0) as u32);
                    (
                        family_glyph(&SHADED, d, 0.0, self.seed, c, r),
                        self.shade * (0.8 + 0.2 * d),
                    )
                };
                put(ctx, cells, c, row, glyph, s);
            }
            details::shelter(ctx, sky, c, c, self.foot - h);
            // Surf at its foot, and its dark on the water.
            if gap == 0 {
                let k = hash3(self.seed ^ 7, c, 0);
                let g = [id('~'), id('*'), id('.'), id('=')][(k % 4) as usize];
                put(ctx, cells, c, self.foot, g, 0.7);
                for d in 1..=(h / 2) {
                    let fade = 1.0 - d as f64 / (h / 2 + 1) as f64;
                    if unit_from_hash(hash3(self.seed ^ 8, c, d)) < 0.55 * fade {
                        put(ctx, cells, c, self.foot + d, id('-'), 0.42 * fade + 0.08);
                    }
                }
            }
        }
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "sea_stacks");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x5EA));
    let sea = sea_top(ctx);
    let first = layers::row_at(ctx, sea).max(0);
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    // The sun or the moon, low over the water.
    let air = details::low_sun(ctx, cells);

    details::swells(ctx, cells, hash_label(seed, "waves"), first);
    details::lay(ctx, &mut sky, &vec![sea; ctx.cols as usize]);

    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let left = pick(1) < 0.5;
    let tall = ctx.aspect < 1.0;
    let mut place = |a: f64,
                     b: f64,
                     down: f64,
                     high: f64,
                     top: &dyn Fn(f64) -> f64,
                     hole: Option<(f64, f64, f64)>,
                     shade: f64,
                     k: u64| {
        let (a, b) = (at(a), at(b));
        let flip = a > b;
        let shape = |u: f64| top(if flip { 1.0 - u } else { u });
        Rock {
            c0: a.min(b),
            c1: a.max(b),
            foot: first + ctx.scaled(down),
            tall: ctx.sized(high) as f64,
            top: &shape,
            hole: hole.map(|(m, w, h)| (if flip { 1.0 - m } else { m }, w, h)),
            shade,
            seed: seed ^ k,
            left,
        }
        .paint(ctx, cells, &mut sky);
    };
    // A far headland, stacks, then the arch and the cliff it belongs to.
    let low = |u: f64| 1.0 - 0.8 * smoothstep(0.3, 1.0, u);
    place(-0.52, -0.3, 0.0, 9.0 + 4.0 * pick(2), &low, None, 0.3, 11);
    let needle = |u: f64| {
        (1.0 - (2.0 * u - 1.0).abs() * 0.55) * smoothstep(0.0, 0.12, u.min(1.0 - u) + 0.05)
    };
    for i in 0..3 {
        let off = -0.2 + 0.11 * i as f64 + 0.05 * pick(10 + i);
        let high = 11.0 + 11.0 * pick(20 + i);
        let w = if tall { 0.05 } else { 0.022 } + 0.012 * pick(30 + i);
        let down = 1.0 + 1.5 * i as f64;
        place(
            off - w,
            off + w,
            down,
            high,
            &needle,
            None,
            0.44,
            20 + i as u64,
        );
    }
    let (from, to) = if tall {
        (0.02, 0.56)
    } else {
        (0.14 + 0.03 * pick(3), 0.56)
    };
    // The cliff's edge drops to the sea beyond the arch; flat on top.
    let cliff = |u: f64| 0.8 * smoothstep(-0.03, 0.05, u) + 0.2 * smoothstep(0.3, 1.0, u);
    let high = 31.0 + 6.0 * pick(4);
    let hole = Some((0.32 + 0.04 * pick(5), 0.17, 0.58));
    place(from, to, 5.0, high, &cliff, hole, 0.56, 40);

    // Gulls by day.
    if TimeOfDay::LIGHT.contains(&ctx.tod) {
        for i in 0..6 {
            let (c, y) = (at(-0.3 + 0.7 * pick(50 + i)), 0.1 + 0.3 * pick(60 + i));
            let row = layers::row_at(ctx, y);
            if details::clear_of_group(ctx, c, 3) && details::empty(ctx, cells, c, row) {
                put(ctx, cells, c, row, id('v'), 0.56);
            }
        }
    }
    details::aloft(ctx, sky, &air)
}
