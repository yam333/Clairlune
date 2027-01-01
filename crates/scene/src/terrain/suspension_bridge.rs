//! Suspension bridge: a long bridge running off over a strait to a city on
//! the far shore, two great towers, cables hanging between them, the deck on
//! its hangers. The focal group stands on a rock ledge on the near shore.

use super::layers::{self, Layer, put};
use super::strokes::slope_glyph;
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::lerp;
use crate::recipe::TimeOfDay;

/// Where the sea starts, above the horizon (the platform line).
const SEA: f64 = 0.055;

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.085,
    amp: 0.055,
    freq: 1.3,
    ridged: false,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.52,
    shade: 0.2,
    outline: Some(0.32),
    snow: None,
    label: "bridge_hills",
};

/// Where the sea starts (normalised y).
pub(crate) fn sea_top(ctx: &Ctx) -> f64 {
    ctx.horizon - SEA
}

/// The bridge as it is seen: its columns run to a point `far` as it goes
/// away, its heights (in rows above the water line) shrink with it.
struct Bridge {
    /// The column it runs to, and how far to the side it passes here.
    far: f64,
    out: f64,
    /// Rows of the water line.
    sea: i64,
    /// Deck and tower tops, in rows at the near tower.
    deck: f64,
    top: f64,
    /// How many times farther off the other tower is.
    span: f64,
}

impl Bridge {
    /// How far along the bridge is at a column: 0 at the near tower, 1 at
    /// the other one. `None` past its end.
    fn along(&self, c: f64) -> Option<(f64, f64)> {
        let x = (c - self.far) / self.out;
        if x <= 0.0 {
            return None;
        }
        let z = 1.0 / x;
        Some(((z - 1.0) / (self.span - 1.0), z))
    }

    /// The cable's height there.
    fn cable(&self, s: f64) -> f64 {
        let drop = self.top - self.deck;
        let t = if s < 0.0 {
            1.0 + s / 0.6
        } else if s <= 1.0 {
            let m = 2.0 * s - 1.0;
            0.07 + 0.93 * m * m
        } else {
            1.0 - (s - 1.0) / 0.6
        };
        // (The side spans hang a little too.)
        let t = if (0.0..=1.0).contains(&s) {
            t
        } else {
            t - 0.35 * t * (1.0 - t)
        };
        self.deck + drop * t.max(0.0)
    }
}

/// One of its towers: two legs joined by beams, crossed below the deck.
fn tower(ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], b: &Bridge, z: f64, shade: f64) {
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let c = (b.far + b.out / z).round() as i64;
    let (top, deck) = ((b.top / z).round() as i64, (b.deck / z).round() as i64);
    let half = (b.top * 0.085 * wide / z).round().max(1.0) as i64;
    let leg = (half / 3).max(0);
    let foot = b.sea + (b.top * 0.07 / z).round() as i64;
    let first = b.sea - top;
    let beams = [0.0, 0.26, 0.52].map(|t| first + ((top - deck) as f64 * t).round() as i64);
    for row in first..=foot {
        // Each leg a shaft of stone, lit on one side.
        for x in -half..=half {
            let inner = x.abs() < half - leg;
            let (g, s) = if !inner {
                let edge = x.abs() == half || x.abs() == half - leg;
                let g = match (edge, x < 0) {
                    (true, _) => '|',
                    (_, true) => ':',
                    _ => '#',
                };
                (id(g), shade)
            } else if let Some(k) = beams.iter().position(|&r| row >= r && row <= r + 1) {
                let g = if row == beams[k] { '=' } else { '#' };
                (id(g), if half > 1 { shade } else { 0.0 })
            } else if row > b.sea - deck {
                // The braces under the road.
                let w = (2 * (half - leg)).max(1);
                let r = (row - (b.sea - deck)) * 2;
                let (p, q) = ((x + r).rem_euclid(w), (x - r).rem_euclid(w));
                match (p < 2, q < 2) {
                    (true, true) => (id('x'), shade * 0.8),
                    (true, _) => (id('/'), shade * 0.7),
                    (_, true) => (id('\\'), shade * 0.7),
                    _ => (EMPTY, 0.0),
                }
            } else {
                continue;
            };
            if half == 1 && x == 0 && !beams.contains(&row) {
                continue;
            }
            put(ctx, cells, c + x, row, g, s);
        }
    }
    // The pier it stands on, its light on top.
    for x in -half - 1..=half + 1 {
        put(ctx, cells, c + x, foot + 1, id('='), shade);
    }
    for x in [-half, half] {
        let on = lamps_lit(ctx.tod);
        let (g, s) = if on { ('o', 1.0) } else { ('\'', shade) };
        put(ctx, cells, c + x, first - 1, id(g), s);
    }
    details::shelter(ctx, sky, c - half, c + half, first - 1);
}

/// The far city along the water line, thickest where the bridge comes in.
fn city(ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], seed: u64, sea: i64, middle: i64) {
    let lit = lamps_lit(ctx.tod);
    let cols = i64::from(ctx.cols);
    let mut c = 0;
    let mut i = 0;
    while c < cols {
        i += 1;
        let pick = |k: i64| unit_from_hash(hash3(seed, i, k));
        let w = 3 + (pick(1) * 5.0) as i64;
        let off = (c - middle) as f64 / (cols as f64 * 0.24);
        let near = 1.0 / (1.0 + off * off);
        if pick(2) < 0.18 + 0.8 * near {
            let h = ctx.sized(1.5 + (3.0 + 11.0 * pick(3) * pick(4)) * near);
            for x in 0..w {
                for r in 0..=h {
                    let row = sea - 1 - r;
                    let window = (x + r) % 2 == 1 && r < h && x > 0 && x < w - 1;
                    let on = unit_from_hash(hash3(seed ^ 3, c + x, r)) < 0.5;
                    let (g, s) = if r == h {
                        (id('_'), 0.34)
                    } else if x == 0 || x == w - 1 {
                        (id('|'), 0.28)
                    } else if window && lit && on {
                        (id(':'), 0.86)
                    } else if window {
                        (id('.'), 0.22)
                    } else {
                        (EMPTY, 0.0)
                    };
                    put(ctx, cells, c + x, row, g, s);
                }
            }
            if h > 5 && pick(5) < 0.4 {
                put(ctx, cells, c + w / 2, sea - 2 - h, id('|'), 0.34);
            }
            details::shelter(ctx, sky, c, c + w - 1, sea - 2 - h);
            // Its lights on the water.
            if lit {
                for d in 1..=(2 + h) {
                    if unit_from_hash(hash3(seed ^ 9, c, d)) < 0.6 / (1.0 + d as f64 * 0.25) {
                        put(ctx, cells, c + w / 2 + (d % 2), sea + d, id('\''), 0.6);
                    }
                }
            }
        }
        c += w + (pick(6) * 1.6) as i64;
    }
}

const SHIP: &[&str] = &["     _|_   ", " ___|##|_  ", " \\_______/ "];

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "suspension_bridge");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0xB41));
    let sea = sea_top(ctx);
    let first = layers::row_at(ctx, sea).max(0);
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    let air = details::low_sun(ctx, cells);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.w * (0.5 + side * off) / f64::from(co.g.cell_w);
    let land = layers::paint(ctx, cells, &[HILLS]);
    details::lay(ctx, &mut sky, &land);
    let tall = ctx.aspect < 1.0;
    let far = at(-0.3 - 0.06 * pick(1));
    city(
        ctx,
        cells,
        &mut sky,
        hash_label(seed, "city"),
        first,
        far as i64,
    );
    details::swells(ctx, cells, hash_label(seed, "waves"), first);
    details::lay(ctx, &mut sky, &vec![sea; ctx.cols as usize]);

    let top = ctx
        .sized(if tall { 34.0 } else { 44.0 } + 5.0 * pick(2))
        .min(first - 3)
        .max(6) as f64;
    let b = Bridge {
        far,
        out: at(if tall { 0.3 } else { 0.34 + 0.03 * pick(3) }) - far,
        sea: first,
        deck: top * 0.34,
        top,
        span: 2.35 + 0.35 * pick(4),
    };
    let lit = lamps_lit(ctx.tod);
    // Beyond the other tower the road runs on to the far shore.
    let end = 1.0 + 0.6;
    tower(ctx, cells, &mut sky, &b, b.span, 0.5);
    for c in 0..i64::from(ctx.cols) {
        let Some((s, z)) = b.along(c as f64) else {
            continue;
        };
        if s > end * 1.6 {
            continue;
        }
        let near = (1.0 / z).min(1.3);
        let shade = lerp(0.34, 0.64, near.min(1.0));
        let row = |h: f64| first - (h / z).round() as i64;
        let deck = row(b.deck);
        // The road on its truss.
        let thick = (b.top * 0.05 / z).round().max(0.0) as i64;
        put(ctx, cells, c, deck, id('='), shade);
        for r in 1..=thick {
            let g = if r == thick {
                id('-')
            } else if (c + r).rem_euclid(4) == 0 {
                id('/')
            } else if (c - r).rem_euclid(4) == 0 {
                id('\\')
            } else {
                EMPTY
            };
            put(ctx, cells, c, deck + r, g, shade * 0.8);
        }
        let mut highest = deck;
        if s <= end {
            // The cable, and a hanger every so often along the road.
            let here = row(b.cable(s));
            let Some((s1, z1)) = b.along(c as f64 + 1.0) else {
                continue;
            };
            let next = first as f64 - b.cable(s1) / z1;
            let now = first as f64 - b.cable(s) / z;
            let step = (s / 0.05).floor() != (s1 / 0.05).floor();
            if here < deck {
                if step {
                    for r in here + 1..deck {
                        put(ctx, cells, c, r, id('|'), shade * 0.52);
                    }
                }
                let to = next.round() as i64;
                let (lo, hi) = (here.min(to), here.max(to));
                for r in lo..=hi.max(lo) {
                    if (r == here || r != to) && r < deck {
                        let g = slope_glyph(1.0, next - now);
                        put(ctx, cells, c, r, g, shade + 0.14);
                    }
                }
                highest = here;
            }
            // Lamps along it after dark.
            if step && lit {
                put(ctx, cells, c, deck - 1, id('*'), 0.5 + 0.5 * near.min(1.0));
            }
        }
        details::shelter(ctx, &mut sky, c, c, highest);
    }
    tower(ctx, cells, &mut sky, &b, 1.0, 0.72);

    // A ship on its way under it.
    let c = at(0.08 + 0.1 * pick(5)) as i64;
    if details::clear_of_group(ctx, c, 8) {
        let row = first + ctx.scaled(3.0).max(1);
        details::stamp_solid(ctx, cells, SHIP, c, row, 0.6);
    }
    if TimeOfDay::LIGHT.contains(&ctx.tod) {
        for i in 0..5 {
            let (c, y) = (
                at(-0.3 + 0.6 * pick(50 + i)) as i64,
                0.12 + 0.3 * pick(60 + i),
            );
            let row = layers::row_at(ctx, y);
            if details::clear_of_group(ctx, c, 3) && details::empty(ctx, cells, c, row) {
                put(ctx, cells, c, row, id('v'), 0.5);
            }
        }
    }
    details::aloft(ctx, sky, &air)
}
