//! Shipwreck: an old sailing ship aground on a beach, leaning in the sand
//! with her masts broken and her ribs showing, the sea behind. The focal
//! group stands on a spit of sand.

use super::layers::{self, put};
use super::strokes::{line, rope};
use super::{Ctx, details, family_glyph};
use crate::glyphs::{EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{TAU, clamp01, sin, smoothstep};
use crate::noise::{fbm1, fbm2};
use crate::recipe::TimeOfDay;

/// Where the sea starts, above the horizon (the platform line).
pub(crate) const SEA: f64 = 0.1;
const SAND: [u8; 4] = [id('.'), id(','), id('\''), id(':')];
const TIMBER: [u8; 5] = [id('-'), id('='), id('x'), id('%'), id('#')];

/// Where the sand starts at a column (normalised y).
fn strand(ctx: &Ctx, seed: u64, nx: f64) -> f64 {
    ctx.horizon - 0.028 + 0.045 * (fbm1(seed, nx * ctx.aspect * 1.6, 3) - 0.5)
}

/// A soft bump round 0, `w` wide to either side.
fn bump(x: f64, w: f64) -> f64 {
    let d = (1.0 - (x / w) * (x / w)).max(0.0);
    d * d
}

/// The ship's own frame: her middle at the waterline, `half` her half length
/// in pixels, leaning and bow up by `turn` (bow to the right when `bow` is
/// 1).
struct Hull {
    cx: f64,
    cy: f64,
    half: f64,
    turn: f64,
    bow: f64,
    seed: u64,
}

impl Hull {
    /// A place on her (along -1 stern to 1 bow, up in half lengths), as a
    /// column and row.
    fn cell(&self, ctx: &Ctx, u: f64, v: f64) -> (i64, i64) {
        let (c, s) = (sin(self.turn + TAU / 4.0), sin(self.turn));
        let (x, y) = (u * c - v * s, u * s + v * c);
        let col = ctx.co.col_of(self.cx + x * self.half * self.bow);
        let row = layers::row_at(ctx, (self.cy - y * self.half) / ctx.co.h);
        (col, row)
    }

    /// The other way round.
    fn place(&self, ctx: &Ctx, col: i64, row: i64) -> (f64, f64) {
        let g = &ctx.co.g;
        let px = f64::from(g.origin_x) + (col as f64 + 0.5) * f64::from(g.cell_w);
        let py = f64::from(g.origin_y) + (row as f64 + 0.5) * f64::from(g.cell_h);
        let (x, y) = (
            (px - self.cx) / self.half * self.bow,
            (self.cy - py) / self.half,
        );
        let (c, s) = (sin(self.turn + TAU / 4.0), sin(self.turn));
        (x * c + y * s, y * c - x * s)
    }

    /// Her rail and her keel at a place along her.
    fn sheer(u: f64) -> f64 {
        let castle = 0.17 * smoothstep(-0.5, -0.54, u) + 0.07 * smoothstep(0.62, 0.66, u);
        0.23 + 0.13 * u * u + castle
    }

    fn keel(u: f64) -> f64 {
        // Round at the bow, upright at the stern.
        let bow = ((u - 0.4) / 0.6).max(0.0);
        -0.2 + 0.58 * bow * bow + 0.1 * smoothstep(-0.8, -1.0, u)
    }

    fn paint(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], seed: u64) {
        let (c0, c1) = {
            let reach = (self.half * 1.15 / f64::from(ctx.co.g.cell_w)) as i64;
            let mid = ctx.co.col_of(self.cx);
            (mid - reach, mid + reach)
        };
        let row_h = f64::from(ctx.co.g.cell_h) / self.half;
        for col in c0..=c1 {
            if col < 0 || col >= i64::from(ctx.cols) {
                continue;
            }
            // She has sunk into the sand, drifted up against her.
            let nx = ctx.co.nx(col as u32);
            let (along, _) = self.place(ctx, col, layers::row_at(ctx, self.cy / ctx.co.h));
            let drift =
                0.016 * bump(along - 0.35, 0.6) + 0.012 * (fbm1(seed ^ 4, nx * 16.0, 2) - 0.5);
            let sand = layers::row_at(ctx, self.cy / ctx.co.h + 0.018 - drift);
            let mut highest = None;
            for row in 0..=sand {
                let (u, v) = self.place(ctx, col, row);
                if !(-1.0..=1.0).contains(&u) {
                    continue;
                }
                let (rail, keel) = (Self::sheer(u), Self::keel(u));
                if v > rail || v < keel {
                    continue;
                }
                highest.get_or_insert(row);
                // Where the planks are gone.
                let n = fbm2(self.seed, u * 5.0 + 9.0, v * 6.0, 3);
                let hole = n + 0.16 * bump(u - 0.22, 0.5) > 0.68 && v < rail - 0.07 && u > -0.5;
                let strake = ((rail - v) / 0.062).floor();
                let seam = ((rail - v) / 0.062).fract() < row_h / 0.062;
                let rib = ((u * 15.0).fract() + 1.0).fract() < 0.2;
                let (g, s) = if v > rail - row_h {
                    (id('='), 0.84)
                } else if v < keel + row_h && u > 0.4 {
                    (id('/'), 0.8)
                } else if u > 0.975 || u < -0.975 {
                    (id('|'), 0.74)
                } else if hole {
                    // Her ribs, and the dark inside.
                    if rib { (id('|'), 0.7) } else { (EMPTY, 0.0) }
                } else if u < -0.56 && (2.0..=3.0).contains(&strake) {
                    // The cabin's windows.
                    let w = ((u + 0.98) * 9.0).fract();
                    if (0.25..0.7).contains(&w) {
                        (id('#'), 0.3)
                    } else {
                        (id('|'), 0.62)
                    }
                } else if strake == 2.0 && u > -0.5 && ((u * 5.5).fract() + 1.0).fract() < 0.16 {
                    (id('O'), 0.74)
                } else if seam {
                    let g = if unit_from_hash(hash3(seed, (u * 30.0) as i64, strake as i64)) < 0.12
                    {
                        id('.')
                    } else {
                        id('-')
                    };
                    (g, 0.66)
                } else {
                    // Darker under the curve of her side.
                    let d = clamp01(0.16 + 1.5 * (0.08 - v) + 1.1 * (n - 0.5));
                    let g = family_glyph(&TIMBER, d, 0.0, seed, col as u32, row as u32);
                    (g, 0.3 + 0.24 * d)
                };
                details::put_bright(ctx, cells, col, row, g, s);
            }
            if let Some(h) = highest {
                details::shelter(ctx, sky, col, col, h);
                // Sand against her, and her shadow on it.
                for (d, g) in [(0, '.'), (1, ':'), (2, '-'), (3, '.')] {
                    if d == 0 || unit_from_hash(hash3(seed ^ 6, col, d)) < 0.8 - 0.17 * d as f64 {
                        put(ctx, cells, col, sand + d, id(g), 0.5);
                    }
                }
            }
        }
    }

    /// A mast from the deck: what is left of it, leaning a little of its own,
    /// with its yard and what hangs from it.
    fn mast(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], m: &Mast) {
        let foot = (m.at, Self::sheer(m.at) - 0.02);
        let head = (m.at + m.lean * m.high, foot.1 + m.high);
        let along = |t: f64| (foot.0 + (head.0 - foot.0) * t, foot.1 + m.high * t);
        let (a, b) = (
            self.cell(ctx, foot.0, foot.1),
            self.cell(ctx, head.0, head.1),
        );
        // Shrouds down to the rail either side.
        for d in [-0.16, 0.13] {
            let t = along(0.92);
            let (p, q) = (
                self.cell(ctx, t.0, t.1),
                self.cell(ctx, m.at + d, Self::sheer(m.at + d)),
            );
            line(ctx, cells, p, q, 0.36);
        }
        for d in [0, 1] {
            line(ctx, cells, (a.0 + d, a.1), (b.0 + d, b.1), 0.8);
        }
        if m.broken {
            // Splinters where it snapped.
            put(ctx, cells, b.0, b.1 - 1, id('/'), 0.76);
            put(ctx, cells, b.0 + 1, b.1 - 1, id('\''), 0.7);
        } else {
            put(ctx, cells, b.0, b.1 - 1, id('|'), 0.7);
        }
        let mut top = b.1 - 1;
        for &(t, half, sail) in m.yards {
            let p = along(t);
            let tip = 0.12 * if t > 0.7 { 1.0 } else { -1.0 };
            let (l, r) = (
                self.cell(ctx, p.0 - half, p.1 - half * tip),
                self.cell(ctx, p.0 + half, p.1 + half * tip),
            );
            // Rags of a sail under it.
            if sail > 0.0 {
                let (l, r) = if l.0 < r.0 { (l, r) } else { (r, l) };
                let n = (r.0 - l.0).max(1);
                let long = sail * self.half / f64::from(ctx.co.g.cell_h);
                for c in l.0 + 1..r.0 {
                    let x = (c - l.0) as f64 / n as f64;
                    let y = l.1 as f64 + (r.1 - l.1) as f64 * x;
                    let torn = 0.2 + 1.1 * fbm1(self.seed ^ 11, x * 7.0 + t * 30.0, 3);
                    let end = (long * torn * (1.0 - 0.3 * x)) as i64;
                    for d in 1..=end {
                        let (row, k) = (
                            y as i64 + d,
                            fbm2(self.seed ^ 13, x * 9.0, d as f64 * 0.4, 2),
                        );
                        let (g, s) = match k {
                            _ if d == end => (id(if c % 2 == 0 { '\'' } else { '-' }), 0.5),
                            k if k > 0.72 => continue,
                            k if k > 0.56 => (id('|'), 0.34),
                            _ if c % 9 == 0 => (id(':'), 0.4),
                            _ => (EMPTY, 0.0),
                        };
                        put(ctx, cells, c, row, g, s);
                    }
                }
            }
            line(ctx, cells, l, r, 0.72);
            top = top.min(l.1).min(r.1);
            details::shelter(ctx, sky, l.0.min(r.0), l.0.max(r.0), l.1.min(r.1));
        }
        details::shelter(ctx, sky, a.0.min(b.0), a.0.max(b.0) + 1, top);
    }
}

struct Mast {
    at: f64,
    high: f64,
    lean: f64,
    broken: bool,
    /// Its yards: how far up, their half length, how long a sail hangs there.
    yards: &'static [(f64, f64, f64)],
}

const BARREL: &[&str] = &[" ___ ", "|===|", "|===|"];
const CHEST: &[&str] = &[" ._____. ", " |__o__| ", " |_____| "];
const ANCHOR: &[&str] = &["   o   ", "  -|-  ", "   |   ", "\\  |  /", " \\_|_/ "];

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "shipwreck");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x5A1));
    let sea = ctx.horizon - SEA;
    let first = layers::row_at(ctx, sea).max(0);
    let mut sky = vec![f64::INFINITY; ctx.cols as usize];
    let air = details::low_sun(ctx, cells);
    details::swells(ctx, cells, hash_label(seed, "waves"), first);
    details::lay(ctx, &mut sky, &vec![sea; ctx.cols as usize]);

    // The beach, wet where the waves run up it.
    let sand = hash_label(seed, "sand");
    for col in 0..ctx.cols {
        let nx = co.nx(col);
        let from = layers::row_at(ctx, strand(ctx, sand, nx));
        for row in from.max(0)..i64::from(ctx.rows) {
            let d = row - from;
            let k = unit_from_hash(hash3(sand, i64::from(col), row));
            // (Ripples the wind left.)
            let n = fbm2(sand ^ 2, nx * ctx.aspect * 7.0, co.ny(row as u32) * 34.0, 3);
            let (g, s) = match d {
                0 => (id(if k < 0.5 { '~' } else { '-' }), 0.72),
                1 if k < 0.5 => (id('~'), 0.5),
                1..=3 => (if k < 0.14 { id('.') } else { EMPTY }, 0.4),
                _ if n > 0.6 => {
                    let d = (n - 0.6) * 3.0;
                    (family_glyph(&SAND, d, 0.0, sand, col, row as u32), 0.42)
                }
                _ if k < 0.012 => (id('.'), 0.5),
                _ => (EMPTY, 0.0),
            };
            put(ctx, cells, i64::from(col), row, g, s);
        }
    }

    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let tall = ctx.aspect < 1.0;
    let off = if tall { 0.16 } else { 0.25 + 0.02 * pick(1) };
    let bow = if pick(2) < 0.5 { 1.0 } else { -1.0 };
    let ship = Hull {
        cx: co.w * (0.5 + side * off),
        cy: co.h * (ctx.horizon + 0.02),
        half: (ctx.unit * 0.36).min(co.w * 0.31),
        turn: 0.1 + 0.05 * pick(3),
        bow,
        seed: hash_label(seed, "hull"),
    };
    let masts = [
        Mast {
            at: -0.62,
            high: 0.5 + 0.1 * pick(4),
            lean: -0.12,
            broken: false,
            yards: &[(0.74, 0.15, 0.0)],
        },
        Mast {
            at: -0.1,
            high: 0.86 + 0.08 * pick(5),
            lean: -0.06,
            broken: false,
            yards: &[(0.56, 0.31, 0.22), (0.86, 0.2, 0.1)],
        },
        Mast {
            at: 0.44,
            high: 0.34 + 0.14 * pick(6),
            lean: 0.1,
            broken: true,
            yards: &[],
        },
    ];
    for m in &masts {
        ship.mast(ctx, cells, &mut sky, m);
    }
    // Her bowsprit, and a rope still hanging from it to the mast.
    let (a, b) = (
        ship.cell(ctx, 0.93, Hull::sheer(0.93)),
        ship.cell(ctx, 1.32, 0.5),
    );
    line(ctx, cells, a, b, 0.76);
    let m = &masts[2];
    let t = ship.cell(
        ctx,
        m.at + m.lean * m.high,
        Hull::sheer(m.at) + m.high * 0.94,
    );
    rope(t, b, 2.5 * ctx.row_scale(), |c, r, _| {
        put(ctx, cells, c, r, id('.'), 0.5);
    });
    details::shelter(ctx, &mut sky, a.0.min(b.0), a.0.max(b.0), a.1.min(b.1));
    ship.paint(ctx, cells, &mut sky, hash_label(seed, "timber"));

    // What has washed out of her.
    let low = layers::row_at(ctx, ctx.horizon + 0.1);
    let things: [(&[&str], f64); 4] =
        [(BARREL, -0.33), (CHEST, 0.12), (ANCHOR, 0.4), (BARREL, 0.3)];
    for (i, (shape, off)) in things.into_iter().enumerate() {
        let i = i as i64;
        let c = at(off + 0.05 * (pick(20 + i) - 0.5));
        let row = low + ctx.scaled(1.0 + 7.0 * pick(30 + i));
        if details::clear_of_group(ctx, c, 9) && pick(40 + i) < 0.85 {
            details::stamp_solid(ctx, cells, shape, c, row, 0.58);
        }
    }
    for i in 0..(5.0 * ctx.aspect) as i64 {
        let c = (pick(50 + i) * f64::from(ctx.cols)) as i64;
        let row = low + ctx.scaled(20.0 * pick(60 + i));
        if details::clear_of_group(ctx, c, 11) {
            let n = 5 + (6.0 * pick(70 + i)) as i64;
            for d in 0..n {
                put(ctx, cells, c + d, row - i64::from(d * 2 > n), id('='), 0.86);
            }
        }
    }
    if TimeOfDay::LIGHT.contains(&ctx.tod) {
        for i in 0..7 {
            let (c, y) = (at(-0.3 + 0.75 * pick(80 + i)), 0.1 + 0.34 * pick(90 + i));
            let row = layers::row_at(ctx, y);
            if details::clear_of_group(ctx, c, 3) && details::empty(ctx, cells, c, row) {
                put(ctx, cells, c, row, id('v'), 0.56);
            }
        }
    }
    details::aloft(ctx, sky, &air)
}
