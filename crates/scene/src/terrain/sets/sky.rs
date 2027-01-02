//! Sky and space: a base on Mars, radio dishes, airships, asteroids, a
//! station over a planet, a galaxy, a garden on another world, a city in the
//! clouds, a black hole.

use super::super::layers::Layer;
use super::super::stage::*;
use super::fields::strs;
use super::woods::{STONES, TUFTS};
use crate::math::{atan2, clamp01, ln, pow, sin, smoothstep};

const PI: f64 = std::f64::consts::PI;
fn cos(a: f64) -> f64 {
    sin(a + PI / 2.0)
}

/// A round world in the sky, its light from the left: `bands` along it, or
/// else seas and craters.
fn world(s: &mut Stage, (c, r): (i64, i64), size: f64, bands: bool, shade: f64) {
    let (w, k) = (size * s.wide, (c * 31 + r) as u64);
    for y in -(size as i64) - 1..=size as i64 + 1 {
        for x in -(w as i64) - 1..=w as i64 + 1 {
            let (u, v) = (x as f64 / w, y as f64 / size);
            let d = u * u + v * v;
            if d > 1.0 {
                continue;
            }
            let dark = Stage::round(u * 0.8 + 0.3 * v) + if d > 0.9 { 0.16 } else { 0.0 };
            let n = if bands {
                s.noise(k, u * 0.9 + 3.0, v * 7.0 + 0.6 * u * u)
            } else {
                s.noise(k, u * 2.4 + 3.0, v * 2.4)
            };
            let m = match n - 0.16 + 0.5 * dark {
                _ if d > 1.0 - 2.2 / size => (if u.abs() > 0.8 { '|' } else { '-' }, shade),
                t if t > 0.62 => ('#', shade * 0.8),
                t if t > 0.52 => (if bands { '=' } else { '%' }, shade * 0.76),
                t if t > 0.43 => (if bands { '-' } else { ':' }, shade * 0.66),
                t if t > 0.37 => ('.', shade * 0.6),
                _ => DARK,
            };
            s.float(c + x, r + y, m);
        }
    }
}

const ROVER: &[&str] = &[
    r"          .===.        ",
    r"          |o_o|        ",
    r"            |   _______",
    r"  _.-._     |  /=/=/=/ ",
    r" /     \____|_/=/=/=/_ ",
    r" |  ~~  |   ~  |  ==  |",
    r" |______|______|______|",
    r"  /  |     / \     |  \",
    r".-. .-.  .-. .-.  .-.  ",
    r"|o| |o|  |o| |o|  |o|  ",
    r"'-' '-'  '-' '-'  '-'  ",
];
const LANDER: &[&str] = &[
    r"          ^          ",
    r"         /|\         ",
    r"        / | \        ",
    r"       /  _  \       ",
    r"      |  |o|  |      ",
    r"      |   -   |      ",
    r"      |=======|      ",
    r"      |  | |  |      ",
    r"      |  | |  |      ",
    r"     /|  |_|  |\     ",
    r"    / |=======| \    ",
    r"   /  |  \_/  |  \   ",
    r"  /__/|_/   \_|\__\  ",
    r"  |  / '-._.-' \  |  ",
    r" _|_/           \_|_ ",
];
const PANELS: &[&str] = &[
    r"  ____________  ",
    r" /__/__/__/__/| ",
    r"/__/__/__/__/ | ",
    r"    |    |      ",
    r"   _|_  _|_     ",
];
const ROVER_ROCKS: [&[&str]; 3] = [
    &[r"  .-'-.  ", r" /  . :\ ", r"/_.__:_:\"],
    &[r" .-. ", r"/_:_\"],
    &[r".o"],
];

/// A dome of panes over a garden, a lock at its side.
fn glass_dome(s: &mut Stage, c: i64, foot: i64, half: i64, shade: f64) -> bool {
    let high = (half as f64 / s.wide * 0.94) as i64;
    if !s.free(c, half + 1) {
        return false;
    }
    let lit = s.lit;
    s.form(
        c,
        (foot - high, foot),
        shade,
        |v| half as f64 * Stage::bow(v, high),
        |st, u, v, c, r| {
            // Panes in threes: lines one way along the rows, two across.
            let y = (1.0 - v) * high as f64;
            let round = (1.0 - (1.0 - v) * (1.0 - v) * 0.6).max(0.1).sqrt();
            let x = u * half as f64 * round;
            let a = ((x / 1.83 + y * 0.6 + 200.0) / 4.4).fract();
            let b = ((x / 1.83 - y * 0.6 + 200.0) / 4.4).fract();
            let inside = v > 0.62 + 0.2 * st.wave(7, c as f64 * 0.2);
            if (r - foot).rem_euclid(4) == 0 {
                ('-', shade * 0.7)
            } else if a < 0.14 {
                ('/', shade * 0.64)
            } else if b < 0.14 {
                ('\\', shade * 0.64)
            } else if inside && st.h(c, r) < 0.5 {
                (
                    ['&', '%', 'o', '@'][(st.h(r, c) * 4.0) as usize],
                    if lit { 0.92 } else { shade * 0.6 },
                )
            } else {
                DARK
            }
        },
    );
    for x in -half - 1..=half + 1 {
        s.dot(c + x, foot, ('=', shade));
    }
    s.keep((c - half - 2, c + half + 2), (foot - high, foot + 1));
    true
}

/// Domes joined by tubes, a rover out on the sand, two small moons.
pub(super) fn mars_base(s: &mut Stage) {
    let (a, b) = ((s.at(0.3), s.row(-0.74)), (s.at(0.42), s.row(-0.6)));
    let (x, y) = (s.size(5.0) as f64, s.size(2.6) as f64);
    world(s, a, x, false, 0.66);
    world(s, b, y, false, 0.6);
    s.land(&[
        Layer {
            base: -0.13,
            amp: 0.07,
            family: &crate::glyphs::RIDGE,
            plateau: Some(0.62),
            ..HILLS
        },
        Layer {
            base: -0.04,
            amp: 0.03,
            family: &crate::glyphs::RIDGE,
            ..HILLS
        },
        SAND,
    ]);
    let foot = s.row(0.2);
    let domes: &[(f64, f64)] = if s.tall {
        &[(0.24, 11.0), (-0.4, 6.0)]
    } else {
        &[(0.12, 6.0), (0.265, 13.0), (0.43, 8.0), (-0.42, 8.0)]
    };
    // Tubes first, behind the domes.
    for p in domes[..domes.len() - 1].windows(2) {
        let (a, b) = (s.at(p[0].0), s.at(p[1].0));
        for c in a.min(b)..=a.max(b) {
            for d in 0..4 {
                let m = match d {
                    0 | 3 => ('=', 0.76),
                    _ if c % 5 == 0 => ('|', 0.66),
                    _ if c % 5 == 2 && d == 2 => ('o', if s.lit { 0.94 } else { 0.5 }),
                    _ => DARK,
                };
                if s.free(c, 0) {
                    s.dot(c, foot - d, m);
                }
            }
        }
    }
    for (i, &(off, half)) in domes.iter().enumerate() {
        let (c, half) = (s.at(off), s.span(half));
        glass_dome(s, c, foot, half, 0.8);
        // A lock to go out by.
        if i == 1 && s.big {
            let on = if s.lit { ('#', 0.96) } else { ('#', 0.44) };
            let size = (s.span(2.4), s.size(5.0));
            s.arch(c, foot + 1, (size.0 + 2, size.1 + 1), false, 0.9, DARK);
            s.arch(c, foot + 1, size, false, 0.94, on);
        }
    }
    if s.big {
        for (off, t, shape, back) in [
            (-0.33, 0.1, LANDER, false),
            (0.2, 0.68, ROVER, false),
            (0.38, 0.5, PANELS, false),
            (0.46, 0.54, PANELS, false),
            (0.42, 0.66, PANELS, false),
            (-0.44, 0.56, PANELS, true),
            (-0.42, 0.84, ROVER, true),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
            if s.open(c, r, half, high * 8 / 10) && s.put(&strs(&shape), c, r, 0.9, "") {
                s.keep((c - half, c + half), (r - high, r + 1));
            }
        }
        // The rover's tracks.
        let (a, b) = (s.at(0.24), s.at(0.5));
        for c in a.min(b)..a.max(b) {
            for d in [0, 2] {
                let r = s.row(0.7) + d + ((s.wave(8, c as f64 * 0.03) - 0.5) * 4.0) as i64;
                if c % 3 != 0 {
                    s.faint(c, r, ('=', 0.4));
                }
            }
        }
    }
    s.scatter(50, 70, (0.14, 1.0), &ROVER_ROCKS, 0.6);
}

/// A dish `size` rows across looking up and away, on its tower.
fn dish(s: &mut Stage, c: i64, foot: i64, size: f64, shade: f64) {
    let (w, way) = (s.wide, s.side);
    let hub = (c as f64, foot as f64 - size * 0.62);
    if !s.free(c, (size * 0.62 * w) as i64) {
        return;
    }
    // The tower: legs and braces.
    let (half, top) = ((size * 0.24 * w) as i64, hub.1 as i64);
    for d in [-half, 0, half] {
        s.line((c + d / 3, top), (c + d, foot), shade);
    }
    let n = ((foot - top) / 3).max(1);
    for k in 1..=n {
        let r = top + (foot - top) * k / n;
        let x = half / 3 + (half - half / 3) * k / n;
        for d in -x..=x {
            s.dot(c + d, r, (if k == n { '=' } else { '-' }, shade * 0.8));
        }
    }
    // The bowl, tilted: `a` along its rim, `d` how deep.
    let tilt = 0.62;
    let at = move |a: f64, d: f64| {
        (
            hub.0 + way * (a * cos(tilt) + d * sin(tilt)) * size * w,
            hub.1 + (a * sin(tilt) - d * cos(tilt)) * size,
        )
    };
    let reach = (size * 0.66 * w) as i64;
    s.mass(
        (c - reach, c + reach),
        ((hub.1 - size * 0.66) as i64, (hub.1 + size * 0.5) as i64),
        |st, x, r| {
            let (dx, dy) = (
                (x as f64 - hub.0) * way / (size * w),
                (r as f64 - hub.1) / size,
            );
            let (a, d) = (
                dx * cos(tilt) + dy * sin(tilt),
                dx * sin(tilt) - dy * cos(tilt),
            );
            // Its back is a bow, its open face an ellipse seen from the side.
            let round = 1.0 - (a / 0.48) * (a / 0.48);
            let (back, rim) = (0.2 - 0.25 * round, 0.2 + 0.16 * round.max(0.0).sqrt());
            if a.abs() > 0.48 || d < back || d > rim {
                return None;
            }
            let face = d > 0.4 - rim;
            Some(if face {
                let ring = ((a * a + (d - 0.2) * (d - 0.2) * 9.0).sqrt() * 9.0).fract();
                (if ring < 0.24 { '.' } else { ' ' }, shade * 0.7)
            } else if (a * 14.0 + 20.0).fract() < 0.2 {
                (if way > 0.0 { '/' } else { '\\' }, shade * 0.6)
            } else if st.h(x, r) < 0.16 + a * way * 0.3 {
                (':', shade * 0.6)
            } else {
                DARK
            })
        },
    );
    for k in [-1.0, 1.0] {
        s.curve(shade + 0.06, |v| {
            let a = (v * 2.0 - 1.0) * 0.48;
            at(
                a,
                0.2 + k * 0.16 * (1.0 - (a / 0.48) * (a / 0.48)).max(0.0).sqrt(),
            )
        });
    }
    s.curve(shade, |v| {
        let a = (v * 2.0 - 1.0) * 0.48;
        at(a, 0.2 - 0.25 * (1.0 - (a / 0.48) * (a / 0.48)))
    });
    // The horn held out in front of it on three struts.
    for a in [-0.45, 0.0, 0.45] {
        let p = at(a, if a == 0.0 { 0.04 } else { 0.2 });
        let q = at(0.0, 0.62);
        s.line(
            (p.0 as i64, p.1 as i64),
            (q.0 as i64, q.1 as i64),
            shade * 0.8,
        );
    }
    let q = at(0.0, 0.64);
    s.dot(
        q.0 as i64,
        q.1 as i64,
        ('O', if s.lit { 1.0 } else { shade }),
    );
    s.hide(c - reach, c + reach, (hub.1 - size * 0.66) as i64);
    s.keep((c - half - 2, c + half + 2), (top, foot + 1));
}

const HUT: &[&str] = &[
    r"  ______________ ",
    r" /_____________/\",
    r" | ## | ## | _ | ",
    r" |    |    || || ",
    r"_|____|____||_||_",
];

/// Great dishes in a row, all turned to the same piece of sky.
pub(super) fn radio_dishes(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.1,
            ..PEAKS
        },
        Layer {
            base: -0.03,
            amp: 0.02,
            ..HILLS
        },
        GRASS,
    ]);
    // A river of stars over them.
    for i in 0..620 {
        let t = s.h(i, 1);
        let spread = (s.h(i, 2) + s.h(i, 3) + s.h(i, 4) - 1.5) * 0.34;
        let c = s.at(-0.55 + 1.1 * t);
        let r = (s.ground as f64 * (0.72 - 0.62 * t + spread)) as i64;
        if r > 0 && r < s.ground * 8 / 10 {
            let m = (
                ['.', '\'', '.', '*', ':'][(s.h(i, 5) * 5.0) as usize],
                0.3 + 0.4 * s.h(i, 6),
            );
            s.float(c, r, m);
        }
    }
    // Rails they move on.
    let (r0, r1) = (s.row(0.06), s.row(0.72));
    let all: &[(f64, f64, f64)] = if s.tall {
        &[(-0.4, 0.04, 9.0), (0.1, 0.06, 11.0), (0.28, 0.34, 27.0)]
    } else {
        &[
            (0.06, 0.02, 7.0),
            (0.12, 0.05, 10.0),
            (-0.34, 0.06, 12.0),
            (0.2, 0.12, 15.0),
            (-0.46, 0.22, 22.0),
            (0.36, 0.44, 36.0),
        ]
    };
    let (a, b) = (s.at(0.04), s.at(0.47));
    for r in r0..r1 {
        let t = (r - r0) as f64 / (r1 - r0) as f64;
        let c = a as f64 + (b - a) as f64 * (0.2 * t + 0.8 * t.sqrt());
        for d in [-1.0 - 5.0 * t, 1.0 + 5.0 * t] {
            s.dot(
                (c + d) as i64,
                r,
                (if s.side > 0.0 { '\\' } else { '/' }, 0.44),
            );
        }
    }
    for &(off, t, size) in all {
        let (c, foot, size) = (s.at(off), s.row(t), s.size(size) as f64);
        dish(s, c, foot, size, 0.46 + 0.011 * size);
    }
    if s.big {
        for (off, t) in [(0.17, 0.5), (-0.36, 0.64)] {
            let (c, r) = (s.at(off), s.row(t));
            if s.open(c, r, 9, 5) && s.put(HUT, c, r, 0.84, "#") {
                s.keep((c - 9, c + 9), (r - 5, r));
            }
        }
    }
    s.scatter(
        40,
        70,
        (0.14, 1.0),
        &[TUFTS[0], TUFTS[1], STONES[0], STONES[1]],
        0.56,
    );
}

/// An airship `long` rows from nose to tail, going away from the group.
fn airship(s: &mut Stage, c: i64, r: i64, long: f64, shade: f64, fly: bool) {
    let (w, way) = (long * s.wide * 0.5, s.side);
    let fat = long * 0.15;
    let half = |u: f64| {
        fat * (1.0 - pow(u.abs(), if u > 0.0 { 2.4 } else { 1.8 }))
            .max(0.0)
            .sqrt()
    };
    let lit = s.lit;
    s.aloft = fly;
    for x in -(w as i64)..=w as i64 {
        let u = x as f64 / w * way;
        let h = half(u);
        for y in -(h.round() as i64)..=h.round() as i64 {
            let v = y as f64 / h.max(0.6);
            let edge = y.abs() == h.round() as i64;
            let seam = [-0.62, -0.22, 0.22, 0.62]
                .iter()
                .any(|&k| (v - k).abs() * h < 0.5);
            let rib = ((u * 7.0 + 14.0 + 0.16 * v * v).fract() * w / 7.0) < 1.0;
            let m = if edge {
                let slope = half(u + 0.04) - half(u - 0.04);
                let g = match slope * y.signum() as f64 * way {
                    k if k > 0.5 => '\\',
                    k if k < -0.5 => '/',
                    _ if y < 0 => '-',
                    _ => '=',
                };
                (g, shade)
            } else if rib {
                ('|', shade * 0.56)
            } else if seam {
                ('-', shade * 0.56)
            } else if v > 0.34 && s.h(x, y) < 0.4 * v {
                (':', shade * 0.6)
            } else {
                DARK
            };
            s.dot(c + x, r + y, m);
        }
    }
    // Fins at the tail, a car under the belly with its lamps on, engines.
    for y in -(fat * 1.25) as i64..=(fat * 1.25) as i64 {
        let n = fat * 1.3 - 0.4 * y.abs() as f64;
        for x in 0..=(n * 1.3) as i64 {
            let px = c - (way * (w * 0.84 + n * 0.5 - x as f64)) as i64;
            if y.abs() as f64 > half(-0.86) - 1.0 {
                let m = if x == 0 || x == (n * 1.3) as i64 || y.abs() == (fat * 1.25) as i64 {
                    ('=', shade)
                } else {
                    (' ', 0.0)
                };
                s.dot(px, r + y, m);
            }
        }
    }
    let (car, under) = ((w * 0.24) as i64, r + half(0.1).round() as i64 + 1);
    for x in -car..=car {
        for d in 0..3 {
            let m = match d {
                0 => ('_', shade),
                1 if x.abs() == car => ('|', shade),
                1 if x % 3 != 0 => ('#', if lit { 0.98 } else { shade * 0.56 }),
                1 => DARK,
                _ => ('-', shade),
            };
            s.dot(c + (way * w * 0.1) as i64 + x, under + d, m);
        }
    }
    for k in [-0.4, 0.5] {
        let x = c + (way * w * k) as i64;
        for (d, g) in ["<=O", " | "].iter().enumerate() {
            for (e, g) in g.chars().enumerate() {
                if g != ' ' {
                    s.dot(
                        x + e as i64 - 1,
                        r + half(k).round() as i64 + 2 - d as i64,
                        (g, shade),
                    );
                }
            }
        }
    }
    s.aloft = false;
}

/// A fleet of airships in to moor at a tall mast.
pub(super) fn airships(s: &mut Stage) {
    let far: &[(f64, f64, f64)] = if s.tall {
        &[(-0.2, -0.86, 20.0), (0.3, -0.64, 26.0)]
    } else {
        &[
            (-0.34, -0.52, 22.0),
            (0.07, -0.44, 12.0),
            (-0.16, -0.84, 32.0),
            (0.2, -0.64, 17.0),
        ]
    };
    for &(off, t, long) in far {
        let (c, r, long) = (s.at(off), s.row(t), s.size(long) as f64);
        airship(s, c, r, long, 0.5 + 0.008 * long, true);
    }
    s.land(&[
        Layer {
            base: -0.07,
            ..HILLS
        },
        Layer {
            base: -0.02,
            amp: 0.02,
            ..WOODS
        },
        GRASS,
    ]);
    // A town far below them.
    for i in 0..30 {
        let c = s.at((i as f64 + 0.5) / 30.0 * 1.04 - 0.52);
        let (half, high) = (s.span(1.2 + 1.4 * s.h(i, 1)), s.size(3.0 + 5.0 * s.h(i, 2)));
        let foot = s.row(0.04);
        if s.free(c, half) {
            s.block((c - half, c + half), (foot - high, foot), 0.42, (3, 3), 0.6);
            if s.h(i, 3) < 0.5 {
                s.roof((c - half, c + half), foot - high, s.size(2.4), 0.42, '\'');
            }
        }
    }
    // The mast, a great one made fast to it.
    let (c, foot, tall) = (
        s.at(if s.tall { 0.4 } else { 0.14 }),
        s.row(0.26),
        s.size(42.0),
    );
    let top = foot - tall;
    if s.free(c, 6) {
        let half = s.span(4.0);
        for d in [-1, 1] {
            s.line((c + d * 2, top), (c + d * half, foot), 0.86);
        }
        let w = |r: i64| 2 + (half - 2) * (r - top) / tall;
        for r in (top..foot - 2).step_by(4) {
            s.line((c - w(r) + 1, r), (c + w(r + 4) - 1, r + 4), 0.56);
            s.line((c + w(r) - 1, r), (c - w(r + 4) + 1, r + 4), 0.56);
        }
        for x in -5..=5i64 {
            s.dot(c + x, top, ('=', 0.94));
            s.dot(c + x, top - 2, (if x.abs() == 5 { '|' } else { '-' }, 0.8));
            s.dot(c + x, top - 1, (if x % 2 == 0 { '|' } else { ' ' }, 0.8));
        }
        for d in 3..7 {
            s.dot(c, top - d, ('|', 0.9));
        }
        s.dot(c, top - 7, ('*', if s.lit { 1.0 } else { 0.84 }));
        s.hide(c - 5, c + 5, top - 7);
        s.keep((c - half, c + half), (top, foot + 1));
        // Nose to the mast: it lies out from it on the open side.
        if !s.tall {
            let long = s.size(56.0) as f64;
            let mid = c + (s.side * (long * s.wide * 0.5 + 6.0)) as i64;
            let r = top + s.size(1.0);
            let fat = (long * 0.15) as i64;
            s.side = -s.side;
            airship(s, mid, r, long, 0.88, false);
            s.side = -s.side;
            let reach = (long * s.wide * 0.5) as i64;
            for x in -reach..=reach {
                let u = x as f64 / reach as f64;
                let h = fat as f64 * (1.0 - u * u).max(0.0).sqrt();
                s.hide(mid + x, mid + x, r - h as i64 - 1);
            }
            // Ropes down from it to the ground crew.
            for k in [-0.5, 0.0, 0.46] {
                let x = mid + (k * reach as f64) as i64;
                let (x1, y1) = (x + (s.side * 7.0) as i64, s.row(0.36));
                s.line((x, r + fat + 1), (x1, y1), 0.44);
                if s.big {
                    s.put(&[r" o ", r"/|\", r"/ \"], x1, y1 + 2, 0.84, "");
                }
            }
        }
    }
    if s.big {
        const HANGAR: &[&str] = &[
            r"         ___________________         ",
            r"     _.-'  |   |   |   |   |'-._     ",
            r"   .'  |   |   |   |   |   |  | '.   ",
            r"  /    |___|___|___|___|___|__|   \  ",
            r" /    /########################\    \ ",
            r"|    |##########################|    |",
            r"|    |##########################|    |",
            r"|____|##########################|____|",
        ];
        const TRUCK: &[&str] = &[
            r"  ________ ___   ",
            r" |        |_ \   ",
            r" |________|___|_ ",
            r" '-o--o-------o-'",
        ];
        for (off, t, shape) in [
            (0.33, 0.62, HANGAR),
            (-0.42, 0.3, HANGAR),
            (0.16, 0.66, TRUCK),
            (0.45, 0.9, TRUCK),
            (-0.36, 0.66, TRUCK),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, 8) && s.put(shape, c, r, 0.8, "") {
                s.keep((c - half, c + half), (r - 8, r + 1));
            }
        }
    }
    s.scatter(
        40,
        70,
        (0.2, 1.0),
        &[TUFTS[0], TUFTS[1], TUFTS[2], STONES[1]],
        0.54,
    );
}

/// A rock turning in space, pitted all over.
fn boulder(s: &mut Stage, (c, r): (i64, i64), size: f64, shade: f64, key: i64) {
    let (w, k) = (size * s.wide, key as u64 * 977 + 5);
    let pits: Vec<(f64, f64, f64)> = (0..7)
        .map(|i| {
            (
                s.h(key, i) * 1.5 - 0.75,
                s.h(key, i + 20) * 1.5 - 0.75,
                0.1 + 0.16 * s.h(key, i + 40),
            )
        })
        .collect();
    let reach = (w * 1.3) as i64;
    let edge = |st: &Stage, x: i64, y: i64| {
        let (u, v) = (x as f64 / w, y as f64 / size);
        let d = (u * u + v * v).sqrt();
        let n = st.noise(k, u / d.max(0.1) * 0.9 + 4.0, v / d.max(0.1) * 0.9 + 4.0) - 0.5;
        1.0 + 0.9 * n - d
    };
    for y in -(size * 1.3) as i64..=(size * 1.3) as i64 {
        for x in -reach..=reach {
            let e = edge(s, x, y);
            if e < 0.0 {
                continue;
            }
            let (u, v) = (x as f64 / w, y as f64 / size);
            let out = |dx, dy| edge(s, x + dx, y + dy) < 0.0;
            let pit = pits.iter().find_map(|&(a, b, q)| {
                let d = ((u - a) * (u - a) + (v - b) * (v - b)).sqrt() / q;
                (d < 1.0).then_some((d, u - a))
            });
            let m = match (out(-1, 0), out(1, 0), out(0, -1), out(0, 1)) {
                (true, _, true, _) | (_, true, _, true) => ('/', shade),
                (_, true, true, _) | (true, _, _, true) => ('\\', shade),
                (true, ..) | (_, true, ..) => ('|', shade),
                (_, _, true, _) | (_, _, _, true) => ('-', shade),
                _ => match pit {
                    Some((d, _)) if size > 3.0 && d > 0.7 => ('o', shade * 0.7),
                    Some((_, a)) if size > 3.0 && a < 0.0 => ('#', shade * 0.7),
                    Some(_) if size > 3.0 => DARK,
                    _ => {
                        let dark = Stage::round(u * 0.8 + v * 0.5);
                        match s.h(x + key, y) {
                            h if h < dark * 0.7 => ('%', shade * 0.66),
                            h if h < 0.06 + dark => (':', shade * 0.6),
                            _ => DARK,
                        }
                    }
                },
            };
            s.float(c + x, r + y, m);
        }
    }
}

/// Ground of bare rock with pits in it.
const REGOLITH: Layer = Layer {
    amp: 0.02,
    outline: Some(0.66),
    label: "regolith",
    ..ROCK
};
const PITS: [&[&str]; 3] = [
    &[r" .-----. ", r"'._###_.'"],
    &[r".---.", r"'-#-'"],
    &[r"._."],
];

/// Tumbling rocks on every side, an outpost on the nearest of them.
pub(super) fn asteroids(s: &mut Stage) {
    // Dust in a band across it all.
    for i in 0..360 {
        let t = s.h(i, 1);
        let c = s.at(-0.52 + 1.04 * t);
        let r = (s.ground as f64 * (0.3 + 0.34 * t + (s.h(i, 2) + s.h(i, 3) - 1.0) * 0.3)) as i64;
        s.float(
            c,
            r,
            (['.', '\'', '.', ':'][(s.h(i, 4) * 4.0) as usize], 0.36),
        );
    }
    let n = if s.tall { 13 } else { 22 };
    for i in 0..n {
        let t = i as f64 / n as f64;
        let c = s.at(s.h(i, 10) * 1.06 - 0.53);
        let size = s.size(1.0 + 5.0 * t * t * (0.5 + s.h(i, 12))) as f64;
        let r = (s.ground as f64 * (0.06 + 0.66 * s.h(i, 11))) as i64;
        let low = r as f64 + size > s.ground as f64 * 0.66;
        if !low || s.free(c, (size * 2.4) as i64) {
            boulder(s, (c, r), size, 0.5 + 0.3 * t, i + 1);
        }
    }
    let (at, size) = ((s.at(0.33), s.row(-0.56)), s.size(13.0) as f64);
    boulder(s, at, size, 0.84, 99);
    // A ship at work on the big one.
    if s.big {
        const SHIP: &[&str] = &[
            r"          ____________      ",
            r"  _______/__|__|__|__|\___  ",
            r" /o  # #  \__|__|__|__/=== \",
            r"<___________________________>",
            r"   \_\_/        \_|_/  ====' ",
        ];
        let ship = s.facing(SHIP, false);
        let (c, r) = (s.at(0.07), s.row(-0.5));
        for (dy, l) in ship.iter().enumerate() {
            for (dx, g) in l.chars().enumerate() {
                if g != ' ' {
                    let bright = if g == '#' && s.lit { 1.0 } else { 0.9 };
                    s.float(c - 14 + dx as i64, r + dy as i64, (g, bright));
                }
            }
        }
    }
    s.land(&[Layer {
        base: 0.02,
        ..REGOLITH
    }]);
    let foot = s.row(0.24);
    let (c, half) = (s.at(0.26), s.span(10.0));
    glass_dome(s, c, foot, half, 0.84);
    if s.big {
        for (off, t, shape, back) in [
            (0.13, 0.26, PANELS, false),
            (0.39, 0.3, LANDER, false),
            (-0.4, 0.3, PANELS, true),
            (-0.42, 0.66, ROVER, true),
            (0.22, 0.66, ROVER, false),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
            if s.open(c, r, half, high * 8 / 10) && s.put(&strs(&shape), c, r, 0.88, "") {
                s.keep((c - half, c + half), (r - high, r + 1));
            }
        }
    }
    s.scatter(
        56,
        70,
        (0.1, 1.0),
        &[PITS[0], PITS[1], PITS[2], ROVER_ROCKS[0], ROVER_ROCKS[1]],
        0.62,
    );
}

/// A great wheel of a station, a planet filling the sky under it.
pub(super) fn space_station(s: &mut Stage) {
    // The planet: its edge a long bow across the screen, clouds over it.
    let (cols, rows) = (s.cols as f64, s.rows as f64);
    let (top, mid) = (s.row(-0.2) as f64, cols * (0.5 + 0.1 * s.side));
    let high = s.ground as f64 * 0.66;
    let edge = |c: f64| top + ((c - mid) / cols) * ((c - mid) / cols) * high;
    for c in 0..s.cols {
        let y = edge(c as f64);
        for r in y.floor() as i64..s.rows {
            let d = (r as f64 - y) / (rows - top);
            // Everything on it lies along its bow, closer together near
            // the edge.
            let v = pow(d.max(0.0), 0.56);
            let x = (c as f64 - mid) / cols / (0.5 + v);
            let cloud = s.noise(21, x * 9.0 + 9.0, v * 15.0);
            let land = s.noise(22, x * 3.4 + 9.0, v * 5.0);
            let m = match d {
                _ if r == y.floor() as i64 => {
                    (['\'', '-', '.'][((y.fract() * 3.0) as usize).min(2)], 0.86)
                }
                _ if r <= y.floor() as i64 + 1 => (if s.h(c, r) < 0.6 { ':' } else { ' ' }, 0.5),
                _ if cloud > 0.62 => (if s.h(c, r) < 0.7 { '~' } else { '-' }, 0.66),
                _ if cloud > 0.56 => ('.', 0.5),
                _ if land > 0.58 => (['%', 'o', '&', ':'][(s.h(c, r) * 4.0) as usize], 0.42),
                _ if land > 0.555 => (':', 0.4),
                _ if s.h(c, r) < 0.05 => ('-', 0.24),
                _ => DARK,
            };
            s.dot(c, r, m);
        }
        s.hide(c, c, y.floor() as i64);
    }
    // The wheel, seen from a little over its plane and leaning.
    let (c, r) = (
        s.at(if s.tall { 0.1 } else { 0.24 }),
        s.row(if s.tall { -0.66 } else { -0.54 }),
    );
    let size = s.size(if s.tall { 17.0 } else { 25.0 }) as f64;
    let (flat, lean, thick, inner) = (0.4, -0.2 * s.side, 0.085, 0.8);
    let w = s.wide;
    // A place on the station: round it, out from its middle, up its shaft.
    let place = move |a: f64, d: f64, up: f64| {
        let (x, y) = (d * cos(a), d * sin(a) * flat - up);
        (
            c as f64 + (x * cos(lean) - y * sin(lean)) * size * w,
            r as f64 + (x * sin(lean) + y * cos(lean)) * size,
        )
    };
    let cell = |p: (f64, f64)| (p.0.round() as i64, p.1.floor() as i64);
    let lit = s.lit;
    s.aloft = true;
    for k in 0..6 {
        let a = f64::from(k) * PI / 3.0 + 0.3;
        for d in [-0.03, 0.03] {
            s.line(cell(place(0.0, 0.0, d)), cell(place(a, inner, d)), 0.8);
        }
    }
    // The rim: its flat top, the wall toward us with its windows, and the
    // far side's wall seen across the middle.
    let reach = (size * w * 1.2) as i64;
    for y in -(size as i64)..=size as i64 {
        for x in -reach..=reach {
            let (a, b) = (x as f64 / size / w, (y as f64 + 0.5) / size);
            let (u, v) = (a * cos(lean) + b * sin(lean), b * cos(lean) - a * sin(lean));
            let from = |up: f64| (u * u + ((v + up) / flat) * ((v + up) / flat)).sqrt();
            let (top, low) = (from(thick), from(-thick));
            let turn = (atan2((v - thick) / flat, u) / PI * 24.0 + 48.0).fract();
            let m = if (inner..=1.0).contains(&top) {
                DARK
            } else if top > 1.0 && low <= 1.0 && v > 0.0 {
                match turn {
                    t if t < 0.16 => ('|', 0.8),
                    t if (0.3..0.84).contains(&t) => ('#', if lit { 0.98 } else { 0.56 }),
                    _ => DARK,
                }
            } else if top < inner && low > inner && v < 0.0 {
                (if turn < 0.2 { '|' } else { ':' }, 0.56)
            } else {
                continue;
            };
            s.dot(c + x, r + y, m);
        }
    }
    for (d, up, from, to) in [
        (1.0, thick, 0.0, 2.0),
        (inner, thick, 0.0, 2.0),
        (1.0, -thick, -0.04, 1.04),
        (inner, -thick, 1.16, 1.84),
    ] {
        s.curve(0.94, |v| place((from + (to - from) * v) * PI, d, up));
    }
    // The hub: a shaft through the middle, panels on booms at its head.
    let (head, foot) = (cell(place(0.0, 0.0, 0.56)), cell(place(0.0, 0.0, -0.36)));
    for y in head.1..=foot.1 {
        let t = (y - head.1) as f64 / (foot.1 - head.1).max(1) as f64;
        let mid = head.0 + ((foot.0 - head.0) as f64 * t) as i64;
        let wide: i64 = if (0.5..0.72).contains(&t) { 6 } else { 3 };
        for x in -wide..=wide {
            let m = match x.abs() {
                x if x == wide => ('|', 0.94),
                _ if (y - head.1) % 4 == 0 => ('=', 0.9),
                1 if (y - head.1) % 4 == 2 => ('o', if lit { 1.0 } else { 0.7 }),
                _ => DARK,
            };
            s.dot(mid + x, y, m);
        }
    }
    let (long, high) = (s.span(8.0), s.size(3.0));
    for side in [-1i64, 1] {
        for x in 4..long + 8 {
            s.dot(head.0 + side * x, head.1 + 1, ('=', 0.9));
        }
        for x in 0..=long {
            for y in -high / 2 - 1..=high / 2 + 1 {
                let m = match (x % 5, y.abs() == high / 2 + 1) {
                    (_, true) => ('-', 0.9),
                    (0, _) => ('|', 0.9),
                    _ => ('#', 0.62),
                };
                s.dot(head.0 + side * (x + 8), head.1 + 1 + y, m);
            }
        }
    }
    s.aloft = false;
    // Shuttles on their way in.
    if s.big {
        const SHUTTLE: &[&str] = &[
            r"       __      ",
            r" _____/_|____  ",
            r"<_#_#________|>",
            r"    \__\       ",
        ];
        for (off, t, back) in [
            (0.0, -0.84, false),
            (0.47, -0.24, true),
            (-0.36, -0.4, false),
        ] {
            let shape = s.facing(SHUTTLE, back);
            let (c, r) = (s.at(off), s.row(t));
            if !s.free(c, 8) {
                continue;
            }
            for (dy, l) in shape.iter().enumerate() {
                for (dx, g) in l.chars().enumerate() {
                    if g != ' ' {
                        s.float(c - 7 + dx as i64, r + dy as i64, (g, 0.94));
                    }
                }
            }
        }
    }
}

const TELESCOPE: &[&str] = &[
    r" __           ",
    r" \ \__        ",
    r"  \_\ '-._    ",
    r"     '-._ '-. ",
    r"         '-.=|",
    r"         /|\  ",
    r"        / | \ ",
    r"       /  |  \",
    r"      /   |   ",
];

/// A spiral of stars right across the sky, over a low dark hill.
pub(super) fn galaxy(s: &mut Stage) {
    let (c, r) = (s.at(0.1), s.ground as f64 * 0.43);
    let size = (s.ground as f64 * 0.94).min(s.cols as f64 / s.wide * 0.5);
    let (flat, lean) = (0.46, -0.42 * s.side);
    let turn = s.h(1, 1) * PI * 2.0;
    for y in 0..s.ground + 2 {
        for x in 0..s.cols {
            let (a, b) = ((x - c) as f64 / size / s.wide, (y as f64 - r) / size);
            let (u, v) = (
                a * cos(lean) + b * sin(lean),
                (-a * sin(lean) + b * cos(lean)) / flat,
            );
            let d = (u * u + v * v).sqrt();
            if d > 1.5 {
                continue;
            }
            // Two arms that wind out from the middle, lanes of dust along
            // their inner side.
            let wind = atan2(v, u) + turn - ln(d + 0.05) * 2.3;
            let arm = (cos(wind * 2.0) + 1.0) * 0.5;
            let dust = (cos(wind * 2.0 + 0.9) + 1.0) * 0.5;
            let rough = s.noise(5, u * 7.0 + 20.0, v * 7.0 + 20.0) - 0.5;
            let core = clamp01(1.0 - d * 4.4);
            let bar = clamp01(1.3 - (d - 0.1).abs() * 1.24) * smoothstep(1.35, 0.5, d).max(0.0);
            let fade = 1.0 - smoothstep(0.5, 1.4, d);
            let light = core
                + (arm * arm * 0.9 - 0.3 * dust * dust + rough * 0.8 + 0.06) * fade * bar.max(0.3);
            let h = s.h(x, y);
            let m = match light {
                l if l > 0.86 => ('@', 0.98),
                l if l > 0.68 => ('%', 0.9),
                l if l > 0.52 && h < 0.84 => ('o', 0.8),
                l if l > 0.4 && h < 0.66 => ('*', 0.7),
                l if l > 0.29 && h < 0.56 => (':', 0.6),
                l if l > 0.17 && h < 0.4 => ('.', 0.5),
                l if l > 0.08 && h < 0.12 => ('.', 0.44),
                _ => continue,
            };
            s.float(x, y, m);
        }
    }
    s.land(&[
        Layer {
            base: -0.05,
            amp: 0.05,
            ..HILLS
        },
        Layer {
            base: 0.02,
            amp: 0.03,
            outline: Some(0.66),
            label: "galaxy_hill",
            ..GRASS
        },
    ]);
    let (c, foot, h) = (s.at(0.42), s.row(0.2), s.size(25.0));
    if s.free(c, s.span(4.0)) {
        s.tree(c, foot, h, 0.7, 0.16);
        s.keep((c - 6, c + 6), (foot - 9, foot + 1));
    }
    if s.big {
        let shape = s.facing(TELESCOPE, false);
        let (c, r) = (s.at(0.2), s.row(0.34));
        if s.put(&strs(&shape), c, r, 0.94, "") {
            s.keep((c - 8, c + 8), (r - 9, r + 1));
        }
    }
    for i in 0..10 {
        let off = [
            -0.47, -0.43, -0.39, 0.5, -0.5, 0.36, -0.34, 0.47, -0.45, 0.33,
        ][i as usize];
        let (c, r, h) = (
            s.at(off),
            s.row(0.12 + 0.04 * i as f64),
            s.size(9.0 + 7.0 * s.h(i, 8)),
        );
        if s.open(c, r, 4, 2) {
            s.fir(c, r, h, 0.56, false);
        }
    }
    s.scatter(
        50,
        70,
        (0.14, 1.0),
        &[TUFTS[0], TUFTS[1], TUFTS[2], STONES[1], STONES[0]],
        0.56,
    );
}

/// Plants nobody has names for, glowing under two moons.
pub(super) fn alien_garden(s: &mut Stage) {
    let (a, b) = ((s.at(0.34), s.row(-0.66)), (s.at(-0.02), s.row(-0.84)));
    let (x, y) = (s.size(12.0) as f64, s.size(4.6) as f64);
    world(s, a, x, true, 0.66);
    world(s, b, y, false, 0.6);
    s.land(&[
        Layer {
            base: -0.14,
            amp: 0.09,
            ..PEAKS
        },
        Layer {
            base: -0.03,
            amp: 0.05,
            ..HILLS
        },
        Layer {
            base: 0.0,
            ..REGOLITH
        },
    ]);
    let glow = if s.lit { 1.0 } else { 0.8 };
    // A stalk in a slow curl, its eye at the end.
    let curl = |s: &mut Stage, c: i64, foot: i64, tall: f64, way: f64, shade: f64| {
        let w = s.wide;
        for k in 0..2 {
            s.curve(shade, |v| {
                // Up, then round and round in.
                let n = clamp01((v - 0.4) / 0.6);
                let a = PI + n * PI * 2.9;
                let d = tall * 0.24 * (1.0 - 0.72 * n);
                let (x, y) = if v < 0.4 {
                    (way * tall * 0.06 * sin(v * 8.0), -v / 0.4 * tall * 0.72)
                } else {
                    (
                        way * (tall * 0.24 + d * cos(a)),
                        -tall * 0.72 - d * sin(a - PI) * 1.0,
                    )
                };
                (c as f64 + x * w + f64::from(k), foot as f64 + y)
            });
        }
        let end = (
            c as f64 + way * (tall * 0.24 + tall * 0.067 * cos(PI * 3.9)) * w,
            foot as f64 - tall * 0.72 - tall * 0.067 * sin(PI * 2.9),
        );
        s.dot(end.0 as i64, end.1 as i64, ('O', glow));
        for d in 1..(tall * 0.7) as i64 {
            if d % 4 == 0 {
                s.dot(c - 1, foot - d, ('<', shade));
                s.dot(c + 2, foot - d - 1, ('>', shade));
            }
        }
        let reach = (tall * 0.5 * w) as i64;
        s.hide(c - reach, c + reach, foot - tall as i64);
    };
    // A bulb on a stem, lit inside, feelers out of its mouth.
    let bulb = |s: &mut Stage, c: i64, foot: i64, tall: i64, shade: f64| {
        let (high, half) = (tall * 4 / 10, s.span(tall as f64 * 0.2).max(2));
        let top = foot - tall;
        for d in 0..tall - high {
            let x = c
                + ((s.wave(c as u64, d as f64 * 0.1) - 0.5) * 4.0) as i64
                    * i64::from(d + high + 2 < tall);
            s.dot(x, foot - d, ('|', shade));
            s.dot(x + 1, foot - d, (if d % 3 == 0 { '=' } else { '|' }, shade));
        }
        let on = s.lit;
        s.form(
            c,
            (top, top + high),
            shade,
            |v| {
                half as f64
                    * (0.34 + 0.66 * sin((v * 0.9 + 0.1) * PI)).min(1.0)
                    * if v > 0.9 { 0.6 } else { 1.0 }
            },
            |st, u, v, c, r| {
                let spot = st.h(c / 2, r / 2);
                if spot < 0.2 {
                    ('o', if on { 0.98 } else { shade })
                } else if (u * 3.0 + 9.0).fract() < 0.16 {
                    ('|', shade * 0.56)
                } else if u > 0.4 && v > 0.2 {
                    (':', shade * 0.6)
                } else {
                    DARK
                }
            },
        );
        for k in -2..=2i64 {
            let long = tall as f64 * 0.24;
            s.curve(shade, |v| {
                (
                    c as f64 + k as f64 * (0.4 + v * v) * long * 0.5,
                    top as f64 - long * (v - 0.5 * v * v * k.abs() as f64 * 0.6),
                )
            });
            let (x, y) = (
                c as f64 + k as f64 * 1.4 * long * 0.5,
                top as f64 - long * (1.0 - 0.3 * k.abs() as f64),
            );
            s.dot(x as i64, y as i64, ('*', glow));
        }
        s.hide(c - half, c + half, top - tall / 4);
    };
    // Shelves of cups, one over another.
    let shelves = |s: &mut Stage, c: i64, foot: i64, tall: i64, shade: f64| {
        for d in 0..tall {
            s.dot(c, foot - d, ('|', shade));
            s.dot(c + 1, foot - d, (':', shade * 0.7));
        }
        let n = (tall / 6).max(2);
        for k in 0..n {
            let r = foot - tall + k * tall / n;
            let half = s.span(2.0 + 0.9 * k as f64 * (0.8 + 0.4 * s.h(c, k)));
            for x in -half..=half {
                let u = x.abs() as f64 / half as f64;
                let lift = (u * u * 2.0) as i64;
                s.dot(c + x, r - lift, ('=', shade));
                if u < 0.9 {
                    s.dot(
                        c + x,
                        r - lift + 1,
                        (if x % 2 == 0 { 'v' } else { '\'' }, shade * 0.7),
                    );
                }
                if x.abs() == half {
                    s.dot(c + x, r - lift - 1, ('o', glow));
                }
            }
            s.hide(c - half, c + half, r - 3);
        }
    };
    let spots: &[(f64, f64, f64, u8)] = if s.tall {
        &[
            (-0.4, 0.1, 22.0, 2),
            (0.14, 0.1, 18.0, 1),
            (0.34, 0.2, 34.0, 0),
            (-0.44, 0.6, 26.0, 1),
        ]
    } else {
        &[
            (0.04, 0.03, 13.0, 1),
            (-0.31, 0.06, 17.0, 2),
            (0.45, 0.07, 27.0, 2),
            (0.11, 0.1, 20.0, 2),
            (-0.48, 0.12, 30.0, 0),
            (0.2, 0.18, 33.0, 0),
            (-0.38, 0.24, 24.0, 1),
            (0.32, 0.26, 29.0, 1),
            (0.49, 0.4, 41.0, 0),
            (0.39, 0.56, 24.0, 2),
            (-0.46, 0.66, 28.0, 1),
            (0.24, 0.72, 20.0, 1),
        ]
    };
    for (i, &(off, t, tall, kind)) in spots.iter().enumerate() {
        let (c, foot, tall) = (s.at(off), s.row(t), s.size(tall));
        if !s.free(c, (tall as f64 * 0.34) as i64) {
            continue;
        }
        let shade = 0.56 + 0.36 * t.min(1.0);
        let way = if s.h(i as i64, 5) < 0.5 { -1.0 } else { 1.0 };
        match kind {
            0 => curl(s, c, foot, tall as f64, way, shade),
            1 => bulb(s, c, foot, tall, shade),
            _ => shelves(s, c, foot, tall, shade),
        }
        s.keep((c - 4, c + 4), (foot - 5, foot + 1));
    }
    const SPROUTS: [&[&str]; 5] = [
        &[r" o   o ", r"  \ /  ", r" o-X-o ", r"   |   "],
        &[r"<@>", r" | "],
        &[r"\\|//", r" \|/ "],
        &[r" .o. ", r"o.|.o", r"  |  "],
        &[r"~*~", r" ' "],
    ];
    s.scatter(
        70,
        70,
        (0.08, 1.0),
        &[
            SPROUTS[0],
            SPROUTS[1],
            SPROUTS[2],
            SPROUTS[3],
            SPROUTS[4],
            PITS[1],
            ROVER_ROCKS[1],
        ],
        0.74,
    );
    s.drift(40, 95, (-0.5, 0.3), &['o', '.', '*'], 0.56);
}

/// Towers up through a sea of clouds, bridges between them.
pub(super) fn cloud_city(s: &mut Stage) {
    s.sun();
    let sea = s.row(-0.06) as f64;
    s.clouds(
        3,
        |st, c| sea - 6.0 * st.ctx.row_scale() + 5.0 * (st.wave(5, c as f64 * 0.014) - 0.5),
        12,
        0.34,
    );
    let on = s.lit;
    // A tower on its stem, wide at the top: floors, a dome, a mast.
    let tower = |s: &mut Stage, off: f64, t: f64, (half, high): (f64, f64), shade: f64| {
        let (c, half, high) = (s.at(off), s.span(half).max(3), s.size(high));
        let foot = s.row(t) + s.size(9.0);
        if !s.free(c, half + 2) {
            return None;
        }
        let top = s.row(t) - high;
        let deck = top + high * 4 / 10;
        s.mass((c - half - 2, c + half + 2), (top, foot), |_, x, r| {
            let u = (x - c).abs();
            // From the wide floors down to a slim stem.
            let w = match r {
                r if r < deck => half * 7 / 10,
                r if r < deck + 3 => half + 2,
                r => (half * 7 / 10 - (r - deck) * half / high).max(half * 3 / 10),
            };
            if u > w {
                return None;
            }
            Some(if r >= deck && r < deck + 3 {
                match (r - deck, u == w) {
                    (1, true) => ('|', shade),
                    (1, _) => (
                        if x % 3 == 0 { ' ' } else { '#' },
                        if on { 0.96 } else { shade * 0.5 },
                    ),
                    _ => ('=', shade),
                }
            } else if u == w {
                ('|', shade)
            } else if (r - top) % 4 == 0 {
                ('-', shade * 0.7)
            } else if (r - top) % 4 == 2 && x.rem_euclid(4) < 2 {
                (
                    '#',
                    if on && (x / 4 + r) % 3 != 0 {
                        0.94
                    } else {
                        shade * 0.44
                    },
                )
            } else if x - c > w / 2 {
                (':', shade * 0.5)
            } else {
                DARK
            })
        });
        let size = (
            half * 7 / 10 + 1,
            s.size(high as f64 * 0.16 / s.ctx.row_scale()).max(3),
        );
        s.dome(c, top, size, half % 2 == 0, shade + 0.06);
        let mast = s.size(6.0);
        for d in 3..mast + 3 {
            s.dot(c, top - size.1 - d, ('|', shade));
        }
        s.hide(c, c, top - size.1 - mast - 3);
        Some((c, deck + 1, half + 2))
    };
    let far: &[(f64, f64, (f64, f64))] = &[
        (-0.32, -0.1, (2.4, 16.0)),
        (0.06, -0.1, (2.2, 13.0)),
        (-0.44, -0.08, (2.8, 23.0)),
        (0.16, -0.08, (2.6, 20.0)),
    ];
    for &(off, t, size) in far {
        tower(s, off, t, size, 0.46);
    }
    s.clouds(
        7,
        |st, c| sea + 1.0 + 6.0 * (st.wave(9, c as f64 * 0.016) - 0.5),
        12,
        0.46,
    );
    let near: &[(f64, f64, (f64, f64))] = if s.tall {
        &[(0.16, 0.06, (4.4, 30.0)), (0.42, 0.1, (4.0, 22.0))]
    } else {
        &[
            (0.12, 0.05, (3.2, 24.0)),
            (0.27, 0.1, (6.0, 46.0)),
            (0.43, 0.08, (4.4, 34.0)),
            (-0.43, 0.08, (4.4, 30.0)),
        ]
    };
    let mut decks = Vec::new();
    for &(off, t, size) in near {
        decks.extend(tower(s, off, t, size, 0.8));
    }
    // Bridges on long bows, from deck to deck.
    for p in decks.windows(2) {
        let (a, b) = (p[0], p[1]);
        let way = (b.0 - a.0).signum();
        let (from, to) = ((a.0 + way * a.2, a.1), (b.0 - way * b.2, b.1));
        if (to.0 - from.0).abs() > s.span(36.0) {
            continue;
        }
        let n = (to.0 - from.0).abs().max(1);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let c = from.0 + way * i;
            let r = from.1 as f64 + (to.1 - from.1) as f64 * t
                - 5.0 * 4.0 * t * (1.0 - t) * s.ctx.row_scale();
            s.dot(c, r as i64, ('=', 0.84));
            s.dot(c, r as i64 - 1, (if i % 4 == 0 { '|' } else { '-' }, 0.6));
            if i % 8 == 4 {
                s.dot(c, r as i64 + 1, ('v', if on { 0.96 } else { 0.66 }));
            }
            s.hide(c, c, r as i64 - 1);
        }
    }
    // Small craft with sails, and the near clouds over the towers' feet.
    if s.big {
        const SKIFF: &[&str] = &[
            r"     |\_    ",
            r"     |  \_  ",
            r"    /|    \ ",
            r"   /_|_____\",
            r" \___|_____/",
            r"  '-_#_#_-' ",
        ];
        for (off, t, back) in [
            (0.35, -0.3, false),
            (0.02, -0.56, true),
            (-0.33, -0.48, false),
            (0.19, -0.74, true),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(SKIFF, back);
            if s.free(c, 7) {
                s.stamp(&strs(&shape), c, r, 0.9, "#");
            }
        }
    }
    let first = s.row(0.26) as f64;
    s.clouds(
        11,
        |st, c| first + 7.0 * (st.wave(13, c as f64 * 0.018) - 0.5),
        16,
        0.6,
    );
    let last = s.row(0.66) as f64;
    s.clouds(
        17,
        |st, c| last + 8.0 * (st.wave(19, c as f64 * 0.02) - 0.5),
        30,
        0.74,
    );
}

/// Light bent round a black hole: the disc before it, and the far side of
/// the disc lifted over and under.
pub(super) fn black_hole(s: &mut Stage) {
    let (c, r) = (
        s.at(if s.tall { 0.0 } else { 0.18 }),
        s.ground as f64 * if s.tall { 0.34 } else { 0.44 },
    );
    let size = s.size(if s.tall { 9.0 } else { 12.0 }) as f64;
    let lean = -0.16 * s.side;
    for y in 0..s.ground + 2 {
        for x in 0..s.cols {
            let (a, b) = ((x - c) as f64 / size / s.wide, (y as f64 - r) / size);
            let (u, v) = (
                a * cos(lean) + b * sin(lean),
                -a * sin(lean) + b * cos(lean),
            );
            let d = (u * u + v * v).sqrt();
            // Streams along the disc; the side that turns toward us shines
            // more.
            let side = 1.0 - 0.3 * u / (0.4 + d);
            let stream = |out: f64, k: u64| {
                let (x, y) = (u / d.max(0.3), v / d.max(0.3));
                s.noise(k, out * 6.0 + x + 4.0, y * 1.6 + 9.0)
            };
            // The disc before the hole: an ellipse nearly edge on.
            let flat = ((u * u) + (v / 0.15) * (v / 0.15)).sqrt();
            let front = (1.16..3.9).contains(&flat) && (v > 0.0 || u.abs() > 1.05);
            // Its far side, seen over the top and, fainter, underneath.
            let over = (1.12..2.0).contains(&d) && v < 0.06;
            let under = (1.12..1.5).contains(&d) && v > 0.0;
            let light = if front {
                (1.62 - 0.3 * flat) * (0.62 + 0.76 * stream(flat * 1.6, 3)) * side
            } else if d < 1.0 {
                -1.0
            } else if d < 1.1 {
                1.3
            } else if over {
                (1.5 - 0.72 * (d - 1.1) / 0.9) * (0.44 + stream(d, 4)) * side * 0.86
            } else if under {
                (0.9 - 1.5 * (d - 1.1)) * (0.5 + stream(d, 5)) * side
            } else {
                // Stars drawn out round it, the closer the longer.
                let ring = (d * 9.0) as i64;
                let turn = ((atan2(v, u) + PI) * (2.0 + 1.5 * d)) as i64;
                let star = s.h(ring * 131 + turn, 7) < 0.05 && d < 6.0;
                if star { 0.16 } else { 0.0 }
            };
            let along = match (u.abs(), v.abs()) {
                _ if front => '-',
                (x, y) if y > x * 2.0 => '-',
                (x, y) if x > y * 2.0 => '|',
                _ if (u > 0.0) == (v > 0.0) => '/',
                _ => '\\',
            };
            let h = s.h(x, y);
            let m = match light {
                l if l < 0.0 => DARK,
                l if l > 1.12 => ('@', 1.0),
                l if l > 0.9 => ('%', 0.95),
                l if l > 0.72 => (if front { '=' } else { 'o' }, 0.88),
                l if l > 0.5 => (if h < 0.84 { along } else { ' ' }, 0.76),
                l if l > 0.34 && h < 0.7 => ('~', 0.6),
                l if l > 0.14 && h < 0.56 => {
                    (if front || over || under { '.' } else { along }, 0.5)
                }
                _ => continue,
            };
            s.float(x, y, m);
        }
    }
    s.land(&[
        Layer {
            base: -0.07,
            amp: 0.07,
            family: &crate::glyphs::RIDGE,
            ridged: true,
            ..HILLS
        },
        Layer {
            base: 0.0,
            ..REGOLITH
        },
    ]);
    // Needles of rock that lean toward it.
    for i in 0..15 {
        let t = i as f64 / 15.0;
        let c0 = s.at(s.h(i, 1) * 1.04 - 0.52);
        let (foot, high) = (
            s.row(0.04 + 0.7 * t * t),
            s.size(5.0 + 16.0 * t * s.h(i, 2)),
        );
        let half = s.span(1.0 + 2.0 * t);
        if !s.open(c0, foot, half + 2, high) {
            continue;
        }
        let tip = ((c - c0) as f64 / s.cols as f64 * 1.4).clamp(-0.5, 0.5) * high as f64;
        let shade = 0.5 + 0.34 * t;
        s.mass(
            (c0 - half * 4, c0 + half * 4),
            (foot - high, foot),
            |st, x, y| {
                let v = (foot - y) as f64 / high as f64;
                let d = (x - c0) as f64 - tip * v * v;
                let w = half as f64 * (1.0 - v) * (0.9 + 0.3 * st.h(y / 2, i));
                (d.abs() <= w + 0.5).then(|| {
                    if d.abs() > w - 0.5 {
                        (
                            if v > 0.96 {
                                '^'
                            } else if d > 0.0 {
                                '\\'
                            } else {
                                '/'
                            },
                            shade,
                        )
                    } else if d * s_side(c - c0) < 0.0 && st.h(x, y) < 0.6 {
                        ('%', shade * 0.6)
                    } else {
                        DARK
                    }
                })
            },
        );
        s.keep((c0 - half, c0 + half), (foot - high, foot));
    }
    if s.big {
        for (off, t, shape, back) in [
            (0.3, 0.44, LANDER, false),
            (-0.42, 0.5, PANELS, true),
            (0.16, 0.66, ROVER, false),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
            if s.open(c, r, half, high * 6 / 10) && s.put(&strs(&shape), c, r, 0.9, "") {
                s.keep((c - half, c + half), (r - high, r + 1));
            }
        }
    }
    s.scatter(
        50,
        70,
        (0.1, 1.0),
        &[PITS[0], PITS[1], PITS[2], ROVER_ROCKS[0], ROVER_ROCKS[1]],
        0.6,
    );
}

/// Which way a thing is, -1 or 1.
fn s_side(d: i64) -> f64 {
    if d < 0 { -1.0 } else { 1.0 }
}
