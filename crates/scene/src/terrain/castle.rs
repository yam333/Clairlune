//! Castle: a keep and its towers on a hill behind a long battlemented wall,
//! banners out, windows lit toward evening, a road winding down from the
//! gate through the trees. The focal group stands on a grassy bank below.

use super::layers::{self, Layer, put};
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{TAU, lerp, sin, smoothstep};
use crate::noise::fbm1;

const MOOR: [u8; 5] = [id('.'), id(','), id('\''), id(':'), id('"')];

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.16,
    amp: 0.07,
    freq: 1.5,
    ridged: true,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.54,
    shade: 0.22,
    outline: Some(0.36),
    snow: None,
    label: "castle_hills",
};
const FIELD: Layer = Layer {
    family: &MOOR,
    hatch: None,
    base: 0.03,
    amp: 0.02,
    freq: 1.5,
    ridged: false,
    plateau: None,
    fill: (22.0, 26.0),
    threshold: 0.58,
    shade: 0.46,
    outline: Some(0.54),
    snow: None,
    label: "castle_field",
};

const TREES: [&[&str]; 3] = [
    &[" &&& ", "&%&%&", " &%& ", "  |  "],
    &["  ^  ", " /|\\ ", "//|\\\\", "  |  "],
    &[" && ", "&%%&", " || "],
];

/// A tower's measures, in cells: its middle column, half width, the rows its
/// wall spans, and the rows of its pointed roof (0: battlements).
struct Tower {
    col: i64,
    half: i64,
    top: i64,
    foot: i64,
    roof: i64,
    shade: f64,
    banner: bool,
}

struct Painter<'a, 'b> {
    ctx: &'a Ctx<'b>,
    cells: &'a mut [Cell],
    sky: &'a mut [f64],
    seed: u64,
    lit: bool,
}

impl Painter<'_, '_> {
    /// A stretch of stone: joints here and there, heavier on the side away
    /// from the light.
    fn stone(&mut self, c: i64, r: i64, across: f64, shade: f64) {
        let k = hash3(self.seed ^ 0x570, c, r);
        let u = unit_from_hash(k);
        let dark = 0.1 + 0.55 * smoothstep(0.35, 1.0, across);
        let (glyph, s) = if u < dark {
            let heavy = [id(':'), id(';'), id('='), id('x')];
            (heavy[(k >> 40) as usize % 4], shade * 0.8)
        } else if r.rem_euclid(3) == 0 && (c + r).rem_euclid(5) < 2 {
            (id('_'), shade * 0.6)
        } else {
            (EMPTY, 0.0)
        };
        put(self.ctx, self.cells, c, r, glyph, s);
    }

    /// Battlements over `c0..=c1`, their feet on `row`.
    fn battlements(&mut self, c0: i64, c1: i64, row: i64, shade: f64) {
        for c in c0..=c1 {
            let up = (c - c0).rem_euclid(4) < 2 || c == c1;
            if up {
                put(self.ctx, self.cells, c, row - 1, id('#'), shade);
            }
            put(self.ctx, self.cells, c, row, id('='), shade);
        }
    }

    fn window(&mut self, c: i64, r: i64, big: bool) {
        let s = if self.lit { 0.98 } else { 0.5 };
        let tall = if big { 2 } else { 1 };
        for dr in 0..tall {
            put(self.ctx, self.cells, c, r + dr, id('#'), s);
            if big {
                put(self.ctx, self.cells, c + 1, r + dr, id('#'), s);
            }
        }
        put(self.ctx, self.cells, c, r - 1, id('.'), 0.5);
    }

    fn tower(&mut self, t: &Tower) {
        let (c0, c1) = (t.col - t.half, t.col + t.half);
        for r in t.top..=t.foot {
            for c in c0..=c1 {
                if c == c0 || c == c1 {
                    put(self.ctx, self.cells, c, r, id('|'), t.shade + 0.14);
                } else {
                    let across = (c - c0) as f64 / (c1 - c0) as f64;
                    self.stone(c, r, across, t.shade);
                }
            }
        }
        // The head of it juts out a column either side.
        let (h0, h1) = (c0 - 1, c1 + 1);
        let mut top = t.top - 2;
        if t.roof > 0 {
            for c in h0..=h1 {
                put(self.ctx, self.cells, c, t.top, id('='), t.shade + 0.16);
            }
            let half = (h1 - h0) as f64 * 0.5 + 0.5;
            for i in 0..t.roof {
                let r = t.top - 1 - i;
                let w = (half * (1.0 - i as f64 / t.roof as f64)).round() as i64;
                for c in t.col - w..=t.col + w {
                    let glyph = if w == 0 {
                        id('|')
                    } else if c == t.col - w {
                        id('/')
                    } else if c == t.col + w {
                        id('\\')
                    } else if c > t.col {
                        id('%')
                    } else if (c + r).rem_euclid(2) == 0 {
                        id(':')
                    } else {
                        id('.')
                    };
                    put(self.ctx, self.cells, c, r, glyph, t.shade + 0.12);
                }
            }
            put(
                self.ctx,
                self.cells,
                t.col,
                t.top - 1 - t.roof,
                id('^'),
                t.shade + 0.2,
            );
            top = t.top - 1 - t.roof;
        } else {
            self.battlements(h0, h1, t.top, t.shade + 0.16);
        }
        if t.banner {
            for i in 1..=3 {
                put(self.ctx, self.cells, t.col, top - i, id('|'), 0.55);
            }
            for (dc, dr, g) in [
                (1, 3, '~'),
                (2, 3, '~'),
                (3, 3, '>'),
                (1, 2, '='),
                (2, 2, '-'),
            ] {
                put(self.ctx, self.cells, t.col + dc, top - dr, id(g), 0.8);
            }
            top -= 3;
        }
        // Windows up the middle.
        let gap = self.ctx.sized(6.0).max(4);
        let mut r = t.top + 3;
        while r < t.foot - 3 {
            self.window(t.col, r, t.half >= 5);
            r += gap;
        }
        details::shelter(self.ctx, self.sky, h0, h1, top.max(0));
    }
}

/// The castle's hill: how high it stands (normalised) at `nx`.
fn hill(ctx: &Ctx, seed: u64, mid: f64, nx: f64) -> f64 {
    let d = ((nx - mid) * ctx.aspect.min(1.5)).abs();
    let crown = 1.0 - smoothstep(0.17, 0.52, d);
    ctx.horizon + 0.045 - 0.145 * crown - 0.014 * (fbm1(seed, nx * 9.0, 3) - 0.5)
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "castle");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0xCA5));
    let mut sky = layers::paint(ctx, cells, &[HILLS]);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let mid = 0.5
        + side
            * if ctx.aspect < 1.0 {
                0.12
            } else {
                0.2 + 0.03 * pick(1)
            };

    // The hill it stands on.
    for col in 0..i64::from(ctx.cols) {
        let top = hill(ctx, seed, mid, co.nx(col as u32));
        let first = layers::row_at(ctx, top);
        sky[col as usize] = sky[col as usize].min(top);
        for row in first.max(0)..i64::from(ctx.rows) {
            let k = hash3(seed ^ 3, col, row);
            let u = unit_from_hash(k);
            let glyph = if row == first {
                id('_')
            } else if u < 0.2 {
                MOOR[(k >> 32) as usize % 5]
            } else {
                EMPTY
            };
            put(
                ctx,
                cells,
                col,
                row,
                glyph,
                if row == first { 0.5 } else { 0.34 },
            );
        }
    }

    // The castle, back to front: the keep and the tall towers, then the wall
    // with its own towers and the gatehouse.
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let at = |x: f64| co.col_of(mid * co.w) + (ctx.sized(x) as f64 * wide).round() as i64;
    let sized = |x: f64, least: i64| ctx.sized(x).max(least);
    let ground = layers::row_at(ctx, hill(ctx, seed, mid, mid));
    let wall_foot = ground + sized(3.0, 2);
    let wall_top = wall_foot - sized(9.0, 4);
    let flip = if pick(2) < 0.5 { 1.0 } else { -1.0 };
    let half = |x: f64| ((ctx.sized(x) as f64 * wide).round() as i64).max(2);
    let mut p = Painter {
        ctx,
        cells,
        sky: &mut sky,
        seed,
        lit: lamps_lit(ctx.tod),
    };
    let keep = [
        (-9.5, 2.2, 24.0 + 3.0 * pick(3), 8.0, 0.36, false),
        (8.5, 2.0, 21.0 + 3.0 * pick(4), 7.0, 0.36, false),
        (0.0, 5.2, 25.0 + 3.0 * pick(5), 0.0, 0.4, false),
        (3.6, 2.4, 34.0 + 4.0 * pick(6), 10.0, 0.44, true),
        (-14.5, 1.7, 17.0 + 2.0 * pick(7), 6.0, 0.4, false),
    ];
    for (x, w, tall, roof, shade, banner) in keep {
        p.tower(&Tower {
            col: at(x * flip),
            half: half(w),
            top: wall_foot - sized(tall, 8),
            foot: wall_foot,
            roof: if roof > 0.0 { sized(roof, 3) } else { 0 },
            shade,
            banner,
        });
    }
    let (w0, w1) = (at(-20.0), at(20.0));
    for c in w0..=w1 {
        for r in wall_top..=wall_foot {
            p.stone(c, r, 0.4, 0.44);
        }
        details::shelter(ctx, p.sky, c, c, wall_top - 1);
    }
    p.battlements(w0, w1, wall_top, 0.62);
    for (x, w, more, roof) in [
        (-20.0, 2.6, 5.0, 6.0),
        (20.0, 2.6, 5.0, 6.0),
        (-4.4, 1.8, 3.0, 0.0),
        (4.4, 1.8, 3.0, 0.0),
    ] {
        p.tower(&Tower {
            col: at(x),
            half: half(w),
            top: wall_top - sized(more, 2),
            foot: wall_foot,
            roof: if roof > 0.0 { sized(roof, 3) } else { 0 },
            shade: 0.5,
            banner: x.abs() > 10.0,
        });
    }
    // The gate between its two towers: an arch with the portcullis half up.
    let (g0, g1) = (at(-2.4), at(2.4));
    let arch = wall_foot - sized(6.0, 3);
    for r in arch..=wall_foot {
        for c in g0..=g1 {
            let corner = r == arch && (c == g0 || c == g1);
            let glyph = if corner {
                EMPTY
            } else if r < arch + 2 {
                id('#')
            } else if p.lit && r == wall_foot - 1 {
                id(':')
            } else {
                EMPTY
            };
            put(ctx, p.cells, c, r, glyph, if p.lit { 0.85 } else { 0.5 });
        }
    }

    // The near field, and the road from the gate across it.
    let near = layers::paint(ctx, cells, &[FIELD]);
    for (s, n) in sky.iter_mut().zip(near) {
        *s = s.min(n);
    }
    let gate = (g0 + g1) as f64 * 0.5;
    let bend = 1.0 + 0.5 * pick(8);
    let rows = i64::from(ctx.rows);
    for r in wall_foot + 1..rows {
        let t = (r - wall_foot) as f64 / (rows - wall_foot).max(1) as f64;
        let sway = sin(TAU * t * bend) * 0.06 * f64::from(ctx.cols) * (0.3 + t);
        let c = gate + side * sway + side * 0.1 * t * f64::from(ctx.cols);
        let w = lerp(2.0, 0.06 * f64::from(ctx.cols), t * t);
        let (lo, hi) = ((c - w).round() as i64, (c + w).round() as i64);
        for x in lo..=hi {
            let u = unit_from_hash(hash3(seed ^ 21, x, r));
            let glyph = match u {
                u if u < 0.08 => id('.'),
                u if u < 0.1 => id('o'),
                _ => EMPTY,
            };
            put(ctx, cells, x, r, glyph, 0.5);
        }
        put(
            ctx,
            cells,
            lo - 1,
            r,
            if r % 3 == 0 { id(';') } else { id(':') },
            0.62,
        );
        put(
            ctx,
            cells,
            hi + 1,
            r,
            if r % 4 == 1 { id(';') } else { id(':') },
            0.62,
        );
    }

    // Trees about the foot of the hill, clear of the road and the group.
    for i in 0..18 {
        let c = co.col_of(co.w * (0.01 + 0.98 * pick(40 + i)));
        let nx = co.nx(c.clamp(0, i64::from(ctx.cols) - 1) as u32);
        if (c as f64 - gate).abs() < 0.16 * f64::from(ctx.cols)
            || !details::clear_of_group(ctx, c, 4)
        {
            continue;
        }
        let r = layers::row_at(ctx, FIELD.top(ctx, nx));
        let tree = TREES[(pick(60 + i) * 3.0) as usize % 3];
        details::stamp_solid(ctx, cells, tree, c, r, 0.42 + 0.14 * pick(80 + i));
        details::shelter(ctx, &mut sky, c - 2, c + 2, r - tree.len() as i64 + 1);
    }
    sky
}
