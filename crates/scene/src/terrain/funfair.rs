//! Funfair: a great wheel turning its lights over striped tents, a coaster's
//! trestle behind, a carousel, stalls, and strings of bulbs from pole to
//! pole. The focal group stands on a grassy rise at the edge of it.

use super::layers::{self, Layer, put};
use super::strokes::{line, on_ring, ring, rope};
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{TAU, sin, smoothstep};

const TRODDEN: [u8; 4] = [id('.'), id(','), id('\''), id(':')];

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.07,
    amp: 0.03,
    freq: 1.4,
    ridged: false,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.56,
    shade: 0.2,
    outline: Some(0.32),
    snow: None,
    label: "fair_hills",
};
const GROUND: Layer = Layer {
    family: &TRODDEN,
    hatch: None,
    base: -0.005,
    amp: 0.008,
    freq: 1.2,
    ridged: false,
    plateau: None,
    fill: (26.0, 26.0),
    threshold: 0.64,
    shade: 0.4,
    outline: Some(0.5),
    snow: None,
    label: "fair_ground",
};

const CAROUSEL: &[&str] = &[
    "         |>         ",
    "       _-^-_        ",
    "   _.-'|:|:|'-._    ",
    " -'|:|:|:|:|:|:|'-  ",
    " 'o'o'o'o'o'o'o'o'  ",
    "  | ,^ |  | ,^ |    ",
    "  |/_/ |==|/_/ |    ",
    "  | '' |  | '' |    ",
    " ==================  ",
];
const STALLS: [&[&str]; 2] = [
    &[
        " _________ ",
        "/|#|_|#|_|\\",
        "'v'v'v'v'v'",
        " | o*o o | ",
        " |=======| ",
        " |_______| ",
    ],
    &[
        "  _______  ",
        " /_|#|_|#\\ ",
        " 'v'v'v'v' ",
        " | @ o @ | ",
        " |-------| ",
        " |_______| ",
    ],
];

/// A striped big top, `half` columns either side of `col`, its pole's flag
/// at the top, standing on `foot`.
fn big_top(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    (col, foot): (i64, i64),
    half: i64,
    evening: bool,
) {
    let wall = ctx.sized(5.0).max(2);
    let roof = ctx
        .sized(half as f64 * 0.42 / (ctx.sized(10.0) as f64 / 10.0).max(0.1))
        .max(3);
    let eave = foot - wall;
    let stripe = (half / 5).max(2);
    for c in col - half..=col + half {
        let u = (c - col) as f64 / half as f64;
        // The roof sags from the pole to the eaves.
        let rise = (1.0 - u.abs()) * (1.0 - 0.45 * sin(TAU * 0.5 * u.abs()).max(0.0));
        let top = eave - (rise * roof as f64).round() as i64;
        for r in top..=foot {
            // Stripes fan out from the pole over the roof, straight below.
            let down = ((r - (eave - roof)) as f64 / roof as f64).clamp(0.12, 1.0);
            let x = if r < eave {
                (c - col) as f64 / down
            } else {
                (c - col) as f64
            };
            let red = (x / stripe as f64 + 0.5).floor() as i64 % 2 == 0;
            let (glyph, s) = if r == top && r < eave {
                let g = match c - col {
                    0 => id('^'),
                    _ if u.abs() > 0.72 => id('-'),
                    d if d < 0 => id('/'),
                    _ => id('\\'),
                };
                (g, 0.66)
            } else if r == eave {
                (
                    id(if (c - col).rem_euclid(2) == 0 {
                        'v'
                    } else {
                        '\''
                    }),
                    0.7,
                )
            } else if c == col - half || c == col + half {
                (id('|'), 0.62)
            } else if red {
                (id(if r < eave { '%' } else { '#' }), 0.5)
            } else {
                (EMPTY, 0.0)
            };
            put(ctx, cells, c, r, glyph, s);
        }
        details::shelter(ctx, sky, c, c, top);
    }
    // The way in, lit from inside.
    let door = (half / 6).max(2);
    for r in eave + 1..=foot {
        for c in col - door..=col + door {
            let open = (r - eave) as f64 / wall as f64;
            let w = (door as f64 * (0.3 + 0.7 * open)).round() as i64;
            let d = (c - col).abs();
            let (g, s) = if d == w {
                (id(if c < col { '/' } else { '\\' }), 0.7)
            } else if d < w && evening {
                (id(':'), 0.95)
            } else {
                (EMPTY, 0.0)
            };
            put(ctx, cells, c, r, g, s);
        }
    }
    let tip = eave - roof;
    for (dc, dr, g) in [(0, 1, '|'), (0, 2, '|'), (1, 2, '~'), (2, 2, '>')] {
        put(ctx, cells, col + dc, tip - dr, id(g), 0.75);
    }
    details::shelter(ctx, sky, col, col + 2, tip - 2);
}

/// The great wheel: two rims, spokes, a cabin at the end of each, and its
/// stand, `r` rows in radius round `hub`.
#[allow(clippy::too_many_arguments)]
fn wheel(
    ctx: &Ctx,
    cells: &mut [Cell],
    sky: &mut [f64],
    hub: (i64, i64),
    r: f64,
    foot: i64,
    turn: f64,
    evening: bool,
) {
    let lamp = if evening { 1.0 } else { 0.66 };
    let spokes = if r > 14.0 { 16 } else { 10 };
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    // The stand behind.
    for s in [-1, 1] {
        let reach = (r * 0.5 * wide).round() as i64;
        line(ctx, cells, hub, (hub.0 + s * reach, foot), 0.56);
        line(
            ctx,
            cells,
            (hub.0 + s, hub.1),
            (hub.0 + s * (reach + 1), foot),
            0.5,
        );
    }
    for i in 0..spokes {
        let t = turn + i as f64 / spokes as f64;
        line(ctx, cells, hub, on_ring(ctx, hub, r, t), 0.34);
    }
    ring(ctx, cells, hub, r * 0.86, 0.42);
    ring(ctx, cells, hub, r, 0.62);
    for i in 0..spokes {
        let t = turn + i as f64 / spokes as f64;
        // Bulbs along the rim between the cabins.
        for k in 1..3 {
            let (c, row) = on_ring(ctx, hub, r, t + f64::from(k) / (3.0 * spokes as f64));
            put(ctx, cells, c, row, id('*'), lamp * 0.9);
        }
        let (c, row) = on_ring(ctx, hub, r, t);
        for (dc, dr, g) in [
            (-1, 0, '-'),
            (0, 0, '+'),
            (1, 0, '-'),
            (-1, 1, '\\'),
            (0, 1, '_'),
            (1, 1, '/'),
        ] {
            put(ctx, cells, c + dc, row + dr, id(g), 0.74);
        }
    }
    for (dc, g) in [(-1, '<'), (0, '@'), (1, '>')] {
        put(ctx, cells, hub.0 + dc, hub.1, id(g), lamp);
    }
    let half = (r * wide).round() as i64;
    for c in hub.0 - half - 1..=hub.0 + half + 1 {
        let u = ((c - hub.0) as f64 / (half + 1) as f64).abs().min(1.0);
        let top = hub.1 - (r * (1.0 - u * u).sqrt()).round() as i64 - 1;
        details::shelter(ctx, sky, c, c, top);
    }
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "funfair");
    let pick = |i: i64| unit_from_hash(hash3(seed, i, 0xFA1));
    let evening = lamps_lit(ctx.tod);
    let lamp = if evening { 1.0 } else { 0.62 };
    let mut sky = layers::paint(ctx, cells, &[HILLS]);
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let at = |off: f64| co.col_of(co.w * (0.5 + side * off));
    let wide = f64::from(co.g.cell_h) / f64::from(co.g.cell_w);
    let foot = layers::row_at(ctx, ctx.horizon) + 1;
    let cols = i64::from(ctx.cols);

    // The coaster: a rail over hills of its own on a braced trestle.
    let (a, b) = (pick(1), pick(2));
    let rail = |c: i64| {
        let x = co.nx(c.clamp(0, cols - 1) as u32) * ctx.aspect;
        let h = 0.5 + 0.28 * sin(TAU * (x * 1.15 + a)) + 0.22 * sin(TAU * (x * 2.3 + b));
        // Down to the ground before it gets to the wheel.
        let along = 0.5 + side * (co.nx(c.clamp(0, cols - 1) as u32) - 0.5);
        foot - ctx.sized((6.0 + 22.0 * h.max(0.0)) * (1.0 - smoothstep(0.3, 0.52, along)))
    };
    for c in 0..cols {
        let r = rail(c);
        if r >= foot {
            continue;
        }
        if c % 5 == 0 {
            for row in r + 1..=foot {
                put(ctx, cells, c, row, id('|'), 0.24);
            }
        } else {
            for row in r + 2..=foot {
                if (row + c).rem_euclid(5) == 0 {
                    put(ctx, cells, c, row, id('/'), 0.17);
                }
            }
        }
        let slope = rail(c + 1) - rail(c - 1);
        let glyph = match slope {
            s if s < 0 => id('/'),
            s if s > 0 => id('\\'),
            _ => id('='),
        };
        put(ctx, cells, c, r, glyph, 0.44);
        details::shelter(ctx, &mut sky, c, c, r);
    }
    // Its train, near a crest.
    let start = at(-0.3 - 0.1 * pick(3));
    for i in 0..4 {
        let c = start + i * 4;
        if details::clear_of_group(ctx, c, 3) {
            for (dc, g) in [(0, '#'), (1, '#'), (2, '-')] {
                put(ctx, cells, c + dc, rail(c + dc) - 1, id(g), 0.66);
            }
            put(ctx, cells, c, rail(c) - 2, id('o'), 0.6);
        }
    }

    // The wheel, on the far side from the group, a tent either side of it.
    let r = ctx
        .sized(if ctx.aspect < 1.0 { 20.0 } else { 25.0 } + 2.0 * pick(4))
        .max(6) as f64;
    let hub_off = if ctx.aspect < 1.0 {
        0.2
    } else {
        0.2 + 0.03 * pick(5)
    };
    let hub = (at(hub_off), foot - r.round() as i64 - ctx.sized(5.0).max(2));
    wheel(ctx, cells, &mut sky, hub, r, foot, pick(6), evening);
    let tent = |half: f64| ((ctx.sized(half) as f64) * wide).round().max(8.0) as i64;
    let tents: &[(f64, f64)] = if ctx.aspect < 1.0 {
        &[(-0.36, 9.0)]
    } else {
        &[(0.43, 14.0), (-0.42, 10.0)]
    };
    for &(off, half) in tents {
        let (c, half) = (at(off), tent(half));
        big_top(ctx, cells, &mut sky, (c, foot), half, evening);
    }

    // The ground, then what stands nearer on it.
    let land = layers::paint(ctx, cells, &[GROUND]);
    for (s, l) in sky.iter_mut().zip(land) {
        *s = s.min(l);
    }
    let near = foot + ctx.scaled(4.0).max(1);
    let mut stand = |shape: &[&str], c: i64, row: i64, lit: &str| {
        let half = details::width(shape) / 2;
        if !details::clear_of_group(ctx, c, half + 2) {
            return;
        }
        details::stamp_solid(ctx, cells, shape, c, row, 0.68);
        details::light_up(ctx, cells, shape, (c, row), lit, lamp);
    };
    stand(CAROUSEL, at(0.2 + 0.02 * pick(7)), near + 1, "o");
    for i in 0..3 {
        let off = [0.33, 0.06, -0.3][i as usize] + 0.03 * pick(20 + i);
        stand(STALLS[i as usize % 2], at(off), near + (i % 2), "o@*");
    }

    // Bulbs on strings from pole to pole along the front.
    let pole = near + ctx.scaled(5.0).max(2);
    let high = ctx.sized(21.0).max(6);
    let apart = (ctx.sized(20.0) as f64 * wide).round().max(14.0) as i64;
    let mut c = -(pick(8) * apart as f64) as i64;
    while c < cols {
        let (a, b) = ((c, pole - high), (c + apart, pole - high));
        rope(a, b, 5.0 * ctx.row_scale().max(0.4), |x, y, i| {
            // (Strung behind the group, out of its way.)
            if details::clear_of_group(ctx, x, 0) {
                let (g, s) = if i % 4 == 2 { ('o', lamp) } else { ('-', 0.4) };
                put(ctx, cells, x, y, id(g), s);
            }
        });
        if details::clear_of_group(ctx, c, 1) {
            for r in pole - high..=pole {
                put(ctx, cells, c, r, id('|'), 0.6);
            }
            put(ctx, cells, c, pole - high - 1, id('*'), lamp);
        }
        c += apart;
    }
    sky
}
