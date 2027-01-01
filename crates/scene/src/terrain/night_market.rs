//! Night market: a street of stalls under striped awnings, pots steaming,
//! paper lanterns on strings overhead and a gate at the far end of it, the
//! roofs of the town behind. The focal group stands on a stone quay.

use super::layers::{self, Layer, put};
use super::strokes::rope;
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};

const PAVING: [u8; 4] = [id('.'), id('_'), id('\''), id('-')];

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.2,
    amp: 0.08,
    freq: 1.2,
    ridged: false,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.54,
    shade: 0.18,
    outline: Some(0.28),
    snow: None,
    label: "market_hills",
};
const STREET: Layer = Layer {
    family: &PAVING,
    hatch: None,
    base: 0.012,
    amp: 0.0,
    freq: 1.0,
    ridged: false,
    plateau: None,
    fill: (13.0, 40.0),
    threshold: 0.62,
    shade: 0.3,
    outline: Some(0.4),
    snow: None,
    label: "market_street",
};

const GATE: &[&str] = &[
    "  .                         .  ",
    "  \\\\_______________________//  ",
    "   \\=======================/   ",
    "     |#|  |  o  o  |  |#|      ",
    " ._____________________________.",
    " '=|#|===================|#|=' ",
    "   |#|                   |#|   ",
    "   |#|                   |#|   ",
    "   |#|                   |#|   ",
    "   |#|                   |#|   ",
    "   |#|                   |#|   ",
    "  <===>                 <===>  ",
];
/// A paper lantern, large, middling and small.
const BIG_LANTERN: &[&str] = &[
    "  _|_  ", " /%%%\\ ", "|%%O%%|", "|%%O%%|", " \\%%%/ ", "  '|'  ", "   '   ",
];
const LANTERN: &[&str] = &[" _|_ ", "/%O%\\", "\\%O%/", " '|' "];
const LAMP: &[&str] = &["|", "O", "'"];

/// What is for sale: the counter of a stall, 17 wide.
const GOODS: [[&str; 3]; 5] = [
    [
        " o O o  _  o O o ",
        "ooOOoo |_| oOOooo",
        "=================",
    ],
    [
        "  ~     ~    ~   ",
        " |_|  \\___/ |_|  ",
        "=================",
    ],
    [
        " *v*  \\|/  *o* * ",
        " \\_/  |_|  \\_/|_|",
        "=================",
    ],
    [
        " <><  <><   <><  ",
        "<><  <><  <><  <>",
        "=================",
    ],
    [
        "  _   .-.  _   _ ",
        " |=| |   ||_| |=|",
        "=================",
    ],
];

/// A stall: an awning in stripes, a lantern at each end, its goods lit up.
struct Stall {
    col: i64,
    foot: i64,
    half: i64,
    goods: usize,
    shade: f64,
    lamp: f64,
}

impl Stall {
    fn paint(&self, ctx: &Ctx, cells: &mut [Cell], sky: &mut [f64], seed: u64) {
        let (c, half) = (self.col, self.half);
        let tall = (self.half * 4 / 5).max(7);
        let top = self.foot - tall;
        let stripe = 2 + half / 6;
        // The awning leans out to the front, its edge in scallops.
        let deep = (tall / 4).max(2);
        for d in 0..=deep {
            let w = half - (deep - d);
            for x in -w..=w {
                let band = (x + 60 * stripe).div_euclid(stripe) % 2 == 0;
                let g = if d == 0 {
                    '_'
                } else if x == -w {
                    '/'
                } else if x == w {
                    '\\'
                } else if d == deep {
                    if band { 'o' } else { '_' }
                } else if band {
                    '%'
                } else {
                    ' '
                };
                let g = if g == ' ' { EMPTY } else { id(g) };
                let s = if g == EMPTY { 0.0 } else { self.shade };
                details::put_bright(ctx, cells, c + x, top + d, g, s);
            }
        }
        // Inside: dark above, the goods on the counter, its front below.
        let counter = self.foot - (tall / 4).max(2);
        for row in top + deep + 1..=self.foot {
            for x in -half + 1..=half - 1 {
                let post = x.abs() == half - 1;
                let below = row > counter;
                let (g, s) = if post {
                    (id('|'), self.shade)
                } else if below && row == self.foot {
                    (id('_'), self.shade)
                } else if below && x.rem_euclid(5) == 0 {
                    (id('|'), self.shade * 0.66)
                } else if below {
                    (id('-'), self.shade * 0.4)
                } else {
                    (EMPTY, 0.0)
                };
                details::put_bright(ctx, cells, c + x, row, g, s);
            }
        }
        let goods = GOODS[self.goods];
        for (i, line) in goods.iter().enumerate() {
            let row = counter - 2 + i as i64;
            let w = half - 2;
            for x in -w..=w {
                let ch = line.as_bytes()[(x + 8).rem_euclid(17) as usize] as char;
                if ch != ' ' && row > top + deep {
                    let s = if i == 2 { self.shade } else { self.lamp * 0.86 };
                    details::put_bright(ctx, cells, c + x, row, id(ch), s);
                }
            }
        }
        // Whoever keeps it, and a banner with its sign.
        let k = |i: i64| unit_from_hash(hash3(seed, c, i));
        if half > 7 && counter - 3 > top + deep {
            let x = c + ((k(1) - 0.5) * half as f64) as i64;
            details::put_bright(ctx, cells, x, counter - 3, id('o'), self.shade);
        }
        for x in [-half, half] {
            let shape = if ctx.row_scale() > 0.6 { LANTERN } else { LAMP };
            let row = top + deep + shape.len() as i64;
            details::stamp_solid(ctx, cells, shape, c + x, row, self.shade);
            details::light_up(ctx, cells, shape, (c + x, row), "O", self.lamp);
        }
        details::shelter(ctx, sky, c - half - 1, c + half + 1, top);
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "night_market");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0x3A7));
    let evening = lamps_lit(ctx.tod);
    let lamp = if evening { 1.0 } else { 0.6 };
    let mut sky = layers::paint(ctx, cells, &[HILLS]);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let foot = layers::row_at(ctx, ctx.horizon) + 1;
    let cols = i64::from(ctx.cols);
    let tall = ctx.aspect < 1.0;

    // The town behind: houses shoulder to shoulder, tiled roofs turned up at
    // the eaves, signs down their fronts.
    let mut c = -((pick(1) * 12.0) as i64);
    let mut i = 0;
    while c < cols {
        i += 1;
        let k = |s: i64| unit_from_hash(hash3(seed ^ 0x70, i, s));
        let w = (ctx.sized(9.0 + 8.0 * k(1)) as f64 * wide).round().max(8.0) as i64;
        let floors = 1 + (k(2) * 2.4) as i64;
        let floor = ctx.sized(7.0).max(4);
        let top = foot - floors * floor - ctx.sized(4.0 * k(3));
        for f in 0..floors {
            let eave = top + f * floor;
            for x in -1..=w {
                let g = match x {
                    -1 => '\'',
                    x if x == w => '\'',
                    _ => '=',
                };
                put(ctx, cells, c + x, eave, id(g), 0.4);
                if f == 0 && x >= 1 && x < w - 1 {
                    put(ctx, cells, c + x, eave - 1, id('_'), 0.36);
                }
            }
            let end = if f == floors - 1 { foot } else { eave + floor };
            for row in eave + 1..end.min(foot) {
                for x in 0..w {
                    let pane = x % 6;
                    let window =
                        (1..=3).contains(&pane) && row > eave + 1 && row < eave + floor - 1;
                    let on = unit_from_hash(hash3(seed ^ 0x71, c + x / 6, f)) < 0.5;
                    let (g, s) = if x == 0 || x == w - 1 {
                        (id('|'), 0.34)
                    } else if window && evening && on {
                        (id(if pane == 2 { '+' } else { '#' }), 0.62)
                    } else if window {
                        (id(if pane == 2 { '+' } else { '.' }), 0.26)
                    } else {
                        (EMPTY, 0.0)
                    };
                    put(ctx, cells, c + x, row, g, s);
                }
            }
        }
        if k(4) < 0.5 {
            let x = c + w - 3;
            for d in 1..floor + 1 {
                for (dx, g) in [(0, '|'), (1, if d % 2 == 0 { '+' } else { 'X' }), (2, '|')] {
                    let s = if evening { 0.7 } else { 0.5 };
                    put(ctx, cells, x + dx, top + d, id(g), s);
                }
            }
        }
        details::shelter(ctx, &mut sky, c - 1, c + w, top - 1);
        c += w + (k(5) * 3.0) as i64;
    }

    let land = layers::paint(ctx, cells, &[STREET]);
    details::lay(ctx, &mut sky, &land);

    // The gate over the way in.
    if ctx.row_scale() > 0.6 {
        let c = at(if tall { 0.24 } else { 0.1 + 0.05 * pick(2) });
        if details::clear_of_group(ctx, c, 17) {
            details::stamp_solid(ctx, cells, GATE, c, foot + 1, 0.56);
            details::light_up(ctx, cells, GATE, (c, foot + 1), "o", lamp);
        }
    }

    // Two rows of stalls, the nearer ones larger and between the others.
    for (n, count) in [(0i64, 6i64), (1, 4)] {
        let near = n as f64;
        let foot = foot + ctx.scaled(1.0 + 15.0 * near).max(1 + 3 * n);
        let half = ((ctx.sized(7.5 + 3.5 * near) as f64) * wide)
            .round()
            .max(6.0) as i64;
        for i in 0..count {
            let k = pick(10 + 10 * n + i);
            let off = -0.5 + (i as f64 + 0.5 + 0.3 * (k - 0.5)) / count as f64;
            let c = at(off);
            if !details::clear_of_group(ctx, c, half + 3) || (n == 1 && off.abs() < 0.2) {
                continue;
            }
            Stall {
                col: c,
                foot,
                half,
                goods: ((k * 50.0) as usize + i as usize) % GOODS.len(),
                shade: 0.52 + 0.16 * near,
                lamp,
            }
            .paint(ctx, cells, &mut sky, seed ^ n as u64);
        }
    }

    // Lanterns on strings from side to side overhead, the nearer ones large.
    let mut air = vec![f64::INFINITY; cols as usize];
    for (i, (y, apart, every)) in [(0.52, 0.3, 9.0), (0.2, 0.46, 13.0)]
        .into_iter()
        .enumerate()
    {
        let gap = (cols as f64 * if tall { apart * 1.7 } else { apart }) as i64;
        let row = layers::row_at(ctx, ctx.horizon * y);
        let shape = match i {
            _ if ctx.row_scale() <= 0.6 => LAMP,
            0 => LANTERN,
            _ => BIG_LANTERN,
        };
        let every = (ctx.sized(every) as f64 * wide).max(7.0) as i64;
        let mut c = -((pick(60 + i as i64) * gap as f64) as i64);
        while c < cols {
            let mut hung = Vec::new();
            let sag = (5.0 + 3.0 * i as f64) * ctx.row_scale().max(0.5);
            rope((c, row), (c + gap, row), sag, |x, y, n| {
                put(ctx, cells, x, y, id('-'), 0.34);
                details::hang(ctx, &mut air, (x, x), y);
                if n % every == every / 2 {
                    hung.push((x, y));
                }
            });
            for (x, y) in hung {
                let top = y + 1;
                for (dy, l) in shape.iter().enumerate() {
                    let left = x - l.len() as i64 / 2;
                    for (dx, ch) in l.chars().enumerate().filter(|c| c.1 != ' ') {
                        let s = if matches!(ch, 'O' | '%') {
                            lamp
                        } else {
                            0.5 + 0.1 * i as f64
                        };
                        let (c, r) = (left + dx as i64, top + dy as i64);
                        details::float(ctx, cells, c, r, id(ch), s);
                    }
                }
            }
            c += gap;
        }
    }
    details::aloft(ctx, sky, &air)
}
