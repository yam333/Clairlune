//! Treehouse village: cabins built round the trunks of enormous trees, rope
//! bridges slung between them, ladders down to the forest floor and lanterns
//! on every rail, the canopy closing overhead. The focal group stands on a
//! mossy bank below.

use super::layers::{self, Layer, put};
use super::strokes::rope;
use super::{Ctx, details, family_glyph, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{clamp01, pow, smoothstep};
use crate::noise::{fbm1, fbm2};

const LEAVES: [u8; 5] = [id('\''), id('"'), id('&'), id('%'), id('@')];
const BARK: [u8; 5] = [id('\''), id(':'), id('|'), id('!'), id(';')];

const FLOOR: Layer = Layer {
    family: &glyphs::EARTH,
    hatch: None,
    base: 0.05,
    amp: 0.018,
    freq: 1.8,
    ridged: false,
    plateau: None,
    fill: (26.0, 22.0),
    threshold: 0.56,
    shade: 0.42,
    outline: Some(0.52),
    snow: None,
    label: "village_floor",
};

const CABINS: [&[&str]; 2] = [
    &[
        "       _/^\\_       ",
        "    _/=:=:=:=\\_    ",
        " _/=:=:=:=:=:=:=\\_ ",
        "/_:_:_:_:_:_:_:_:_\\",
        " | ___  ___  ___ | ",
        " | |#|  |o|  |#| | ",
        " | |#|  | |  |#| | ",
        "===================",
        "  \\  |       |  /  ",
        "   \\ |       | /   ",
    ],
    &[
        "     .-'^'-.     ",
        "  .-'=:=:=:='-.  ",
        " /:=:=:=:=:=:=:\\ ",
        " '|-----------|' ",
        "  | |##| |o|  |  ",
        "  | |##| | |  |  ",
        "=================",
        "  \\ |       | /  ",
        "   \\|       |/   ",
    ],
];
const FERN: &[&str] = &["\\\\|//", " \\|/ "];

/// One of the great trees.
struct Trunk {
    col: i64,
    half: i64,
    shade: f64,
    seed: u64,
}

impl Trunk {
    /// Half its width at a row, flaring into roots at the foot and into
    /// boughs at the top.
    fn at(&self, row: i64, top: i64, foot: i64) -> i64 {
        let t = (row - top) as f64 / (foot - top).max(1) as f64;
        let flare =
            1.0 + 0.9 * pow(smoothstep(0.78, 1.0, t), 1.6) + 0.5 * (1.0 - smoothstep(0.0, 0.2, t));
        (self.half as f64 * flare).round() as i64
    }

    fn paint(&self, ctx: &Ctx, cells: &mut [Cell], foot: i64) {
        for r in 0..=foot {
            let w = self.at(r, 0, foot);
            let sway = (1.6 * (fbm1(self.seed, r as f64 * 0.05, 2) - 0.5)).round() as i64;
            for c in self.col - w..=self.col + w {
                let u = (c - self.col) as f64 / w.max(1) as f64;
                let (glyph, s) = if c == self.col - w || c == self.col + w {
                    let prev = self.at(r - 1, 0, foot);
                    let g = match (w - prev, c < self.col) {
                        (d, true) if d > 0 => id('/'),
                        (d, false) if d > 0 => id('\\'),
                        (d, true) if d < 0 => id('\\'),
                        (d, false) if d < 0 => id('/'),
                        _ => id('|'),
                    };
                    (g, self.shade + 0.16)
                } else {
                    // Bark in long strands, heavier on the dark side.
                    let n = fbm2(self.seed, c as f64 * 0.55, r as f64 * 0.09, 3);
                    let d = clamp01((n - 0.5) * 2.2 + 0.3 + 0.3 * u);
                    if d < 0.34 {
                        (EMPTY, 0.0)
                    } else {
                        let g = family_glyph(&BARK, d, 0.3, self.seed, c.max(0) as u32, r as u32);
                        (g, self.shade * (0.75 + 0.25 * d))
                    }
                };
                put(ctx, cells, c + sway, r, glyph, s);
            }
        }
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "treehouses");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x7EE));
    let evening = lamps_lit(ctx.tod);
    let lamp = if evening { 1.0 } else { 0.62 };
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let cols = i64::from(ctx.cols);

    // Trees beyond, faint in the haze.
    let far_foot = layers::row_at(ctx, ctx.horizon - 0.01);
    let mut c = (pick(1) * 9.0) as i64;
    let mut i = 0;
    while c < cols {
        i += 1;
        let k = hash3(seed ^ 1, i, 0);
        Trunk {
            col: c,
            half: 1 + (k % 2) as i64,
            shade: 0.1 + 0.05 * unit_from_hash(k),
            seed: k,
        }
        .paint(ctx, cells, far_foot);
        c += 8 + (k >> 20) as i64 % 9;
    }
    let mut sky = layers::paint(ctx, cells, &[FLOOR]);

    // The great trees: one big on the far side from the group, others round.
    let spots: &[(f64, f64)] = if ctx.aspect < 1.0 {
        &[(0.24, 3.2), (-0.38, 2.6)]
    } else {
        &[(0.14, 3.0), (0.38, 3.8), (-0.4, 3.2)]
    };
    let trunks: Vec<Trunk> = spots
        .iter()
        .enumerate()
        .map(|(i, &(off, half))| Trunk {
            col: co.col_of(co.w * (0.5 + side * (off + 0.03 * (pick(10 + i as i64) - 0.5)))),
            half: ((ctx.sized(half * 10.0) as f64) * 0.1 * wide)
                .round()
                .max(2.0) as i64,
            shade: 0.34 + 0.05 * i as f64,
            seed: hash3(seed, i as i64, 0x7B),
        })
        .collect();
    let foot = layers::row_at(ctx, ctx.horizon + 0.065);
    for t in &trunks {
        t.paint(ctx, cells, foot);
    }

    // A cabin on each, at its own height, sized up where there's room.
    let mut decks: Vec<(i64, i64, i64)> = Vec::new();
    for (i, t) in trunks.iter().enumerate() {
        let shape = CABINS[(i + usize::from(pick(3) < 0.5)) % 2];
        let y = [0.5, 0.36, 0.43][i] + 0.05 * (pick(20 + i as i64) - 0.5);
        let deck = (y * f64::from(ctx.platform_row) * 1.1) as i64;
        let below = shape
            .iter()
            .rev()
            .take_while(|l| !l.starts_with('='))
            .count() as i64;
        let half = details::width(shape) / 2;
        details::stamp_solid(ctx, cells, shape, t.col, deck + below, 0.66);
        // (The trunk shows through under the deck.)
        for r in deck + 1..=deck + below {
            for c in t.col - t.half + 1..t.col + t.half {
                if cells_at(ctx, cells, c, r) == EMPTY {
                    put(
                        ctx,
                        cells,
                        c,
                        r,
                        id(if (c + r) % 3 == 0 { ':' } else { '|' }),
                        0.34,
                    );
                }
            }
        }
        let glow = if evening { 0.98 } else { 0.6 };
        details::light_up(ctx, cells, shape, (t.col, deck + below), "#", glow);
        // A rail round the deck with a lantern at each end.
        for c in [t.col - half, t.col + half] {
            put(ctx, cells, c, deck - 1, id('|'), 0.6);
            put(ctx, cells, c, deck - 2, id('o'), lamp);
        }
        // The way down.
        let ladder = t.col + side as i64 * -(half - 3);
        for r in deck + 1..=foot {
            put(ctx, cells, ladder - 1, r, id('|'), 0.56);
            put(
                ctx,
                cells,
                ladder,
                r,
                id(if r % 2 == 0 { '-' } else { ' ' }),
                0.5,
            );
            put(ctx, cells, ladder + 1, r, id('|'), 0.56);
        }
        decks.push((t.col, deck, half));
    }

    // Bridges from deck to deck, and off screen from the outer ones.
    decks.sort_unstable();
    let mut spans: Vec<((i64, i64), (i64, i64))> = decks
        .windows(2)
        .map(|w| ((w[0].0 + w[0].2, w[0].1), (w[1].0 - w[1].2, w[1].1)))
        .collect();
    if let (Some(a), Some(b)) = (decks.first(), decks.last()) {
        spans.push(((-6, a.1 - ctx.scaled(5.0)), (a.0 - a.2, a.1)));
        spans.push(((b.0 + b.2, b.1), (cols + 6, b.1 - ctx.scaled(4.0))));
    }
    for (a, b) in spans {
        if b.0 - a.0 < 4 {
            continue;
        }
        let sag = ((b.0 - a.0) as f64 * 0.07).clamp(1.0, 8.0);
        rope(a, b, sag, |c, r, i| {
            put(ctx, cells, c, r, id('='), 0.62);
            put(ctx, cells, c, r - 2, id('-'), 0.5);
            if i % 4 == 0 {
                put(ctx, cells, c, r - 1, id('|'), 0.44);
            }
            if i % 14 == 7 {
                put(ctx, cells, c, r + 1, id('|'), 0.44);
                put(ctx, cells, c, r + 2, id('o'), lamp);
            }
        });
    }

    // The canopy overhead, ragged underneath, with vines.
    let leaf = hash_label(seed, "canopy");
    for col in 0..cols {
        let nx = co.nx(col as u32);
        let low = 0.1
            + 0.15 * fbm1(leaf, nx * ctx.aspect * 3.2, 3)
            + 0.05 * fbm1(leaf ^ 3, nx * ctx.aspect * 17.0, 2);
        let last = layers::row_at(ctx, low);
        for row in 0..=last {
            let t = row as f64 / last.max(1) as f64;
            let n = fbm2(leaf, nx * ctx.aspect * 16.0, co.ny(row as u32) * 20.0, 3);
            let d = clamp01((n - 0.5) * 2.2 + 0.62 - 0.3 * pow(t, 3.0));
            if d < 0.3 {
                if t < 0.8 {
                    put(ctx, cells, col, row, EMPTY, 0.0);
                }
                continue;
            }
            let g = family_glyph(&LEAVES, d, 0.25, leaf, col as u32, row as u32);
            put(ctx, cells, col, row, g, 0.26 + 0.26 * d * (0.4 + 0.6 * t));
        }
        let k = hash3(leaf, col, 5);
        if k.is_multiple_of(23) && details::clear_of_group(ctx, col, 2) {
            let long = ctx.scaled(3.0 + 9.0 * unit_from_hash(k >> 9));
            for r in last + 1..=last + long {
                let g = if r == last + long { id('\'') } else { id('!') };
                if cells_at(ctx, cells, col, r) == EMPTY {
                    put(ctx, cells, col, r, g, 0.34);
                }
            }
        }
        sky[col as usize] = 0.0;
    }

    // Ferns on the forest floor.
    for i in 0..9 {
        let c = co.col_of(co.w * (0.02 + 0.96 * pick(70 + i)));
        if details::clear_of_group(ctx, c, 4) {
            let r = foot + 1 + (pick(80 + i) * 4.0) as i64;
            layers::stamp(ctx, cells, FERN, c, r, 0.72);
        }
    }
    sky
}

/// The glyph at a cell (empty off screen).
fn cells_at(ctx: &Ctx, cells: &[Cell], col: i64, row: i64) -> u8 {
    if col < 0 || row < 0 || col >= i64::from(ctx.cols) || row >= i64::from(ctx.rows) {
        return EMPTY;
    }
    cells[ctx.idx(col as u32, row as u32)].glyph
}
