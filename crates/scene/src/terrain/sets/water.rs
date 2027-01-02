//! Water: a lily pond, a village on stilts, tall ships, a watermill, a beach
//! with huts, a sunken city, a riverboat.

use super::super::layers::Layer;
use super::super::stage::*;
use super::fields::strs;
use super::woods::{FERNS, FLOWERS, STONES, TUFTS, cherry};
use crate::math::{clamp01, sin, smoothstep};

pub(super) const LILY_WATER: f64 = 0.04;

const LOTUS: [&[&str]; 3] = [
    &[
        r"       .^.       ",
        r"    .  / \  .    ",
        r"   /\\/ . \//\   ",
        r" ._\ \\_^_// /_. ",
        r" \ '-.\ | /.-' / ",
        r"  '-.__'-'__.-'  ",
    ],
    &[r"    ^    ", r" .\/ \/. ", r" \ \./ / ", r"  '-.-'  "],
    &[r" \^/ ", r"'-^-'"],
];
const REEDS: [&[&str]; 2] = [
    &[
        r"   %    ",
        r" % %  | ",
        r" % |  % ",
        r" | | |% ",
        r" |\| || ",
        r" | |/|| ",
        r" | |||| ",
    ],
    &[r" %  ", r" % |", r" ||%", r"\|||", r" |||"],
];

/// A bridge over water in one high bow, its rail on posts.
fn bow_bridge(s: &mut Stage, (c0, c1): (i64, i64), foot: i64, high: i64, shade: f64) {
    let (mid, half) = ((c0 + c1) as f64 / 2.0, (c1 - c0) as f64 / 2.0);
    let bow = |c: i64| {
        let u = (c as f64 - mid) / half;
        high as f64 * (1.0 - u * u).max(0.0)
    };
    let (thick, rail) = (s.size(2.0).max(1), s.size(4.0).max(2));
    s.mass((c0, c1), (foot - high - rail - 1, foot), |_, c, r| {
        let deck = foot - bow(c) as i64;
        // Its own bow is open under it.
        let u = (c as f64 - mid) / (half * 0.74);
        let under = foot - (high as f64 * 0.72 * (1.0 - u * u).max(0.0).sqrt()) as i64;
        let post = (c - c0).rem_euclid(8) == 4;
        Some(if r < deck - rail - i64::from(post) {
            return None;
        } else if r == deck - rail {
            ('=', shade)
        } else if r < deck {
            if post {
                ('|', shade)
            } else if r == deck - rail / 2 {
                ('-', shade * 0.7)
            } else {
                return None;
            }
        } else if r <= deck + thick {
            (if r == deck { '=' } else { '#' }, shade * 0.94)
        } else if u.abs() < 1.0 && r > under {
            return None;
        } else if r == under || u.abs() < 1.0 && r == under + 1 {
            ('-', shade * 0.8)
        } else {
            Stage::brick(c, r, 7, shade * 0.66)
        })
    });
}

/// Lotus and lily pads on a still pond, a bow of a bridge over it.
pub(super) fn lily_pond(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.14,
            ..HILLS
        },
        Layer {
            base: -0.07,
            amp: 0.05,
            ..WOODS
        },
        GRASS,
    ]);
    for i in 0..5 {
        let (off, h) = (
            [-0.47, 0.47, -0.36, 0.08, 0.36][i as usize],
            17.0 + 6.0 * s.h(i, 1),
        );
        let (c, foot, h) = (s.at(off), s.row(LILY_WATER) - 1, s.size(h));
        if s.free(c, s.span(5.0)) {
            cherry(s, c, foot, h, 0.56);
        }
    }
    let water = s.row(LILY_WATER);
    s.pond(water);
    let (a, b) = (s.at(0.1), s.at(if s.tall { 0.5 } else { 0.38 }));
    let high = s.size(10.0);
    bow_bridge(s, (a.min(b), a.max(b)), water + 1, high, 0.84);
    s.mirror(water + 1, s.size(14.0), 0.62);
    // Pads, more and larger toward the front, a flower on some.
    s.strew(110, 30, (0.12, 1.04), |st, c, r, near, key| {
        let half = (2.0 + 9.0 * near * (0.6 + 0.6 * st.h(key, 1))).round() as i64;
        if !st.open(c, r, half + 1, half / 3 + 1) {
            return;
        }
        let high = (half as f64 / 5.0).round() as i64;
        let notch = st.h(key, 2) * 1.6 - 0.8;
        st.mass((c - half, c + half), (r - high, r + high), |st, x, y| {
            let u = (x - c) as f64 / half as f64;
            let v = (y - r) as f64 / (high as f64 + 0.4);
            let d = u * u + v * v;
            let shade = 0.5 + 0.24 * near;
            if d > 1.0 {
                return None;
            }
            // The slit from its middle to the rim.
            if v > 0.0 && (u - notch * v).abs() < 0.1 {
                return Some(DARK);
            }
            Some(if high == 0 {
                (if u.abs() > 0.8 { '\'' } else { '=' }, shade)
            } else if d > 0.72 {
                (if v > 0.0 { '-' } else { '.' }, shade)
            } else {
                (if st.h(x, y) < 0.34 { '~' } else { ' ' }, shade * 0.7)
            })
        });
        st.keep((c - half, c + half), (r - high, r + high));
        if st.h(key, 3) < 0.34 && st.big {
            let shape = LOTUS[if near > 0.6 {
                0
            } else if near > 0.26 {
                1
            } else {
                2
            }];
            st.put(shape, c, r, 0.96, "");
            st.keep((c - 8, c + 8), (r - shape.len() as i64, r));
        }
    });
    if s.big {
        for (off, t) in [
            (0.49, 0.5),
            (-0.48, 0.62),
            (0.45, 1.0),
            (-0.44, 0.98),
            (-0.5, 0.3),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            s.put(REEDS[0], c, r, 0.76, "");
            s.put(REEDS[1], c + 7, r + 1, 0.7, "");
        }
    }
}

pub(super) const STILT_WATER: f64 = -0.02;

const HUT: &[&str] = &[
    r"             _/\_             ",
    r"          _.'/||\'._          ",
    r"       _.'/ / || \ \'._       ",
    r"    _.' / /  /||\  \ \ '._    ",
    r" _.'_/_/_/__/_||_\__\_\_\_'._ ",
    r"'''|'''''''''''''''''''''|''' ",
    r"   |  .---.  .---.  .--. |    ",
    r"   |  |###|  |   |  |##| |    ",
    r"   |  '---'  |  o|  '--' |    ",
    r"===|_________|___|_______|=== ",
    r"|--|--|--|--|--|--|--|--|--|-|",
];
const HUT_SMALL: &[&str] = &[
    r"       _/\_       ",
    r"    _.'/||\'._    ",
    r" _.'_/_/||\_\_'._ ",
    r"'''|''''''''''|'''",
    r"   | ##  __ # |   ",
    r"===|____|__|__|===",
];
const PIROGUE: &[&str] = &[
    r"       |          ",
    r"   .o. |          ",
    r"\_  #=/|       _/ ",
    r" \'-=======''--/  ",
];

/// Thatched huts over a lagoon, plank walks between them on posts.
pub(super) fn stilt_village(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.09,
            amp: 0.07,
            ..HILLS
        },
        Layer {
            base: -0.03,
            amp: 0.02,
            ..WOODS
        },
    ]);
    let water = s.row(STILT_WATER);
    for i in 0..9 {
        let c = (s.h(i, 1) * s.cols as f64) as i64;
        let (h, lean) = (s.size(11.0 + 5.0 * s.h(i, 2)), s.h(i, 3) * 1.2 - 0.6);
        if s.free(c, 8) {
            s.palm(c, water, h, lean, 0.44);
        }
    }
    s.pond(water);
    let huts: &[(f64, f64, bool)] = if s.tall {
        &[(0.24, 0.14, false), (-0.4, 0.16, true), (0.36, 0.5, true)]
    } else {
        &[
            (0.13, 0.08, true),
            (-0.44, 0.1, true),
            (0.27, 0.16, true),
            (0.4, 0.3, false),
            (-0.43, 0.48, false),
        ]
    };
    let mut decks = Vec::new();
    for &(off, t, small) in huts {
        let shape = if small { HUT_SMALL } else { HUT };
        let half = shape[0].len() as i64 / 2;
        let (c, deck) = (
            if s.tall {
                s.beside(off, half)
            } else {
                s.at(off)
            },
            s.row(t),
        );
        if !s.big || !s.free(c, half) {
            continue;
        }
        // Its legs, then the hut on them.
        let legs = s.size(if small { 5.0 } else { 8.0 });
        for x in (-half + 2..half).step_by(if small { 4 } else { 6 }) {
            for d in 1..=legs {
                s.dot(c + x, deck + d, ('|', 0.74));
            }
            s.dot(c + x - 1, deck + legs, ('~', 0.6));
            s.dot(c + x + 1, deck + legs, ('~', 0.6));
            for d in 1..legs {
                if s.h(c + x, d) < 0.6 {
                    s.faint(c + x, deck + legs + d, (':', 0.34));
                }
            }
        }
        s.put(shape, c, deck, 0.84, "#");
        let light = if s.lit { ('#', 0.4) } else { (':', 0.3) };
        for d in 0..legs {
            if s.h(c, d + 40) < 0.7 {
                s.dot(c - half / 3, deck + legs + d, light);
            }
        }
        s.keep((c - half, c + half), (deck - 11, deck + legs));
        decks.push((c, deck, half, legs));
    }
    // Walks from one to the next on the same side.
    for p in decks.windows(2) {
        let ((a, ra, ha, _), (b, rb, hb, _)) = (p[0], p[1]);
        let way = (b - a).signum();
        let (from, to) = (a + way * ha, b - way * hb);
        if (to - from) * way < 2 || !s.free((from + to) / 2, (to - from).abs() / 2) {
            continue;
        }
        let n = (to - from).abs();
        for i in 0..=n {
            let (c, r) = (from + way * i, ra + (rb - ra) * i / n);
            s.dot(c, r, ('=', 0.84));
            s.dot(c, r - 2, if i % 5 == 0 { ('|', 0.7) } else { ('-', 0.5) });
            if i % 5 == 0 {
                s.dot(c, r - 1, ('|', 0.7));
                for d in 1..6 {
                    s.dot(c, r + d, ('|', 0.6));
                }
            }
        }
    }
    if s.big {
        for (off, t, back) in [(0.2, 0.56, false), (-0.36, 0.84, true), (0.34, 0.86, false)] {
            let (c, r) = (s.at(off), s.row(t));
            if s.open(c, r, 11, 4) {
                let boat = s.facing(PIROGUE, back);
                s.put(&strs(&boat), c, r, 0.9, "");
                for x in -7..8 {
                    s.faint(c + x, r + 1, (if x % 3 == 0 { '~' } else { '-' }, 0.46));
                }
            }
        }
    }
}

pub(super) const SHIPS_WATER: f64 = -0.04;

/// A ship under full sail, `tall` rows from the water to the top of her
/// main mast, sailing away from the group.
fn tall_ship(s: &mut Stage, c: i64, line: i64, tall: i64, shade: f64) {
    let (t, w, way) = (tall as f64, s.wide, s.side);
    let x = |u: f64| c as f64 + way * u * t * w;
    let y = |v: f64| line as f64 - v * t;
    let long = 0.62;
    // The hull: sheer up to the bow and the stern, gun ports along it.
    let (a, b) = (x(-long) as i64, x(long) as i64);
    s.mass(
        (a.min(b) - 1, a.max(b) + 1),
        (y(0.26) as i64, line),
        |st, col, r| {
            let u = (col as f64 - c as f64) * way / (t * w * long);
            let up = (line - r) as f64 / t;
            let deck = 0.13 + 0.05 * u * u + if u < -0.62 { 0.06 } else { 0.0 };
            // In at the foot, out over the stem.
            let edge = 1.0 - (0.2 - up).max(0.0) * 0.9;
            if up > deck || u.abs() > edge {
                return None;
            }
            let step = 1.0 / t;
            Some(if up > deck - step {
                ('=', shade)
            } else if u.abs() > edge - 0.02 {
                (if (u > 0.0) == (way > 0.0) { '/' } else { '\\' }, shade)
            } else if (up - 0.08).abs() < step * 0.6 && (col.rem_euclid(5)) < 2 && u.abs() < 0.8 {
                (
                    '#',
                    if st.lit && u < -0.3 {
                        0.96
                    } else {
                        shade * 0.8
                    },
                )
            } else if up < 2.0 * step {
                ('%', shade * 0.7)
            } else if r % 2 == 0 {
                ('-', shade * 0.56)
            } else {
                DARK
            })
        },
    );
    // Masts, and on each its square sails, full of wind.
    for (m, &(u, high)) in [(-0.36, 0.84), (0.0, 1.0), (0.34, 0.9)].iter().enumerate() {
        let col = x(u) as i64;
        for r in y(high + 0.05) as i64..y(0.14) as i64 {
            s.dot(col, r, ('|', shade));
        }
        let mut foot = 0.24;
        for k in 0..4 {
            let (head, half) = (
                foot + (high - 0.24) * [0.31, 0.27, 0.2, 0.14][k],
                0.2 - 0.036 * k as f64,
            );
            let (r0, r1) = (y(head) as i64 + 1, y(foot) as i64);
            let wide = half * t * w;
            let n = (r1 - r0).max(1) as f64;
            let key = m as i64 * 10 + k as i64;
            s.mass(
                (col - wide as i64 - 4, col + wide as i64 + 4),
                (r0, r1),
                |st, a, r| {
                    let v = (r - r0) as f64 / n;
                    let full = 4.0 * v * (1.0 - v) * t * 0.026 * w * way;
                    let d = a as f64 - col as f64 - full;
                    let half = wide * (0.88 + 0.12 * v);
                    if d.abs() > half {
                        return None;
                    }
                    Some(if r == r0 {
                        ('=', shade)
                    } else if r == r1 {
                        (if d.abs() > half * 0.6 { '-' } else { '\'' }, shade)
                    } else if d.abs() > half - 1.0 {
                        // Bellied out: both its edges bow the same way.
                        (if (v < 0.5) == (way > 0.0) { '\\' } else { '/' }, shade)
                    } else if (d / half * 2.5).fract().abs() < 0.08 {
                        ('|', shade * 0.5)
                    } else if d * way < -half * 0.3 && st.h(a + key, r) < 0.3 {
                        ('.', shade * 0.56)
                    } else {
                        DARK
                    })
                },
            );
            foot = head;
        }
        for d in 1..4 {
            s.dot(col - way as i64 * d, y(high + 0.05) as i64, ('~', shade));
        }
        s.hide(col - 3, col + 3, y(high + 0.05) as i64);
    }
    // The bowsprit and its jibs, the spanker at the stern.
    let (tip, stem) = (
        (x(0.92) as i64, y(0.32) as i64),
        (x(0.58) as i64, y(0.19) as i64),
    );
    s.line(stem, tip, shade);
    for k in 0..3 {
        let f = f64::from(k) / 3.0;
        let low = (x(0.6 + 0.3 * f) as i64, y(0.22 + 0.1 * f) as i64);
        s.line(
            (x(0.36) as i64, y(0.72 - 0.14 * f) as i64),
            low,
            shade * 0.8,
        );
    }
    s.line(
        (x(-0.36) as i64, y(0.6) as i64),
        (x(-0.66) as i64, y(0.5) as i64),
        shade,
    );
    s.line(
        (x(-0.66) as i64, y(0.5) as i64),
        (x(-0.7) as i64, y(0.24) as i64),
        shade * 0.8,
    );
    s.line(
        (x(-0.36) as i64, y(0.25) as i64),
        (x(-0.7) as i64, y(0.24) as i64),
        shade,
    );
    // Foam at her side.
    for i in 0..(t * w * 1.5) as i64 {
        let u = -0.72 + 1.5 * s.h(i, c);
        let d = (s.h(i, c + 1) * 2.4) as i64;
        s.dot(
            x(u) as i64,
            line + d,
            (['~', '-', '*', '~'][(i % 4) as usize], 0.6),
        );
    }
}

/// Ships under full sail on the open sea, gulls round them.
pub(super) fn tall_ships(s: &mut Stage) {
    s.sun();
    let sea = s.row(SHIPS_WATER);
    s.sea(sea);
    let fleet: &[(f64, f64, f64)] = if s.tall {
        &[(-0.34, 0.0, 9.0), (0.18, 0.18, 32.0)]
    } else {
        &[
            (0.06, -0.02, 7.0),
            (-0.3, 0.0, 9.0),
            (-0.44, 0.06, 20.0),
            (0.3, 0.24, 52.0),
        ]
    };
    for &(off, t, tall) in fleet {
        let line = s.row(t);
        s.fit(off, tall * 0.66, |s, c| {
            let tall = s.size(tall);
            tall_ship(s, c, line, tall, 0.5 + 0.0076 * tall as f64);
        });
    }
    for i in 0..9 {
        let c = (s.h(i, 60) * s.cols as f64) as i64;
        let r = s.row(-0.2 - 0.5 * s.h(i, 61));
        for (d, g) in [(-2, '\\'), (-1, '_'), (0, 'v'), (1, '_'), (2, '/')] {
            s.faint(c + d, r - i64::from(d == -2 || d == 2), (g, 0.6));
        }
    }
}

pub(super) const MILL_WATER: f64 = 0.2;

/// A stone mill by a stream, its wheel turning, an old bridge.
pub(super) fn watermill(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.13,
            ..HILLS
        },
        Layer {
            base: -0.06,
            ..WOODS
        },
        GRASS,
    ]);
    for i in 0..10 {
        let c = (s.h(i, 1) * s.cols as f64) as i64;
        let (foot, h) = (
            s.row(0.03 + 0.05 * s.h(i, 2)),
            s.size(13.0 + 8.0 * s.h(i, 3)),
        );
        if s.free(c, 9) {
            s.tree(c, foot, h, 0.42, 0.06);
        }
    }
    let water = s.row(MILL_WATER);
    s.pond(water);
    let way = s.side as i64;
    let c = s.beside(
        if s.tall { 0.22 } else { 0.3 },
        s.span(if s.tall { 12.0 } else { 8.0 }),
    );
    let (half, foot) = (s.span(8.0), water + 1);
    let (wall, high) = (s.size(15.0), s.size(8.0));
    // The mill: rough stone, a steep roof.
    let (c0, c1, top) = (c - half, c + half, foot - wall);
    let lit = s.lit;
    s.mass((c0, c1), (top, foot), |st, x, r| {
        Some(if x == c0 || x == c1 {
            ('|', 0.84)
        } else {
            let (k, j) = ((x + (r / 2 % 2) * 4).div_euclid(8), r / 2);
            match st.h(k, j) {
                h if h < 0.5 && r % 2 == 0 => ('_', 0.44),
                h if h < 0.4 && (x + (r / 2 % 2) * 4) % 8 == 0 => ('|', 0.44),
                h if h > 0.9 => (':', 0.4),
                _ => DARK,
            }
        })
    });
    s.roof((c0, c1), top, high, 0.86, '=');
    for (dx, dy) in [(-half / 2, 4), (half / 2, 4), (half / 2, 9), (0, -2)] {
        for x in -3..=3i64 {
            for y in 0..4 {
                let m = if x.abs() == 3 {
                    ('|', 0.84)
                } else if y == 0 || y == 3 {
                    (if y == 0 { '_' } else { '=' }, 0.84)
                } else if lit {
                    ('#', 0.98)
                } else {
                    (':', 0.5)
                };
                if s.big {
                    s.dot(c + dx + x, top + dy + y, m);
                }
            }
        }
    }
    s.keep((c0 - 2, c1 + 2), (top - high, foot));
    // The wheel on its side toward the group, water over it from a flume.
    let size = s.size(9.0) as f64;
    let hub = (
        c - way * (half + (size * s.wide) as i64 + 2),
        foot - s.size(5.0),
    );
    let (reach, r) = ((size * 1.1 * s.wide) as i64, size as i64 + 1);
    if s.free(hub.0, reach) {
        s.mass(
            (hub.0 - reach, hub.0 + reach),
            (hub.1 - r, hub.1 + r),
            |st, a, b| {
                let (u, v) = (
                    (a - hub.0) as f64 / st.wide / size,
                    (b - hub.1) as f64 / size,
                );
                let d = (u * u + v * v).sqrt();
                if d > 1.04 {
                    return None;
                }
                // Spokes: near a multiple of an eighth of a turn.
                let spoke = [(1.0, 0.0), (0.0, 1.0), (0.707, 0.707), (0.707, -0.707)]
                    .iter()
                    .any(|&(x, y)| (u * y - v * x).abs() < 0.05);
                let paddle = (0..12).any(|k| {
                    let a = f64::from(k) * std::f64::consts::FRAC_PI_6 + 0.2;
                    (u * sin(a) - v * sin(a + std::f64::consts::FRAC_PI_2)).abs() < 0.06
                });
                let g = match (u.abs(), v.abs()) {
                    (x, y) if y > x * 1.6 => '-',
                    (x, y) if x > y * 1.6 => '|',
                    _ if (u > 0.0) == (v > 0.0) => '/',
                    _ => '\\',
                };
                Some(match d {
                    d if d > 0.86 => (if paddle { '#' } else { g }, 0.96),
                    d if d > 0.74 => (if paddle { '=' } else { ' ' }, 0.84),
                    d if d > 0.66 => (g, 0.86),
                    d if d < 0.13 => ('O', 0.96),
                    _ if spoke => (
                        if u.abs() < 0.06 {
                            '|'
                        } else if v.abs() < 0.06 {
                            '-'
                        } else if (u > 0.0) == (v > 0.0) {
                            '\\'
                        } else {
                            '/'
                        },
                        0.84,
                    ),
                    _ => DARK,
                })
            },
        );
        let flume = hub.1 - r - 1;
        for d in -reach - 2..reach + half / 2 {
            s.dot(hub.0 + way * d, flume, ('=', 0.8));
        }
        for y in flume + 1..water + 3 {
            for d in 0..3 {
                let m = (if s.h(y, d) < 0.6 { '|' } else { ':' }, 0.66);
                s.dot(hub.0 - way * (reach + 1 + d), y, m);
            }
        }
        for i in 0..50 {
            let x = hub.0 + ((s.h(i, 70) - 0.5) * reach as f64 * 3.0) as i64;
            let y = water + 1 + (s.h(i, 71) * 3.0) as i64;
            s.dot(x, y, (['~', '*', 'o', '.'][(i % 4) as usize], 0.7));
        }
        s.keep((hub.0 - reach, hub.0 + reach), (flume, water + 3));
    }
    // The bridge at the far side.
    let (a, b) = (s.at(-0.27), s.at(-0.5));
    let high = s.size(8.0);
    bow_bridge(s, (a.min(b), a.max(b)), water + 1, high, 0.74);
    s.mirror(water + 1, s.size(12.0), 0.5);
    // The near bank.
    s.land(&[Layer {
        base: 0.28,
        amp: 0.05,
        outline: Some(0.66),
        label: "mill_bank",
        ..GRASS
    }]);
    s.scatter(
        50,
        70,
        (0.72, 1.0),
        &[
            FERNS[1], FLOWERS[1], FLOWERS[3], TUFTS[0], STONES[0], REEDS[1],
        ],
        0.72,
    );
}

const BEACH_HUT: &[&str] = &[
    r"       /\       ",
    r"     _/  \_     ",
    r"   _/  /\  \_   ",
    r" _/   |##|   \_ ",
    r"/______''______\",
    r" | | |____| | | ",
    r" | | |    | | | ",
    r" | | |    | | | ",
    r" | | |   o| | | ",
    r" | | |    | | | ",
    r" |_|_|____|_|_| ",
    r" '---/====\---' ",
];
const PARASOL: &[&str] = &[
    r"       _.-^-._       ",
    r"   _.-' / | \ '-._   ",
    r" .'    /  |  \    '. ",
    r"'-.._.'-._|_.-'._..-'",
    r"          |          ",
    r"          |   __     ",
    r"  ___     |  / /     ",
    r" /__/_____|_/_/      ",
    r" |  |     | |  |     ",
];
const BOARDS: &[&str] = &[
    r" /\  /\  ",
    r" ||  |*\ ",
    r" |*| | | ",
    r" | | |*| ",
    r" |*| | | ",
    r" \ / \ / ",
    r" _v_ _v_ ",
];
const BALL: &[&str] = &[r" .-. ", r"/ |\\", r"\_|_/"];
const CASTLE: &[&str] = &[r"   !     ", r" _|^|_ _ ", r"|=|_|=|=|", r"|_|_|_|_|"];

/// Painted huts in a row on the sand, parasols and palms, surf.
pub(super) fn beach_huts(s: &mut Stage) {
    s.sun();
    s.land(&[Layer {
        base: -0.05,
        amp: 0.05,
        ..HILLS
    }]);
    let sea = s.row(-0.06);
    s.sea(sea);
    if s.big {
        let (c, r) = (s.at(0.18), sea + 1);
        s.put(
            &[r"    /|   ", r"   / |\  ", r"  /__|_\ ", r" \_____/ "],
            c,
            r,
            0.7,
            "",
        );
    }
    // The sand, its edge wet and bowed.
    let first = s.row(0.1);
    let edge = move |st: &Stage, c: i64| {
        let u = c as f64 / st.cols as f64;
        let bay = 9.0 * (u - 0.5) * (u - 0.5) * 4.0 * st.ctx.row_scale();
        first + 3 - bay as i64 + ((st.wave(5, c as f64 * 0.03) - 0.5) * 5.0) as i64
    };
    s.mass((0, s.cols - 1), (first - 12, s.rows), |st, c, r| {
        let d = r - edge(st, c);
        Some(match d {
            d if d < 0 => return None,
            0 => ('~', 0.72),
            1 => (if st.h(c, r) < 0.6 { '*' } else { '~' }, 0.56),
            3 => (if st.h(c / 3, 4) < 0.7 { '-' } else { ' ' }, 0.4),
            _ => match st.noise(6, c as f64 * 0.05, r as f64 * 0.34) {
                n if n > 0.62 => (':', 0.36),
                n if n > 0.57 => ('.', 0.34),
                _ if st.h(c, r) < 0.01 => ('\'', 0.44),
                _ => DARK,
            },
        })
    });
    let n = if s.tall { 2 } else { 4 };
    for i in 0..n {
        let c = s.at(if s.tall {
            0.3 + 0.13 * i as f64
        } else {
            0.115 + 0.112 * i as f64
        });
        let foot = s.row(0.34);
        if s.big && s.put(BEACH_HUT, c, foot, 0.84, "#") {
            // Each striped or plain in its own way.
            if i % 2 == 1 {
                for r in foot - 6..foot - 1 {
                    for x in [-7, -5, 5] {
                        s.dot(c + x, r, ('#', 0.6));
                    }
                }
            }
            s.keep((c - 9, c + 9), (foot - 12, foot));
        }
    }
    for (off, t, h, lean) in [
        (0.49, 0.5, 31.0, -0.7),
        (-0.46, 0.4, 27.0, 0.7),
        (-0.38, 0.28, 19.0, -0.5),
    ] {
        let (c, foot, h) = (s.at(off), s.row(t), s.size(h));
        if s.free(c, s.span(4.0)) {
            s.palm(c, foot, h, lean * s.side, 0.76);
            s.keep((c - 4, c + 4), (foot - 9, foot + 1));
        }
    }
    for (off, t, shape) in [
        (0.2, 0.74, PARASOL),
        (0.38, 0.84, PARASOL),
        (-0.4, 0.82, PARASOL),
        (0.3, 0.56, BOARDS),
        (0.12, 0.9, BALL),
        (0.29, 0.94, CASTLE),
    ] {
        let (c, r) = (s.at(off), s.row(t));
        let half = shape[0].len() as i64 / 2;
        if s.big && s.open(c, r, half, shape.len() as i64) && s.put(shape, c, r, 0.9, "") {
            s.keep((c - half, c + half), (r - shape.len() as i64, r));
        }
    }
    s.scatter(
        34,
        70,
        (0.3, 1.0),
        &[&["*"], &["<"], &[".o."], &["_v_"]],
        0.7,
    );
}

pub(super) const SUNKEN_WATER: f64 = -0.06;

const STATUE: &[&str] = &[
    r"       .-'''-.       ",
    r"      / ~~~~~ \      ",
    r"     | ~~   ~~ |     ",
    r"     |  o   o  |     ",
    r"     |    >    |     ",
    r"     |  '---'  |     ",
    r"      \  '-'  /      ",
    r"  _.---'-----'---._  ",
    r".'    \  \|/  /    '.",
    r"|  |   \  |  /   |  |",
];
const ARCH_ROW: &[&str] = &[
    r"=======================",
    r"| _ _  |  _ _  |  _ _ |",
    r"|/   \ | /   \ | /   \|",
    r"|     |||     |||     |",
    r"|     |||     |||     |",
];

/// The top of a drowned city: towers, domes, a great head, all in still
/// water.
pub(super) fn sunken_city(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.06,
        ..HILLS
    }]);
    let water = s.row(SUNKEN_WATER);
    s.pond(water);
    // Far off, a skyline of broken towers.
    for i in 0..24 {
        let c = ((i as f64 + s.h(i, 1)) / 24.0 * s.cols as f64) as i64;
        let (half, high) = (
            (1.0 + 3.0 * s.h(i, 2)) as i64,
            s.size(3.0 + 9.0 * s.h(i, 3)),
        );
        if s.free(c, half) {
            s.block(
                (c - half, c + half),
                (water - high, water + 1),
                0.4,
                (0, 1),
                0.0,
            );
        }
    }
    s.mirror(water, s.size(6.0), 0.5);
    // A tower that leans, with broken floors.
    let tower =
        |s: &mut Stage, off: f64, t: f64, (half, high): (f64, f64), lean: f64, shade: f64| {
            let (c, foot) = (s.at(off), s.row(t));
            let (half, high) = (s.span(half), s.size(high));
            if !s.free(c, half + high / 5) {
                return;
            }
            let top = foot - high;
            let lit = s.lit;
            s.mass((c - half * 3, c + half * 3), (top, foot), |st, x, r| {
                let up = (foot - r) as f64;
                let u = x - c - (up * lean * st.side) as i64;
                let jag = top + ((st.wave(c as u64, x as f64 * 0.3)) * 7.0) as i64;
                if u.abs() > half || r < jag {
                    return None;
                }
                let (floor, bay) = ((foot - r).rem_euclid(5), (u + half).rem_euclid(6));
                Some(if u.abs() == half {
                    ('|', shade)
                } else if r == jag {
                    ('^', shade)
                } else if floor == 0 {
                    ('=', shade * 0.84)
                } else if (2..=3).contains(&floor) && (2..=4).contains(&bay) {
                    let dead = st.h((u + half) / 6 + c, (foot - r) / 5) < 0.9;
                    if dead || !lit {
                        (if bay == 2 { ':' } else { '.' }, shade * 0.7)
                    } else {
                        ('#', 0.96)
                    }
                } else if st.noise(c as u64, x as f64 * 0.12, r as f64 * 0.3) > 0.6 {
                    st.leaves(x, r, 0.16, shade * 0.8)
                } else {
                    DARK
                })
            });
            for x in -half - 2..=half + 2 {
                s.dot(c + x, foot, (if x % 2 == 0 { '~' } else { '-' }, 0.66));
            }
            s.keep((c - half - 2, c + half + 2), (top, foot + 1));
        };
    tower(s, 0.1, 0.06, (3.0, 19.0), -0.1, 0.56);
    tower(s, 0.47, 0.14, (5.0, 31.0), -0.12, 0.64);
    tower(s, -0.46, 0.1, (4.4, 25.0), 0.14, 0.6);
    // A dome on its drum, half under.
    let (c, foot) = (s.at(if s.tall { 0.24 } else { 0.27 }), s.row(0.14));
    let (half, high) = (s.span(11.0), s.size(13.0));
    if s.free(c, half) {
        let drum = s.size(6.0);
        s.form(
            c,
            (foot - drum - high, foot - drum),
            0.8,
            |v| half as f64 * Stage::bow(v, high),
            |st, u, v, c, r| {
                let rib = (u * 4.0 / (0.3 + 0.7 * v)).fract().abs() < 0.12;
                let broken = st.noise(9, c as f64 * 0.1, r as f64 * 0.26) > 0.64;
                if broken {
                    ('#', 0.36)
                } else if rib {
                    ('|', 0.5)
                } else if st.h(c, r) < Stage::round(u) * 0.6 {
                    (':', 0.56)
                } else {
                    DARK
                }
            },
        );
        s.mass(
            (c - half - 2, c + half + 2),
            (foot - drum, foot),
            |_, x, r| {
                Some(match (r - foot + drum, (x - c).rem_euclid(6)) {
                    (0 | 1, _) => ('=', 0.84),
                    (_, 0 | 1) => ('|', 0.8),
                    (2, _) => ('-', 0.5),
                    _ => DARK,
                })
            },
        );
        s.dot(c, foot - drum - high - 1, ('!', 0.9));
        s.dot(c, foot - drum - high - 2, ('+', 0.9));
        s.keep((c - half - 2, c + half + 2), (foot - drum - high, foot + 1));
    }
    s.mirror(s.row(0.14), s.size(11.0), 0.55);
    if s.big {
        for (off, t, shape) in [
            (0.16, 0.52, STATUE),
            (0.4, 0.56, ARCH_ROW),
            (-0.42, 0.6, STATUE),
            (0.33, 0.9, ARCH_ROW),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, 4) && s.put(shape, c, r, 0.84, "") {
                for d in 0..5 {
                    for x in -half - 1..=half + 1 {
                        if s.h(c + x, d) < 0.62 - 0.12 * d as f64 {
                            s.dot(c + x, r + 1 + d, (if d % 2 == 0 { '~' } else { '-' }, 0.56));
                        }
                    }
                }
                s.keep((c - half, c + half), (r - 11, r + 3));
            }
        }
    }
    // Shoals of small fish under it all.
    s.strew(26, 80, (0.3, 1.0), |st, c, r, near, key| {
        if near > 0.2 && st.open(c, r, 6, 3) {
            for k in 0..5 {
                let (x, y) = (
                    (st.h(key, k) * 12.0) as i64,
                    (st.h(key, k + 9) * 3.0) as i64,
                );
                st.dot(c + x, r + y, ('>', 0.5));
                st.dot(c + x + 1, r + y, ('<', 0.5));
            }
        }
    });
}

pub(super) const RIVER_WATER: f64 = 0.02;

const STEAMER: &[&str] = &[
    r"            _        _                                         ",
    r"           |=|      |=|                                        ",
    r"           | |      | |      _______                           ",
    r"           | |      | |     /_______\                          ",
    r"    !      | |      | |     | #|#|# |          !               ",
    r"    |   ___|_|______|_|_____|_|_|_|_|______    |               ",
    r"    |  /___________________________________\   |   .-------.   ",
    r"    |  | # | # | # | # | # | # | # | # | # |   | .'\  |  /'. ",
    r"  __|__|___|___|___|___|___|___|___|___|___|___|_|--\-|-/--| ",
    r" /__|_________________________________________|__|---=O=---| ",
    r" |  | # # | # # | # # | # # | # # | # # | # # |  |--/-|-\--| ",
    r" |  |     |     |     |     |     |     |     |  |./  |  \.| ",
    r"_|==|=====|=====|=====|=====|=====|=====|=====|==|'.__|__.'| ",
    r"\____________________________________________________/~*~*~* ",
];

/// A paddle steamer on a wide river, smoke from her stacks.
pub(super) fn riverboat(s: &mut Stage) {
    s.sun();
    s.land(&[
        Layer {
            base: -0.07,
            ..HILLS
        },
        Layer {
            base: -0.025,
            amp: 0.03,
            ..WOODS
        },
    ]);
    let water = s.row(RIVER_WATER);
    s.pond(water);
    s.mirror(water, s.size(6.0), 0.5);
    let (c, line) = (
        s.at(if s.tall { 0.1 } else { 0.28 }),
        s.row(if s.tall { 0.5 } else { 0.32 }),
    );
    let boat = s.facing(STEAMER, false);
    if s.big {
        s.stamp(&strs(&boat), c, line, 0.9, "#");
        let way = s.side as i64;
        let wide = STEAMER[0].len() as i64;
        for x in -wide / 2 - 4..=wide / 2 + 12 {
            for d in 1..5 {
                let wake = x > wide / 2 - 8;
                if s.h(x, d) < if wake { 0.8 } else { 0.5 } - 0.1 * d as f64 {
                    s.dot(
                        c - way * x,
                        line + d,
                        (['~', '-', '*', '~'][(x.rem_euclid(4)) as usize], 0.6),
                    );
                }
            }
        }
        // Her lamps in the water.
        for k in 0..8 {
            for d in 2..7 {
                if s.h(k, d + 20) < 0.5 {
                    let on = if s.lit { 0.6 } else { 0.36 };
                    s.dot(c - way * (wide / 2 - 8 - k * 6), line + d, ('"', on));
                }
            }
        }
        for stack in [13, 22] {
            let x = c + way * (wide / 2 - stack);
            for d in 0..34i64 {
                let t = d as f64 / 34.0;
                let half = 1.0 + 7.0 * t;
                let (px, py) = (
                    x as f64 - way as f64 * d as f64 * 1.9,
                    line as f64 - 14.0 - 13.0 * smoothstep(0.0, 1.0, t),
                );
                for k in 0..(half * 2.0) as i64 {
                    let a = px + (s.h(k, d + stack) - 0.5) * half * 2.4;
                    let b = py + (s.h(k + 40, d + stack) - 0.5) * half * 0.7;
                    if s.free(a as i64, 1) || b < s.row(-0.4) as f64 {
                        let g = ['o', '~', '.', '\''][(k % 4) as usize];
                        s.dot(a as i64, b as i64, (g, 0.6 - 0.36 * t));
                    }
                }
            }
        }
        s.keep((c - wide / 2, c + wide / 2), (line - 16, line + 5));
    }
    // The near bank: reeds and an old jetty with a rowing boat.
    let bank = s.at(-0.3);
    let way = s.side as i64;
    s.mass((0, s.cols - 1), (s.row(0.6), s.rows), |st, c, r| {
        let x = (bank - c) * way;
        let top = st.row(0.98)
            - (clamp01(x as f64 / st.cols as f64 * 4.0) * st.rows as f64 * 0.1) as i64
            + ((st.wave(4, c as f64 * 0.05) - 0.5) * 5.0) as i64;
        (x > 0 && r >= top).then(|| {
            if r == top {
                ('_', 0.66)
            } else if st.h(c, r) < 0.16 {
                ('\'', 0.44)
            } else {
                DARK
            }
        })
    });
    if s.big {
        for (i, off) in [-0.34, -0.38, -0.43, -0.48, 0.46, 0.5, 0.42]
            .into_iter()
            .enumerate()
        {
            let (c, r) = (s.at(off), s.row(0.98) - (i as i64 % 3));
            s.put(REEDS[i % 2], c, r, 0.76, "");
        }
        let (c, r) = (s.at(0.2), s.row(0.92));
        s.put(
            &[
                r"\_                _/",
                r" \'-._________.-'/ ",
                r"  \_=====_====__/  ",
            ],
            c,
            r,
            0.84,
            "",
        );
    }
}
