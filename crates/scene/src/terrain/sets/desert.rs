//! Desert: arches and spires of stone, a camp, a ghost town, clay houses,
//! buttes, a temple cut into a cliff, old bones, a filling station, a palace.

use super::super::layers::Layer;
use super::super::stage::*;
use super::fields::{strs, wind_pump};
use super::woods::{STONES, TUFTS};
use crate::math::{clamp01, smoothstep};

const SCRUB: [&[&str]; 3] = [&[r" \|/ ", r"\\|//"], &[r"'.|.'", r" \|/ "], &[r"\|/"]];
const CACTI: [&[&str]; 3] = [
    &[
        r"     _     ",
        r"    |:|  _ ",
        r" _  |:| |:|",
        r"|:| |:| |:|",
        r"|:|_|:|_/:/",
        r" \__ : __/ ",
        r"    |:|    ",
        r"    |:|    ",
        r"    |:|    ",
    ],
    &[r"  _   ", r" |:| _", r" |:||:", r"_|: _/", r" |:|  "],
    &[r" .'. ", r"/:|:\", r"\:|:/"],
];
const SKULL: &[&str] = &[r"\_.---._/", r"  \o o/  ", r"   \_/   "];

/// Dunes far off and sand in front: where most of these stand.
fn sands(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.05,
            amp: 0.03,
            ..HILLS
        },
        SAND,
    ]);
}

/// Layered stone: bands along the rows, darker to the right.
fn strata(st: &Stage, c: i64, r: i64, u: f64, s: f64) -> Mark {
    let y = r as f64 + 2.4 * st.wave(0x57, c as f64 * 0.05);
    let band = st.h(y.floor() as i64, 0x57);
    let d = Stage::round(u) + 0.5 * (st.noise(0x58, c as f64 * 0.08, y * 0.5) - 0.5);
    match band {
        b if b < 0.2 => ('-', s * 0.8),
        b if b < 0.34 && st.h(c, r) < 0.7 => ('=', s * 0.84),
        b if b < 0.46 && st.h(c / 3, r) < 0.5 => ('_', s * 0.7),
        _ if d > 0.5 => (if st.h(c, r) < 0.6 { ':' } else { '%' }, s * 0.8),
        _ if d > 0.28 && st.h(c, r) < 0.4 => ('.', s * 0.7),
        _ => DARK,
    }
}

/// An arch of stone: what is between two bows, rough all over.
fn stone_arch(s: &mut Stage, c: i64, foot: i64, (half, high): (f64, f64), thick: f64, shade: f64) {
    let (w, k) = (half * s.wide, c as u64 ^ 0xA2C);
    let reach = (w * 1.5) as i64;
    let edge = move |st: &Stage, x: i64, r: i64| -> f64 {
        let (u, v) = ((x - c) as f64 / w, (foot - r) as f64 / high);
        let n = st.noise(k, u * 2.6 + 3.0, v * 3.0) - 0.5;
        // Inside the outer bow and outside the inner one.
        let (o, i) = (1.0 + 0.2 * n, 1.0 - thick * (1.0 + 0.5 * n + 0.35 * u));
        let wide = 1.0 + 0.26 * (1.0 - v).max(0.0) * (1.0 - v).max(0.0);
        let d = |k: f64| (u / k / wide) * (u / k / wide) + (v / k) * (v / k);
        // A foot of fallen rock on either side.
        (1.0 - d(o)).min(d(i) - 1.0)
    };
    if !s.free(c, (w * 1.16) as i64) {
        return;
    }
    s.mass(
        (c - reach, c + reach),
        (foot - (high * 1.3) as i64, foot),
        |st, x, r| {
            if edge(st, x, r) < 0.0 {
                return None;
            }
            let out = |dx: i64, dy: i64| edge(st, x + dx, r + dy) < 0.0;
            Some(match (out(-1, 0), out(1, 0), out(0, -1), out(0, 1)) {
                (true, _, true, _) | (_, true, _, true) => ('/', shade),
                (_, true, true, _) | (true, _, _, true) => ('\\', shade),
                (true, ..) | (_, true, ..) => ('|', shade),
                (_, _, true, _) => ('_', shade),
                (_, _, _, true) if r < foot => ('-', shade),
                _ => strata(st, x, r, (x - c) as f64 / w, shade * 0.76),
            })
        },
    );
    s.keep(
        (c - (w * 1.1) as i64, c + (w * 1.1) as i64),
        (foot - high as i64, foot + 1),
    );
}

/// A butte: sheer at the head, a skirt of rubble round its foot.
fn butte(s: &mut Stage, c: i64, foot: i64, (half, high): (f64, f64), shade: f64) {
    let (w, k) = (half * s.wide, c as u64 ^ 0xB77);
    let reach = (w * 2.3) as i64;
    let side = move |st: &Stage, r: i64| {
        let v = 1.0 - (foot - r) as f64 / high;
        let wall = 0.86 + 0.16 * st.wave(k, r as f64 * 0.24);
        w * (wall + 1.3 * smoothstep(0.5, 1.0, v) * smoothstep(0.5, 1.0, v))
    };
    s.mass(
        (c - reach, c + reach),
        (foot - (high * 1.1) as i64, foot),
        |st, x, r| {
            let u = (x - c) as f64;
            let side = side(st, r) * if u < 0.0 { 1.0 } else { 0.94 };
            let top =
                foot - high as i64 + ((st.wave(k ^ 1, x as f64 * 0.14) - 0.5) * high * 0.16) as i64;
            if u.abs() > side || r < top {
                return None;
            }
            let v = 1.0 - (foot - r) as f64 / high;
            let lean = v > 0.56;
            Some(if u.abs() > side - 1.0 {
                (
                    match (lean, u > 0.0) {
                        (false, _) => '|',
                        (_, true) => '\\',
                        _ => '/',
                    },
                    shade,
                )
            } else if r == top {
                ('_', shade)
            } else if v < 0.56 {
                // Cracks down the walls.
                let crack = (u * 0.14 + 40.0 + st.wave(k ^ 2, r as f64 * 0.12) * 2.0).fract();
                match st.h(x, r) {
                    h if crack < 0.16 && h < 0.84 => ('|', shade * 0.84),
                    h if u > 0.24 * w && h < 0.34 => (':', shade * 0.8),
                    h if v > 0.5 && h < 0.5 => ('_', shade * 0.8),
                    _ => DARK,
                }
            } else {
                match st.h(x, r) {
                    h if h < 0.1 + 0.24 * clamp01(u / w) => {
                        (if u > 0.0 { '\\' } else { '/' }, shade * 0.66)
                    }
                    h if h < 0.3 => ('.', shade * 0.6),
                    _ => DARK,
                }
            })
        },
    );
}

/// Windows of sky worn through red stone.
pub(super) fn rock_arches(s: &mut Stage) {
    sands(s);
    for (off, half, high) in [(0.09, 5.0, 8.0), (-0.3, 4.0, 7.0), (0.47, 8.0, 10.0)] {
        let (c, k) = (s.at(off), s.ctx.row_scale());
        let foot = s.row(0.02);
        if s.free(c, s.span(half)) {
            butte(s, c, foot, (half * k, high * k), 0.42);
        }
    }
    let k = s.ctx.row_scale();
    if s.tall {
        let (c, foot) = (s.at(0.24), s.row(0.16));
        stone_arch(s, c, foot, (11.0 * k, 27.0 * k), 0.34, 0.8);
    } else {
        let (c, foot) = (s.at(0.285), s.row(0.2));
        stone_arch(s, c, foot, (19.0 * k, 37.0 * k), 0.34, 0.8);
        let (c, foot) = (s.at(-0.43), s.row(0.14));
        stone_arch(s, c, foot, (11.0 * k, 16.0 * k), 0.46, 0.66);
    }
    s.scatter(
        26,
        70,
        (0.16, 1.0),
        &[SCRUB[0], SCRUB[1], SCRUB[2], STONES[0], STONES[1]],
        0.66,
    );
}

/// A crowd of spires, every one in stripes, caps on some.
pub(super) fn hoodoos(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.16,
            amp: 0.03,
            family: &crate::glyphs::RIDGE,
            ..HILLS
        },
        SAND,
    ]);
    let n = if s.tall { 34 } else { 64 };
    for i in 0..n {
        let t = i as f64 / n as f64;
        let off = s.h(i, 1) - 0.5;
        let c = s.at(off * 1.06);
        // Higher at the sides, so they stand round the group.
        let tall = (11.0 + 17.0 * s.h(i, 2)) * (0.66 + 0.5 * t) * (0.62 + 1.1 * off.abs());
        let (foot, high) = (s.row(0.02 + 0.34 * t * t), s.size(tall));
        let half = s.span(1.1 + 1.5 * s.h(i, 3) + 0.7 * t);
        if !s.free(c, half + 1) {
            continue;
        }
        let shade = 0.34 + 0.46 * t;
        let cap = s.h(i, 4) < 0.5;
        let key = i * 1000;
        let widths: Vec<f64> = (0..=high)
            .map(|d| {
                let v = d as f64 / high as f64;
                let knob = s.h(key + d / 2, 5) * 0.5 + 0.62;
                let head = if cap && v < 0.12 { 1.3 } else { 1.0 };
                half as f64 * (0.3 + 0.9 * v) * knob * head
                    + if cap && v < 0.12 { 1.0 } else { 0.0 }
            })
            .collect();
        s.form(
            c,
            (foot - high, foot),
            shade,
            |v| widths[((v * high as f64).round() as usize).min(high as usize)],
            |st, u, v, c, r| {
                let band = st.h((r + (c / 9)) / 2, 77);
                match st.h(c, r) {
                    _ if cap && v < 0.1 => ('#', shade * 0.8),
                    _ if band < 0.24 => ('=', shade * 0.76),
                    _ if band < 0.44 => ('-', shade * 0.66),
                    h if h < Stage::round(u) => (':', shade * 0.8),
                    _ => DARK,
                }
            },
        );
        s.keep((c - half, c + half), (foot - 3, foot));
    }
    s.scatter(
        34,
        70,
        (0.3, 1.0),
        &[SCRUB[0], SCRUB[1], SCRUB[2], STONES[0], STONES[1]],
        0.66,
    );
}

const BIG_TENT: &[&str] = &[
    r"            |~                      |~             ",
    r"            |                       |              ",
    r"           /|\_                   _/|\             ",
    r"         _/ | '-._             _.-' | \_           ",
    r"       _/#  |#   #'-._______.-'#   #|  #\_         ",
    r"     _/ #   | #   #   #   #   #   # |   # \_       ",
    r"   _/  #    |  #   #   #  #  #   #  |    #  \_     ",
    r" _/___#_____|___#___#___#_#_#___#___|_____#___\_   ",
    r"/|  |   |  ||  |  /|####   ####|\  |   |   |  |\   ",
    r" |  |   |  ||  | / |####   ####| \ |   |   |  | \  ",
    r" |  |   |  ||  |/  |####   ####|  \|   |   |  |  \ ",
    r"_|__|___|__||__|___|####___####|___|___|___|__|___\",
];
const SMALL_TENT: &[&str] = &[
    r"        |~       ",
    r"       /|\       ",
    r"     _/#|#\_     ",
    r"   _/#  |  #\_   ",
    r" _/#____|____#\_ ",
    r" |  |  /##\ |  | ",
    r" |  | /####\|  | ",
    r"_|__|/_####_\__|_",
];
const CAMEL: &[&str] = &[
    r"   __                   ",
    r" _/o \        __        ",
    r"<____ |     _/  \_      ",
    r"    | |  __/##==##\__   ",
    r"    \ \_/  #======#  \_ ",
    r"     \___   '----'  __|\",
    r"         |  |---|  |   '",
    r"         |  |   |  |    ",
    r"         |  |   |  |    ",
    r"         |_ |_  |_ |_   ",
];
const CAMEL_DOWN: &[&str] = &[
    r"   __                 ",
    r" _/o \       __       ",
    r"<____ |    _/  \_     ",
    r"    | |___/ #==# \_   ",
    r"    \__    #====#  \. ",
    r"  ____/_____________/ ",
];

/// Striped tents under the stars, lamps and carpets, camels at rest.
pub(super) fn desert_camp(s: &mut Stage) {
    sands(s);
    for i in 0..6 {
        let off = [-0.47, 0.49, 0.1, -0.4, 0.455, -0.5][i as usize];
        let (c, foot, h) = (
            s.at(off),
            s.row(0.04 + 0.02 * i as f64),
            s.size(13.0 + 9.0 * s.h(i, 1)),
        );
        if s.free(c, 9) {
            s.palm(c, foot, h, s.h(i, 2) - 0.5, 0.54);
        }
    }
    let tents: &[(f64, f64, &[&str])] = if s.tall {
        &[(0.2, 0.2, SMALL_TENT), (-0.36, 0.14, SMALL_TENT)]
    } else {
        &[
            (0.13, 0.13, SMALL_TENT),
            (-0.42, 0.18, SMALL_TENT),
            (0.32, 0.26, BIG_TENT),
        ]
    };
    for &(off, t, shape) in tents {
        let (c, r) = (s.at(off), s.row(t));
        let half = shape[0].len() as i64 / 2;
        if s.big && s.put(shape, c, r, 0.82, "") {
            // Lit from inside: the way in, not the stripes.
            let light = if s.lit { ('#', 0.96) } else { (':', 0.4) };
            for dy in 0..4 {
                for x in -5..=5i64 {
                    let inner = if shape.len() > 9 {
                        x.abs() > 1
                    } else {
                        x.abs() < 3 && dy < 3
                    };
                    if inner && s.h(c + x, r - dy) < 0.8 {
                        s.dot(c + x, r - dy, light);
                    }
                }
            }
            s.keep(
                (c - half - 1, c + half + 1),
                (r - shape.len() as i64, r + 1),
            );
        }
    }
    // A carpet and a fire before the big tent.
    let (c, r) = (s.at(if s.tall { 0.2 } else { 0.3 }), s.row(0.48));
    if s.big && s.free(c, 16) {
        for y in 0..4i64 {
            for x in -15 - y..=15 + y {
                let m = match (y, x.rem_euclid(6)) {
                    (0 | 3, _) => ('=', 0.7),
                    (_, 0) => ('X', 0.7),
                    (_, 3) => ('o', 0.6),
                    _ => ('-', 0.44),
                };
                s.dot(c + x, r + y, m);
            }
        }
        s.keep((c - 20, c + 20), (r, r + 4));
    }
    for (off, t, h) in [
        (0.18, 0.2, 9.0),
        (0.455, 0.36, 10.0),
        (-0.33, 0.24, 9.0),
        (0.15, 0.6, 12.0),
    ] {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.open(c, r, 2, 3) {
            s.lamp(c, r, h, 0.76);
            s.keep((c - 2, c + 2), (r - h, r));
        }
    }
    for (off, t, shape, back) in [
        (0.17, 0.82, CAMEL, false),
        (0.4, 0.74, CAMEL_DOWN, true),
        (-0.4, 0.6, CAMEL, true),
        (-0.36, 0.94, CAMEL_DOWN, false),
    ] {
        let (c, r) = (s.at(off), s.row(t));
        let shape = s.facing(shape, back);
        if s.big && s.open(c, r, 12, 10) && s.put(&strs(&shape), c, r, 0.88, "") {
            s.keep((c - 13, c + 13), (r - 10, r + 1));
        }
    }
    s.scatter(20, 70, (0.3, 1.0), &[SCRUB[0], SCRUB[2], STONES[1]], 0.6);
}

/// A false front with its porch: `kind` says what it has on it.
fn front(s: &mut Stage, c: i64, foot: i64, (half, high): (i64, i64), kind: i64, shade: f64) {
    if !s.free(c, half + 1) {
        return;
    }
    let (c0, c1, top) = (c - half, c + half, foot - high);
    // Boards across, some gone.
    s.mass((c0, c1), (top, foot), |st, x, r| {
        Some(if x == c0 || x == c1 {
            ('|', shade)
        } else if r == top {
            ('_', shade)
        } else if r == top + 1 && kind != 1 {
            ('=', shade * 0.8)
        } else if r.rem_euclid(2) == 0 && st.h(x / 5, r) < 0.62 {
            ('_', shade * 0.5)
        } else if st.h(x, r) < 0.02 {
            ('#', shade * 0.5)
        } else {
            DARK
        })
    });
    match kind {
        // A stepped head, a gable, a sign.
        0 => {
            for d in 1..3i64 {
                let w = half * (3 - d) / 4;
                for x in -w..=w {
                    s.dot(
                        c + x,
                        top - d,
                        (
                            if x.abs() == w {
                                '|'
                            } else if d == 2 {
                                '_'
                            } else {
                                ' '
                            },
                            shade,
                        ),
                    );
                }
            }
            s.hide(c - half / 2, c + half / 2, top - 2);
        }
        1 => s.roof((c0, c1), top, (half * 2 / 5).max(2), shade, '-'),
        _ => (),
    }
    let board = (half * 3 / 5).max(3);
    for x in -board..=board {
        for y in 0..3i64 {
            let m = match (y, x.abs() == board) {
                (1, true) => ('|', shade),
                (1, _) => (['~', '=', '~', ' '][(x.rem_euclid(4)) as usize], shade),
                _ => ('-', shade),
            };
            s.dot(c + x, top + 3 + y, m);
        }
    }
    // The porch roof on posts, doors and windows under it.
    let porch = foot - s.size(8.0);
    for x in c0 - 1..=c1 + 1 {
        s.dot(x, porch, ('=', shade));
        s.dot(
            x,
            porch + 1,
            (if x % 2 == 0 { '\'' } else { ' ' }, shade * 0.6),
        );
        s.dot(x, foot, ('=', shade * 0.9));
    }
    for x in [c0, c, c1] {
        for r in porch + 1..foot {
            s.dot(x, r, ('|', shade));
        }
    }
    let lit = s.lit && kind == 0;
    for (from, to) in [(c0 + 2, c - 2), (c + 2, c1 - 2)] {
        for x in from..=to {
            for r in porch + 3..foot - 2 {
                let frame = x == from || x == to || r == porch + 3 || r == foot - 3;
                let m = if frame {
                    (if x == from || x == to { '|' } else { '-' }, shade * 0.9)
                } else if (x + r) % 5 == 0 {
                    ('/', if lit { 0.96 } else { shade * 0.7 })
                } else {
                    (
                        if lit { '#' } else { '.' },
                        if lit { 0.9 } else { shade * 0.4 },
                    )
                };
                s.dot(x, r, m);
            }
        }
    }
    s.keep((c0 - 1, c1 + 1), (top, foot + 1));
}

const TUMBLEWEED: &[&str] = &[r" .@%&. ", r"%&*%@&%", r"&%@&*%&", r" '&%&' "];
const WAGON: &[&str] = &[
    r"     _.---------._     ",
    r"   .' |   |   |   '.   ",
    r"  /   |   |   |     \  ",
    r" |____|___|___|______| ",
    r" |===================|-",
    r"  \_______________ _/  ",
    r"   /.-'-.\   /.-'-.\   ",
    r"   |  X  |   |  X  |   ",
    r"   '.___.'   '.___.'   ",
];
const WATER_TOWER: &[&str] = &[
    r"      _/^\_      ",
    r"   _/'  |  '\_   ",
    r"  /_____|_____\  ",
    r"  |=|=|=|=|=|=|  ",
    r"  | | | | | | |  ",
    r"  |=|=|=|=|=|=|  ",
    r"  |_|_|_|_|_|_|  ",
    r" '-.---------.-' ",
    r"   |\   |   /|   ",
    r"   | \  |  / |   ",
    r"   |  \ | /  |   ",
    r"  |    \|/    |  ",
    r"  |    /|\    |  ",
    r"  |   / | \   |  ",
    r" |   /  |  \   | ",
    r" |  /   |   \  | ",
    r" | /    |    \ | ",
    r"_|/_____|_____\|_",
];

/// One street of boards with nobody in it, tumbleweed going by.
pub(super) fn ghost_town(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.1,
            amp: 0.05,
            family: &crate::glyphs::RIDGE,
            ..HILLS
        },
        SAND,
    ]);
    let (c, r, h) = (s.at(0.49), s.row(0.05), s.size(24.0));
    if s.free(c, 9) {
        wind_pump(s, c, r, h, 0.5);
    }
    if s.big {
        let (c, r) = (s.at(-0.34), s.row(0.06));
        s.put(WATER_TOWER, c, r, 0.56, "");
    }
    // The fronts, side by side.
    let fronts: &[(f64, f64, f64, i64)] = if s.tall {
        &[(0.3, 7.6, 21.0, 0), (-0.43, 6.0, 17.0, 2)]
    } else {
        &[
            (0.1, 4.0, 15.0, 2),
            (0.175, 6.0, 20.0, 1),
            (0.285, 8.0, 23.0, 0),
            (0.405, 6.4, 18.0, 2),
            (0.495, 5.0, 21.0, 1),
            (-0.43, 6.0, 20.0, 0),
            (-0.52, 5.0, 16.0, 2),
        ]
    };
    for (i, &(off, half, high, kind)) in fronts.iter().enumerate() {
        let foot = s.row(0.2 + 0.02 * (i % 2) as f64);
        let (half, high) = (s.span(half) * 94 / 100, s.size(high));
        let c = if s.tall {
            s.beside(off, half + 1)
        } else {
            s.at(off)
        };
        front(s, c, foot, (half, high), kind, 0.74);
    }
    // Ruts along the street.
    for c in 0..s.cols {
        for (k, t) in [0.42, 0.47, 0.6, 0.66].into_iter().enumerate() {
            let r = s.row(t) + ((s.wave(k as u64, c as f64 * 0.02) - 0.5) * 3.0) as i64;
            if s.h(c, r) < 0.7 {
                s.faint(c, r, (if k % 2 == 0 { '-' } else { '.' }, 0.4));
            }
        }
    }
    if s.big {
        for (off, t, shape) in [
            (0.2, 0.7, WAGON),
            (0.37, 0.56, TUMBLEWEED),
            (0.12, 0.52, TUMBLEWEED),
            (-0.38, 0.7, TUMBLEWEED),
            (0.43, 0.96, CACTI[0]),
            (0.31, 0.9, SKULL),
            (-0.45, 0.98, CACTI[0]),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, shape.len() as i64) && s.put(shape, c, r, 0.84, "") {
                s.keep((c - half, c + half), (r - shape.len() as i64, r));
            }
        }
    }
    s.scatter(
        22,
        70,
        (0.4, 1.0),
        &[SCRUB[0], SCRUB[1], SCRUB[2], STONES[1]],
        0.62,
    );
}

/// A clay house: walls a little in toward the top, beam ends under the
/// roof.
fn adobe(s: &mut Stage, c: i64, foot: i64, (half, high): (i64, i64), shade: f64, door: bool) {
    let lit = s.lit;
    let key = c * 7 + foot;
    s.mass((c - half, c + half), (foot - high, foot), |st, x, r| {
        let (u, y) = (x - c, r - foot + high);
        // Soft corners.
        if y == 0 && u.abs() > half - 2 {
            return None;
        }
        Some(if u.abs() == half {
            ('|', shade)
        } else if y == 0 {
            ('_', shade)
        } else if y == 3 && (u + half).rem_euclid(5) == 2 && high > 6 {
            ('o', shade * 0.9)
        } else if u > half * 6 / 10 && st.h(x, r) < 0.5 {
            (':', shade * 0.5)
        } else if st.h(x, r) < 0.02 {
            ('.', shade * 0.6)
        } else {
            DARK
        })
    });
    let (w, h) = ((half / 5).max(1), (high / 4).max(1));
    for k in 0..(half / 5).clamp(1, 3) {
        let x = c - half * 6 / 10 + k * half * 6 / 10;
        if door && k == 1 {
            continue;
        }
        let y = foot - high * 5 / 9;
        for a in 0..=w {
            for b in 0..h {
                let on = lit && s.h(key, k) < 0.66;
                s.dot(
                    x + a,
                    y + b,
                    if on { ('#', 0.98) } else { ('#', shade * 0.5) },
                );
            }
        }
    }
    if door {
        let (w, h) = ((half / 6).max(1), (high / 2).max(2));
        for b in 0..h {
            for a in -w..=w {
                let m = if a.abs() == w {
                    ('|', shade)
                } else {
                    (':', shade * 0.6)
                };
                s.dot(c + a, foot - b, m);
            }
        }
        for a in -w..=w {
            s.dot(c + a, foot - h, ('_', shade));
        }
    }
}

const OVEN: &[&str] = &[
    r"   _.-._   ",
    r" .'     '. ",
    r"/   .-.   \",
    r"|  /###\  |",
    r"|__|###|__|",
];
const POTS: [&[&str]; 2] = [&[r" ._. ", r"/~~~\", r"\_=_/"], &[r" _ ", r"/=\", r"\_/"]];

/// Clay houses one on another, ladders from roof to roof.
pub(super) fn adobe_village(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.15,
            ..PEAKS
        },
        Layer {
            base: -0.05,
            ..HILLS
        },
        SAND,
    ]);
    let build = |s: &mut Stage, c: i64, foot: i64, floors: i64, width: f64, shade: f64| {
        let wide = s.span(width);
        let high = s.size(7.4);
        let mut from = foot;
        for f in 0..floors {
            let left = c - wide + f * wide / (floors + 1);
            let right = c + wide - f * wide / (floors + 2) - (s.h(c, f) * 6.0) as i64;
            let mut x = left;
            let mut k = 0;
            while x < right - 7 {
                let half = (s.span(3.6 + 2.0 * s.h(x, f))).min((right - x) / 2);
                let up = high + (s.h(x, f + 9) * 2.6) as i64;
                adobe(
                    s,
                    x + half,
                    from,
                    (half, up),
                    shade - 0.05 * f as f64,
                    f == 0 && k % 2 == 0,
                );
                x += half * 2;
                k += 1;
            }
            // A ladder up to the next roof, its poles well over it.
            let at = left + (right - left) * (3 + 4 * (f % 2)) / 10;
            let lean = if f % 2 == 0 { 1 } else { -1 };
            for d in 0..high + 4 {
                for g in [0, 3] {
                    s.dot(at + lean * d / 4 + g, from - d, ('|', shade + 0.12));
                }
                if d % 2 == 0 {
                    for g in 1..3 {
                        s.dot(at + lean * d / 4 + g, from - d, ('=', shade + 0.1));
                    }
                }
            }
            from -= high;
        }
        s.keep((c - wide - 1, c + wide + 1), (from - 4, foot + 1));
    };
    let foot = s.row(0.2);
    if s.tall {
        s.fit(0.26, 15.0, |s, c| build(s, c, foot, 4, 15.0, 0.8));
        s.fit(-0.42, 7.0, |s, c| build(s, c, foot, 2, 7.0, 0.64));
    } else {
        s.fit(0.285, 26.0, |s, c| build(s, c, foot, 4, 26.0, 0.8));
        s.fit(-0.44, 11.0, |s, c| build(s, c, foot - 2, 3, 11.0, 0.7));
    }
    if s.big {
        for (off, t, shape) in [
            (0.16, 0.46, OVEN),
            (0.42, 0.52, OVEN),
            (0.25, 0.4, POTS[0]),
            (0.29, 0.44, POTS[1]),
            (-0.39, 0.5, OVEN),
            (-0.33, 0.44, POTS[0]),
            (0.34, 0.92, CACTI[0]),
            (-0.46, 0.94, CACTI[0]),
            (0.13, 0.94, CACTI[1]),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, shape.len() as i64) && s.put(shape, c, r, 0.84, "#") {
                s.keep((c - half, c + half), (r - shape.len() as i64, r));
            }
        }
    }
    s.scatter(
        30,
        70,
        (0.3, 1.0),
        &[SCRUB[0], SCRUB[1], SCRUB[2], STONES[0], STONES[1]],
        0.62,
    );
}

const PICKUP: &[&str] = &[
    r"           ______        ",
    r"          /|    |        ",
    r"  _______/_|____|_______ ",
    r" |o  ____  |   -| ____ | ",
    r" |__/ __ \_|____|/ __ \|=",
    r"    \'--'/       \'--'/  ",
];

/// Towers of rock over a plain, a road straight to them.
pub(super) fn buttes(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.05,
            amp: 0.02,
            family: &crate::glyphs::RIDGE,
            ..HILLS
        },
        SAND,
    ]);
    let k = s.ctx.row_scale();
    let foot = s.row(0.05);
    let all: &[(f64, f64, f64)] = if s.tall {
        &[(0.3, 9.0, 24.0), (-0.42, 6.0, 15.0)]
    } else {
        &[
            (0.065, 3.0, 13.0),
            (-0.3, 3.4, 10.0),
            (-0.45, 9.0, 27.0),
            (0.24, 8.0, 34.0),
            (0.37, 2.6, 25.0),
            (0.47, 11.0, 29.0),
        ]
    };
    for &(off, half, high) in all {
        let c = s.at(off);
        if s.free(c, s.span(half)) {
            butte(s, c, foot, (half * k, high * k), 0.46 + 0.01 * high);
        }
    }
    // The road, its middle line broken.
    let (from, to, r1) = (s.at(0.13), s.at(0.17), s.rows);
    let first = s.row(0.05);
    s.way(
        (from, first, 0.7),
        (to, r1, 40.0),
        0.0,
        0.76,
        |st, u, t, c, r| {
            if u.abs() < 0.024 + 0.05 * (1.0 - t) && (30.0 / (0.08 + t)) as i64 % 3 != 0 {
                ('|', 0.8)
            } else if st.h(c, r) < 0.02 {
                ('.', 0.4)
            } else {
                DARK
            }
        },
    );
    let (way, half) = (s.side as i64, s.span(24.0));
    s.keep(((to - half).min(to), to + half), (s.row(0.3), r1));
    if s.big {
        let car = s.facing(PICKUP, false);
        let (c, r) = (s.at(0.37), s.row(0.6));
        s.put(&strs(&car), c, r, 0.86, "");
        s.keep((c - 13, c + 13), (r - 6, r));
        let _ = way;
        for (off, t) in [(0.47, 0.9), (-0.42, 0.56), (-0.34, 0.94), (0.44, 0.4)] {
            let (c, r) = (s.at(off), s.row(t));
            if s.open(c, r, 6, 9) {
                s.put(CACTI[0], c, r, 0.8, "");
                s.keep((c - 6, c + 6), (r - 9, r));
            }
        }
    }
    s.scatter(
        44,
        70,
        (0.14, 1.0),
        &[SCRUB[0], SCRUB[1], SCRUB[2], STONES[1], CACTI[2]],
        0.62,
    );
}

/// A temple front cut into the wall of a canyon: two storeys of columns, a
/// round tower between broken gables.
pub(super) fn rock_temple(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.06,
            ..HILLS
        },
        SAND,
    ]);
    let (half, foot) = (s.span(15.0), s.row(0.18));
    let c = s.beside(if s.tall { 0.2 } else { 0.28 }, half);
    let way = s.side as i64;
    // The cliff it is cut into, in one piece with the open side.
    let (head, from) = (s.row(-0.84), c - way * (half + s.span(5.0)));
    s.mass((0, s.cols - 1), (0, foot), |st, x, r| {
        let down = (r - head) as f64;
        let edge = from - way * (down * 0.05 + (st.wave(3, r as f64 * 0.13) - 0.5) * 12.0) as i64;
        let inside = (x - edge) * way;
        let top = head + ((st.wave(4, x as f64 * 0.05) - 0.5) * 12.0) as i64;
        if inside < 0 || r < top {
            return None;
        }
        Some(if inside == 0 {
            ('|', 0.7)
        } else if r == top {
            ('_', 0.7)
        } else {
            let seam = (x as f64 * 0.07 + st.wave(6, r as f64 * 0.07) * 3.0).fract();
            if seam < 0.05 {
                ('|', 0.44)
            } else {
                strata(st, x, r, 0.2, 0.5)
            }
        })
    });
    // The other wall, near the group's side.
    let far = s.at(-0.37);
    let low = s.row(-0.4);
    s.mass((0, s.cols - 1), (0, s.row(0.14)), |st, x, r| {
        let edge = far
            + way * ((r - low) as f64 * 0.12 + (st.wave(8, r as f64 * 0.13) - 0.5) * 12.0) as i64;
        let inside = (edge - x) * way;
        let top = low + ((st.wave(9, x as f64 * 0.05) - 0.5) * 12.0) as i64;
        (inside >= 0 && r >= top).then(|| match inside {
            0 => ('|', 0.6),
            _ if r == top => ('_', 0.6),
            _ => strata(st, x, r, 0.3, 0.42),
        })
    });
    // The front, cut back: bare stone, then what stands on it.
    let (low, high) = (s.size(17.0), s.size(16.0));
    let mid = foot - low;
    let top = mid - high;
    s.mass(
        (c - half, c + half),
        (top - s.size(4.0), foot),
        |_, x, r| {
            let edge = (x - c).abs() == half || r == top - 4;
            Some(if edge {
                (if r == top - 4 { '_' } else { '|' }, 0.66)
            } else {
                DARK
            })
        },
    );
    let column = |s: &mut Stage, x: i64, r0: i64, r1: i64| {
        for r in r0..=r1 {
            s.dot(x - 1, r, ('|', 0.92));
            s.dot(x, r, (if r % 3 == 0 { ':' } else { ' ' }, 0.5));
            s.dot(x + 1, r, ('|', 0.92));
        }
        for d in -2..=2i64 {
            s.dot(x + d, r0, ('=', 0.95));
            s.dot(x + d, r1, ('=', 0.95));
        }
        for d in [-2, 2] {
            s.dot(x + d, r0 + 1, ('\'', 0.9));
        }
    };
    let beam = |s: &mut Stage, x0: i64, x1: i64, r: i64| {
        for x in x0..=x1 {
            s.dot(x, r, ('_', 0.92));
            s.dot(x, r + 1, (if x % 3 == 0 { '#' } else { '=' }, 0.8));
        }
    };
    // Below: six columns, a gable over the middle four, a tall door.
    beam(s, c - half + 1, c + half - 1, mid);
    let step = (half * 2 - 6) / 5;
    for i in 0..6 {
        let x = c - half + 3 + i * step;
        column(s, x, mid + 2, foot);
    }
    let door = (step / 2 - 1).max(2);
    let on = s.lit;
    for r in mid + 5..=foot {
        for x in -door..=door {
            let m = if x.abs() == door {
                ('|', 0.94)
            } else if r == mid + 5 {
                ('_', 0.94)
            } else if on {
                ('#', if (r + x) % 2 == 0 { 0.98 } else { 0.8 })
            } else {
                ('#', 0.5)
            };
            s.dot(c + x, r, m);
        }
    }
    for d in [-2, -1, 1, 2] {
        let x = c + d * step;
        for r in mid + 7..=mid + 10 {
            for k in -1..=1i64 {
                let g = if r == mid + 7 {
                    '^'
                } else if k == 0 {
                    ' '
                } else {
                    '|'
                };
                s.dot(x + k, r, (g, 0.7));
            }
        }
    }
    // Above: half a gable to each side, and a round tower between.
    for d in [-1i64, 1] {
        let (inner, outer) = (c + d * (step + 2), c + d * (half - 2));
        for x in [inner + d, outer - d] {
            column(s, x, top + 5, mid - 1);
        }
        beam(s, inner.min(outer), inner.max(outer), top + 3);
        let n = (outer - inner).abs().max(1);
        for k in 0..=n {
            s.dot(
                outer - d * k,
                top + 2 - k * 4 / n,
                (if d > 0 { '\\' } else { '/' }, 0.9),
            );
        }
        for r in top - 1..top + 3 {
            s.dot(inner, r, ('|', 0.9));
        }
    }
    let round = (step * 7 / 10).max(3);
    for x in [-round, 0, round] {
        column(s, c + x, top + 5, mid - 1);
    }
    beam(s, c - round - 2, c + round + 2, top + 3);
    let cone = s.size(5.0);
    s.form(
        c,
        (top + 3 - cone, top + 2),
        0.94,
        |v| (round + 2) as f64 * v * (0.6 + 0.4 * v),
        |_, u, _, _, _| if u > 0.2 { (':', 0.7) } else { DARK },
    );
    for (d, row) in ["/o\\", "\\_/", " ^ "].iter().enumerate() {
        for (x, g) in row.chars().enumerate() {
            s.dot(c - 1 + x as i64, top + 2 - cone - [2, 1, 3][d], (g, 0.95));
        }
    }
    // Steps down to the sand.
    for i in 0..3 {
        for x in -half * 5 / 8 - i * 3..=half * 5 / 8 + i * 3 {
            s.dot(c + x, foot + 1 + i, (if i == 2 { '_' } else { '=' }, 0.76));
        }
    }
    s.keep((c - half - 2, c + half + 2), (0, foot + 4));
    if s.big {
        for d in [-1, 1] {
            let (x, r, h) = (c + d * (half * 5 / 8 + 14), foot + 4, s.size(8.0));
            if s.free(x, 4) {
                s.lamp(x, r, h, 0.8);
            }
        }
        for (off, t, shape, back) in [
            (0.14, 0.66, CAMEL, false),
            (0.4, 0.7, CAMEL_DOWN, true),
            (-0.4, 0.76, CAMEL, true),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            if s.open(c, r, 12, 10) && s.put(&strs(&shape), c, r, 0.88, "") {
                s.keep((c - 13, c + 13), (r - 10, r + 1));
            }
        }
    }
    s.scatter(
        34,
        70,
        (0.26, 1.0),
        &[SCRUB[0], SCRUB[2], STONES[0], STONES[1]],
        0.62,
    );
}

const AMMONITE: &[&str] = &[
    r"      _.---._       ",
    r"   .'\ | | /-'.     ",
    r"  /-  .---.  -\\    ",
    r" |-  / .-. \  -|    ",
    r" |- | | o | | -|    ",
    r" |-  \ '-' /  /     ",
    r"  \-  '---' -/__.-, ",
    r"   '-./_|_\_|__|__/ ",
];
const JAWS: &[&str] = &[
    r"                _.-------.__            ",
    r"           _.-''  .--.      '-._        ",
    r"      _.-''      / @@ \   .-.   '.      ",
    r"  _.-'  .       '._@@_.'  \_/     \__   ",
    r" /  o                          _.-'  |  ",
    r" '-v-v-v-v-v-v-v--.__        .'  .--'   ",
    r"                     '-.    /   |       ",
    r" .-^-^-^-^-^-^-^-.__    '--'    |       ",
    r"  '-.               '-._       /        ",
    r"     '--.___            '----''         ",
    r"            ''--.___________/           ",
];
const DIG: &[&str] = &[
    r"     ____________     ",
    r"   /            / \   ",
    r"  /____________/___\  ",
    r"  |  |      |  |   |  ",
    r"  |  |      |  |   |  ",
    r" _|__|______|__|___|_ ",
];

/// Ribs as high as a house, a skull, shells curled in the stone.
pub(super) fn fossils(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.12,
            amp: 0.05,
            family: &crate::glyphs::RIDGE,
            ..HILLS
        },
        SAND,
    ]);
    let way = s.side as i64;
    let (head, tail) = if s.tall { (0.1, 0.5) } else { (0.17, 0.5) };
    let foot = s.row(0.3);
    let span = (s.at(tail) - s.at(head)).abs() as f64;
    let start = s.at(head);
    let n = 9;
    // The backbone over it all, a rib down on each side from every joint.
    let spine = |t: f64, s: &Stage| {
        let high = s.size(25.0) as f64;
        (
            start as f64 + way as f64 * span * t,
            foot as f64
                - high * (0.42 + 0.58 * (1.0 - (2.2 * t - 0.84) * (2.2 * t - 0.84)).max(0.0)),
        )
    };
    for near in [false, true] {
        for i in 0..n {
            let t = 0.1 + 0.8 * i as f64 / n as f64;
            let (x, y) = spine(t, s);
            let long = foot as f64 + if near { 2.0 } else { -2.0 } - y;
            let out = long * 0.34 * s.wide * if near { 1.0 } else { 0.55 } * way as f64;
            let shade = if near { 0.94 } else { 0.5 };
            let broken = near && s.h(i, 3) < 0.2;
            let end = if broken { 0.5 } else { 1.0 };
            for k in 0..=i64::from(near) {
                s.curve(shade, |v| {
                    let v = v * end;
                    let bow = (1.0 - (2.0 * v - 1.0) * (2.0 * v - 1.0)).max(0.0);
                    (x + k as f64 + out * bow, y + long * v)
                });
            }
        }
        if !near {
            let joints = (span * 0.5) as i64;
            for i in 0..joints {
                let (x, y) = spine(i as f64 / joints as f64, s);
                let (c, r) = (x as i64, y as i64);
                s.dot(c, r, (if i % 2 == 0 { 'O' } else { '=' }, 0.94));
                s.dot(c, r - 1, (if i % 2 == 0 { '^' } else { ' ' }, 0.9));
                s.hide(c, c, r - 1);
            }
        }
    }
    let end = start + way * (span as i64);
    s.keep(
        (start.min(end) - 4, start.max(end) + 4),
        (foot - 27, foot + 4),
    );
    if s.big {
        for (off, t, shape, back) in [
            (if s.tall { 0.1 } else { 0.25 }, 0.76, JAWS, false),
            (-0.42, 0.54, AMMONITE, false),
            (0.44, 0.9, AMMONITE, true),
            (-0.42, 0.14, DIG, false),
            (-0.33, 0.92, AMMONITE, true),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
            if s.open(c, r, half, high) && s.put(&strs(&shape), c, r, 0.9, "") {
                s.keep((c - half, c + half), (r - high, r + 1));
            }
        }
    }
    // Pegs and string round the dig.
    let (a, b, r) = (s.at(0.11), s.at(0.5), s.row(0.4));
    for c in a.min(b)..=a.max(b) {
        if s.free(c, 1) {
            let peg = c.rem_euclid(13) == 0;
            s.faint(
                c,
                r,
                (if peg { '|' } else { '-' }, if peg { 0.8 } else { 0.36 }),
            );
            if peg {
                s.dot(c, r - 1, ('!', 0.8));
            }
        }
    }
    s.scatter(
        40,
        70,
        (0.3, 1.0),
        &[STONES[0], STONES[1], SCRUB[2], &["o=o"], &[".@."], TUFTS[2]],
        0.62,
    );
}

const STATION: &[&str] = &[
    r"                                      ___________________ ",
    r"  __________________________________ |  ~~~~~~~~~~~~~~~  |",
    r" /__________________________________\|___________________|",
    r" |__________________________________||                   |",
    r"    ||                    ||         |  ______   ______  |",
    r"    ||                    ||         | |######| |######| |",
    r"    ||   .-.        .-.   ||         | |######| |######| |",
    r"    ||  |o o|      |o o|  ||         | '------' '------' |",
    r"    ||  |===|.     |===|. ||         |  ____   ________  |",
    r"    ||  |   |_|    |   |_|||         | |    | |########| |",
    r"    ||  |___|      |___|  ||         | |   o| |########| |",
    r" ___||__|___|______|___|__||_________|_|____|_|________|_|",
];
const SIGN: &[&str] = &[
    r"  .-------.  ",
    r" /  \ | /  \ ",
    r"|  - \*/ -  |",
    r" \  / | \  / ",
    r"  '-------'  ",
    r"     | |     ",
    r"  .--| |--.  ",
    r"  |~~~ ~~~|  ",
    r"  '--| |--'  ",
    r"     | |     ",
    r"     | |     ",
    r"     | |     ",
    r"     | |     ",
    r"     | |     ",
    r"     | |     ",
    r"     | |     ",
    r"     | |     ",
];
const OLD_CAR: &[&str] = &[
    r"         _________            ",
    r"       /'   |    '\.          ",
    r" _____/_____|_______\________ ",
    r"|o        - |     -   |     o|",
    r"|___.---.___|_______.---.___=|",
    r"    | o |           | o |     ",
    r"    '---'           '---'     ",
];

/// A filling station on a long road, its sign the tallest thing for miles.
pub(super) fn desert_road(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.07,
            amp: 0.05,
            family: &crate::glyphs::RIDGE,
            ..HILLS
        },
        SAND,
    ]);
    let (r0, r1) = (s.row(0.46), s.row(0.74));
    // The road along the front, from side to side.
    for c in 0..s.cols {
        for r in r0..=r1 {
            let m = if r == r0 || r == r1 {
                ('=', 0.76)
            } else if r == (r0 + r1) / 2 && c.rem_euclid(14) < 8 {
                ('=', 0.84)
            } else if s.h(c, r) < 0.02 {
                ('.', 0.4)
            } else {
                DARK
            };
            s.dot(c, r, m);
        }
    }
    s.keep((0, s.cols), (r0 - 1, r1 + 1));
    // Poles and wires far along it.
    let (foot, tall) = (s.row(0.1), s.size(15.0));
    let gap = s.span(21.0).max(8);
    for k in -1..=s.cols / gap {
        let c = k * gap + gap / 2;
        for w in 0..2 {
            s.rope(
                (c, foot - tall + 1 + w * 2),
                (c + gap, foot - tall + 1 + w * 2),
                2.2,
                0.34,
                |st, c, r| st.hide(c, c, r),
            );
        }
    }
    for k in 0..=s.cols / gap {
        let c = k * gap + gap / 2;
        if s.free(c, 3) {
            for r in foot - tall..=foot {
                s.dot(c, r, ('|', 0.6));
            }
            for d in [1, 3] {
                for x in -2..=2 {
                    s.dot(
                        c + x,
                        foot - tall + d,
                        (if x == 0 { '+' } else { '-' }, 0.6),
                    );
                }
            }
            s.hide(c - 2, c + 2, foot - tall);
        }
    }
    if s.big {
        let (c, r) = (s.beside(if s.tall { 0.14 } else { 0.25 }, 29), s.row(0.4));
        let station = s.facing(STATION, false);
        if s.put(&strs(&station), c, r, 0.84, "#") {
            s.keep((c - 29, c + 29), (r - 12, r + 1));
            let light = if s.lit { 0.96 } else { 0.4 };
            for x in -7..7 {
                s.dot(c - s.side as i64 * 11 + x * 2, r - 8, ('\'', light));
            }
        }
        let (c, r) = (s.at(0.44), s.row(0.4));
        if s.open(c, r, 6, 6) && s.put(SIGN, c, r, 0.94, "*") {
            s.keep((c - 7, c + 7), (r - 17, r + 1));
        }
        let (c, r) = (s.at(0.4), s.row(0.64));
        let car = s.facing(OLD_CAR, false);
        s.put(&strs(&car), c, r, 0.94, "o");
        for (off, t, shape) in [
            (-0.4, 0.34, CACTI[0]),
            (0.15, 0.98, CACTI[0]),
            (0.46, 0.99, CACTI[1]),
            (-0.47, 0.28, CACTI[1]),
            (0.33, 0.96, SKULL),
            (-0.35, 0.99, CACTI[2]),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, shape.len() as i64) && s.put(shape, c, r, 0.8, "") {
                s.keep((c - half, c + half), (r - shape.len() as i64, r));
            }
        }
    }
    s.scatter(
        40,
        70,
        (0.14, 1.0),
        &[SCRUB[0], SCRUB[1], SCRUB[2], STONES[1]],
        0.6,
    );
}

/// Onion domes and slim towers over a pool, lamps in every arch.
pub(super) fn sand_palace(s: &mut Stage) {
    sands(s);
    let (off, half) = if s.tall { (0.2, 18.0) } else { (0.27, 23.0) };
    s.fit(off, half, |s, c| palace(s, c, half));
    for (i, (off, t, h)) in [
        (0.03, 0.12, 14.0),
        (0.49, 0.3, 23.0),
        (-0.42, 0.16, 17.0),
        (-0.48, 0.3, 24.0),
        (-0.36, 0.1, 13.0),
    ]
    .into_iter()
    .enumerate()
    {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.open(c, r, 5, 2) {
            s.palm(c, r, h, s.h(i as i64, 5) - 0.5, 0.7);
            s.keep((c - 5, c + 5), (r - 6, r + 1));
        }
    }
    s.scatter(24, 70, (0.3, 1.0), &[SCRUB[0], SCRUB[2], STONES[1]], 0.6);
}

fn palace(s: &mut Stage, c: i64, half: f64) {
    let foot = s.row(0.14);
    let on = if s.lit { ('#', 0.96) } else { ('#', 0.5) };
    let (half, wall) = (s.span(half), s.size(12.0));
    // Towers, the outer ones first.
    for (d, high, w) in [(1.0, 31.0, 1.7), (0.72, 24.0, 1.4)] {
        for side in [-1.0, 1.0] {
            let x = c + (side * d * half as f64) as i64;
            let (w, top) = (s.span(w).max(2), foot - s.size(high));
            s.mass((x - w, x + w), (top, foot), |_, a, r| {
                let u = a - x;
                Some(if u.abs() == w {
                    ('|', 0.84)
                } else if (r - top) % 7 == 3 {
                    ('=', 0.7)
                } else if (r - top) % 7 == 6 && u == 0 {
                    ('#', on.1)
                } else if u > 0 {
                    (':', 0.44)
                } else {
                    DARK
                })
            });
            for a in -w - 2..=w + 2 {
                s.dot(x + a, top, ('=', 0.9));
                s.dot(x + a, top + s.size(high * 0.36), ('=', 0.84));
            }
            let size = (w + 1, s.size(4.4).max(3));
            s.dome(x, top - 1, size, true, 0.9);
        }
    }
    // The drum and the great dome, two lesser ones beside it.
    let top = foot - wall;
    for side in [-1, 1] {
        let (x, w) = (c + side * half * 45 / 100, s.span(4.0));
        let drum = s.size(2.0);
        s.block((x - w, x + w), (top - drum, top), 0.8, (0, 1), 0.0);
        let high = s.size(8.0);
        s.dome(x, top - drum, (w, high), true, 0.84);
    }
    let (w, drum, high) = (s.span(8.0), s.size(4.0), s.size(16.0));
    s.block((c - w, c + w), (top - drum, top), 0.84, (0, 1), 0.0);
    for x in (-w + 2..w - 1).step_by(4) {
        for r in 1..drum {
            s.dot(c + x, top - r, (on.0, on.1 * 0.9));
        }
    }
    s.dome(c, top - drum, (w, high), true, 0.94);
    // The front: a row of pointed arches, the middle one the gate.
    s.mass((c - half + 2, c + half - 2), (top, foot), |_, x, r| {
        Some(match r - top {
            0 => (if x % 4 < 2 { '^' } else { '_' }, 0.9),
            1 => ('=', 0.8),
            _ if (x - c).abs() == half - 2 => ('|', 0.84),
            2 => (if x % 3 == 0 { '+' } else { '-' }, 0.56),
            _ => DARK,
        })
    });
    let gate = s.span(4.0);
    let (bay, tall) = (s.span(1.7).max(1), wall * 6 / 10);
    let mut x = gate + bay + 4;
    while x + bay < half - 3 {
        for side in [-1, 1] {
            s.arch(c + side * x, foot, (bay, tall), true, 0.84, on);
        }
        x += bay * 2 + 3;
    }
    for r in top - s.size(2.0)..=foot {
        for x in -gate - 3..=gate + 3 {
            let m = if x.abs() == gate + 3 {
                ('|', 0.94)
            } else if r == top - s.size(2.0) {
                ('=', 0.94)
            } else {
                (if (x + r) % 4 == 0 { '+' } else { ' ' }, 0.5)
            };
            s.dot(c + x, r, m);
        }
    }
    s.arch(c, foot, (gate, wall), true, 0.96, on);
    s.keep((c - half - 3, c + half + 3), (top - 30, foot + 1));
    // A long pool before the gate, the palace in it.
    let (r0, r1) = (foot + 2, s.row(0.76));
    let (near, far) = (half as f64 * 0.72, gate as f64 * 1.6);
    s.way(
        (c, r0, far),
        (c, r1, near),
        0.0,
        0.84,
        |st, u, t, c, r| match st.noise(12, c as f64 * 0.1, r as f64 * 0.9) {
            _ if t < 0.6 && u.abs() < 0.3 && st.h(c, r) < 0.5 * (1.0 - t) => {
                ('#', if st.lit { 0.6 } else { 0.3 })
            }
            n if n > 0.6 => ('~', 0.5),
            n if n > 0.54 => ('-', 0.4),
            _ => DARK,
        },
    );
    for x in -(near as i64)..=near as i64 {
        s.dot(c + x, r1, ('=', 0.84));
    }
    s.keep((c - near as i64 - 2, c + near as i64 + 2), (r0, r1 + 1));
    for d in [-1, 1] {
        for t in [0.3, 0.52] {
            let (r, h) = (s.row(t), s.size(8.0));
            let x = c + d * ((near * 0.9) as i64 + 7);
            if s.free(x, 3) {
                s.lamp(x, r, h, 0.84);
            }
        }
    }
}
