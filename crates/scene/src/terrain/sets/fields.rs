//! Fields: a pumpkin patch, a farm, tulips, an orchard, a hedge maze,
//! beehives, a steam train.

use super::super::layers::Layer;
use super::super::stage::*;
use super::woods::{FERNS, FLOWERS, STONES, TUFTS};
use crate::math::{clamp01, smoothstep};

/// A drawing as it faces, for [`Stage::put`].
pub(super) fn strs(shape: &[String]) -> Vec<&str> {
    shape.iter().map(String::as_str).collect()
}

const JACK: &[&str] = &[
    r"         _||_         ",
    r"    _.-'' || ''-._    ",
    r"  .'  |   ||   |  '.  ",
    r" /  /\ |  ||  | /\  \ ",
    r"|  /##\ | || | /##\  |",
    r"| /____\  /\  /____\ |",
    r"|        /__\        |",
    r"| \##\/\##\/##/\/##/ |",
    r" \  '-.########.-'  / ",
    r"  '._  '------'  _.'  ",
    r"     ''--.__.--''     ",
];
const JACK_SMALL: &[&str] = &[
    r"     _|_     ",
    r"  .-' | '-.  ",
    r" / /\ | /\ \ ",
    r"| '##' '##' |",
    r"|  \######/ |",
    r" \_ '-__-' / ",
    r"   '--^--'   ",
];
const PUMPKINS: [&[&str]; 3] = [
    &[
        r"    _|_    ",
        r" .-' | '-. ",
        r"/  | | |  \",
        r"\  | | |  /",
        r" '-.___.-' ",
    ],
    &[r"   ,   ", r" .-|-. ", r"/ | | \", r"\_|_|_/"],
    &[r" _,_ ", r"/ | \", r"\_|_/"],
];
const SCARECROW: &[&str] = &[
    r"        ___        ",
    r"       /   \       ",
    r"     _/=====\_     ",
    r"      |o   o|      ",
    r"      | .^. |      ",
    r"      '\_=_/'      ",
    r",,=____/#X#\____=,,",
    r"'<| : :|#X#|: : |>'",
    r" '=='-'|#X#|'-'==' ",
    r"       |#X#|       ",
    r"      _|###|_      ",
    r"      ',-|-,'      ",
    r"         |         ",
    r"         |         ",
    r"         |         ",
];
const CROW: &[&str] = &[r" _ ", r"<%\_", r" \%%>", r"  ' "];
const FARMHOUSE: &[&str] = &[
    r"     _              ",
    r"    | |____________ ",
    r"   /'-'  '   '  '  \",
    r"  /_________________\",
    r"   | #  _  # |  #  |",
    r"   |   | |   |     |",
    r"   |___|_|___|_____|",
];

/// Stalks of maize with their cobs, `n` of them across columns.
fn maize(s: &mut Stage, (c0, c1): (i64, i64), foot: i64, tall: i64, shade: f64) {
    for c in (c0..c1).step_by(3) {
        let (x, h) = (
            c + (s.h(c, 1) * 2.0) as i64,
            tall - (s.h(c, 2) * tall as f64 * 0.3) as i64,
        );
        if !s.free(x, 3) {
            continue;
        }
        for d in 0..h {
            s.dot(x, foot - d, ('|', shade * 0.8));
            match (d + c) % 5 {
                0 => {
                    s.dot(x - 1, foot - d, ('\\', shade));
                    s.dot(x - 2, foot - d - 1, ('\'', shade));
                }
                3 => {
                    s.dot(x + 1, foot - d, ('/', shade));
                    s.dot(x + 2, foot - d - 1, ('\'', shade));
                }
                4 if s.h(c, d) < 0.4 => s.dot(x + 1, foot - d, ('%', shade)),
                _ => (),
            }
        }
        s.dot(x, foot - h, ('*', shade));
        s.hide(x - 2, x + 2, foot - h);
    }
}

/// Posts and rails across the field in front of it all.
pub(super) fn fence(s: &mut Stage, (c0, c1): (i64, i64), foot: i64, tall: i64, shade: f64) {
    let gap = s.span(5.0).max(4);
    for c in c0.max(0)..=c1.min(s.cols - 1) {
        if !s.free(c, 1) {
            continue;
        }
        let post = (c - c0).rem_euclid(gap) < 2;
        for d in 0..=tall {
            if post {
                s.dot(c, foot - d, ('|', shade));
            } else if d == tall - 1 || d == tall / 2 {
                s.dot(c, foot - d, ('=', shade * 0.86));
            }
        }
        s.hide(c, c, foot - tall);
    }
}

/// Pumpkins in rows, lit faces among them, a scarecrow over it all.
pub(super) fn pumpkins(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.08,
            ..HILLS
        },
        WOODS,
        GRASS,
    ]);
    let (c, r) = (s.at(-0.42), s.row(0.06));
    s.put(FARMHOUSE, c, r, 0.5, "#");
    // Maize at the edge of the field.
    let (a, b) = (s.at(0.1), s.at(0.5));
    let (foot, tall) = (s.row(0.08), s.size(10.0));
    maize(s, (a.min(b), a.max(b)), foot, tall, 0.5);
    let (c, r) = (s.beside(if s.tall { 0.26 } else { 0.23 }, 10), s.row(0.34));
    if s.big && s.put(SCARECROW, c, r, 0.9, "") {
        s.keep((c - 10, c + 10), (r - 15, r));
        s.put(CROW, c + 7, r - 9, 0.94, "");
    }
    for (off, t, shape) in [
        (0.38, 0.62, JACK),
        (0.12, 0.56, JACK_SMALL),
        (-0.4, 0.5, JACK_SMALL),
        (0.27, 0.86, JACK_SMALL),
        (-0.3, 0.92, JACK),
    ] {
        let (c, r) = (s.at(off), s.row(t));
        let half = shape[0].len() as i64 / 2;
        if s.big && s.open(c, r, half, 6) && s.put(shape, c, r, 0.82, "#") {
            s.keep(
                (c - half - 1, c + half + 1),
                (r - shape.len() as i64, r + 1),
            );
        }
    }
    s.scatter(54, 70, (0.14, 1.0), &PUMPKINS, 0.72);
    // Vines over the ground between them.
    s.strew(60, 90, (0.14, 1.0), |st, c, r, near, key| {
        let long = (6.0 + 16.0 * near) as i64;
        for x in 0..long {
            let y = r + ((st.wave(key as u64, x as f64 * 0.16) - 0.5) * 4.0) as i64;
            let g = ['~', '-', '~', '&'][(x % 4) as usize];
            st.faint(c + x, y, (g, 0.42));
        }
    });
}

const BARN: &[&str] = &[
    r"               ___               ",
    r"          _.-''   ''-._          ",
    r"      _.-'             '-._      ",
    r"    .'         ___         '.    ",
    r"   /          |\ /|          \   ",
    r"  /           |_X_|           \  ",
    r" /_____________________________\ ",
    r" |    |    ___________    |    | ",
    r" |    |   |\    |    /|   |    | ",
    r" | ## |   | \   |   / |   | ## | ",
    r" | ## |   |  \  |  /  |   | ## | ",
    r" |    |   |   \ | /   |   |    | ",
    r" |    |   |   / | \   |   |    | ",
    r" |    |   |  /  |  \  |   |    | ",
    r" |____|___|_/___|___\_|___|____| ",
];
const COWS: [&[&str]; 2] = [
    &[
        r" ^___^                ",
        r" /o o\_____________   ",
        r" \ _ /  @@@     @@ \  ",
        r"  '-'|   @@  @@@    |\",
        r"     |_@________@___| '",
        r"      ||  |   |  ||   ",
        r"      ||  '   '  ||   ",
    ],
    &[
        r"      _____________   ",
        r"     /  @@    @@@  \  ",
        r"  __/|   @@@   @    |\",
        r" /o  |_____@@_______| '",
        r" \_^^ || |     |  ||  ",
        r",.\|/,||.,..,..,..||.,",
    ],
];
const TRACTOR: &[&str] = &[
    r"             _______ ",
    r"      |     /   |   |",
    r"      |    /    |   |",
    r"  ____|___/_____|___|",
    r" | ==== |      .---. ",
    r" | ==== |___ .'  _  '.",
    r" '-.---.-'  |  /o\  |",
    r"  / .o. \---|  \_/  |",
    r"  \_'-'_/    '.___.' ",
];
const BALES: [&[&str]; 2] = [
    &[
        r"  .-==-.___ ",
        r" / .--. \  \",
        r"| | @@ | |  |",
        r" \ '--' /__/",
        r"  '-==-'    ",
    ],
    &[r" .-._ ", r"|@| |", r" '-'' "],
];

/// A wind pump: a fan on a tower of struts.
pub(super) fn wind_pump(s: &mut Stage, c: i64, foot: i64, tall: i64, shade: f64) {
    let (top, half) = (foot - tall, (tall as f64 * 0.16 * s.wide) as i64);
    for d in [-half, half] {
        s.line((c + d.signum(), top), (c + d, foot), shade);
    }
    let w = |r: i64| half * (r - top) / tall;
    for r in (top + 3..foot).step_by(5) {
        s.line((c - w(r), r), (c + w(r + 4), r + 4), shade * 0.6);
        s.line((c + w(r), r), (c - w(r + 4), r + 4), shade * 0.6);
    }
    let size = tall as f64 * 0.24;
    for i in 0..12 {
        let a = f64::from(i) * std::f64::consts::TAU / 12.0 + 0.13;
        let (x, y) = (
            crate::math::sin(a + std::f64::consts::FRAC_PI_2),
            crate::math::sin(a),
        );
        for d in 1..=size as i64 {
            let (x, y) = (x * d as f64 * s.wide, y * d as f64);
            let g = match (x.abs(), y.abs() * s.wide) {
                (x, y) if y < x * 0.4 => '-',
                (x, y) if x < y * 0.4 => '|',
                _ if (x > 0.0) == (y > 0.0) => '\\',
                _ => '/',
            };
            s.dot(c + x.round() as i64, top + y.round() as i64, (g, shade));
        }
    }
    s.dot(c, top, ('O', shade));
    let way = -s.side as i64;
    for d in 2..(size * 1.7) as i64 {
        s.dot(c + way * d * 2, top, ('=', shade));
        s.dot(c + way * d * 2 + 1, top, ('=', shade));
    }
    let reach = (size * s.wide) as i64;
    s.hide(c - reach, c + reach, top - size as i64);
}

/// A barn and its silos, cows and bales about, a tractor in the field.
pub(super) fn farm(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.1,
            ..HILLS
        },
        Layer {
            base: -0.04,
            ..WOODS
        },
        GRASS,
    ]);
    // Furrows in the far fields.
    for i in 0..5 {
        let r = s.row(0.03 + 0.03 * i as f64);
        for c in 0..s.cols {
            if (c + i * 7).rem_euclid(9) < 6 {
                s.faint(c, r, (if i % 2 == 0 { '-' } else { '.' }, 0.36));
            }
        }
    }
    let (c, foot) = (s.beside(if s.tall { 0.18 } else { 0.24 }, 17), s.row(0.2));
    let way = s.side as i64;
    for k in 0..2 {
        let x = c + way * (s.span(13.0) + k * s.span(8.0));
        let (half, top) = (s.span(3.0), foot - s.size(20.0 - 4.0 * k as f64));
        s.form(
            x,
            (top, foot - 1),
            0.7,
            |v| {
                half as f64
                    * (1.0 - (1.0 - (v / 0.16).min(1.0)) * (1.0 - (v / 0.16).min(1.0))).sqrt()
            },
            |_, u, v, c, r| match r.rem_euclid(3) {
                _ if u > 0.55 && v > 0.12 => (':', 0.5),
                0 if v > 0.14 => ('-', 0.5),
                _ if v > 0.14 && c == x => ('|', 0.4),
                _ => DARK,
            },
        );
        s.keep((x - half, x + half), (top, foot));
    }
    if s.big {
        s.put(BARN, c, foot, 0.84, "#");
    }
    s.keep((c - 17, c + 17), (foot - 15, foot));
    let (c, r) = (s.at(-0.43), s.row(0.14));
    if s.free(c, 8) {
        let h = s.size(26.0);
        wind_pump(s, c, r, h, 0.62);
    }
    let r = s.row(0.34);
    let (a, b) = (s.at(0.08), s.at(0.5));
    fence(s, (a.min(b), a.max(b)), r, 3, 0.66);
    s.keep((a.min(b), a.max(b)), (r - 3, r));
    for (off, t, shape, back) in [
        (0.17, 0.56, COWS[0], false),
        (0.4, 0.7, COWS[1], true),
        (0.27, 0.92, COWS[0], true),
        (-0.42, 0.44, COWS[1], false),
        (-0.34, 0.86, TRACTOR, false),
    ] {
        let (c, r) = (s.at(off), s.row(t));
        let shape = s.facing(shape, back);
        let half = shape[0].len() as i64 / 2;
        if s.big && s.put(&strs(&shape), c, r, 0.9, "") {
            s.keep((c - half, c + half), (r - 7, r + 1));
        }
    }
    s.scatter(16, 70, (0.3, 1.0), &[BALES[0], BALES[1], BALES[0]], 0.72);
    s.scatter(40, 75, (0.3, 1.0), &[TUFTS[0], TUFTS[1], TUFTS[2]], 0.56);
}

const TULIPS: [&[&str]; 3] = [
    &[r" _^_ ", r"|\v/|", r"\_:_/", r"\ | /", r" \|/ ", r"  |  "],
    &[r"\^/", r"'-'", r"\|/", r" | "],
    &[r"v", r"|"],
];

/// A tower mill, its sails set.
fn mill(s: &mut Stage, c: i64, foot: i64, tall: i64, shade: f64) {
    let (top, w) = (foot - tall, tall as f64 * 0.2 * s.wide);
    let lit = s.lit;
    s.form(
        c,
        (top, foot),
        shade,
        |v| w * (0.5 + 0.5 * v),
        |_, u, v, c, r| {
            let pane = (v - 0.3).abs() < 0.05 || (v - 0.56).abs() < 0.05;
            if pane && u.abs() < 0.22 {
                ('#', if lit { 0.96 } else { shade * 0.6 })
            } else if (v - 0.64).abs() < 0.02 {
                ('=', shade)
            } else if v > 0.8 && u.abs() < 0.2 {
                (if u.abs() > 0.12 { '|' } else { ' ' }, shade)
            } else if u > 0.4 {
                (':', shade * 0.56)
            } else if (c + r * 3) % 7 == 0 {
                ('\'', shade * 0.5)
            } else {
                DARK
            }
        },
    );
    let deck = foot - tall * 36 / 100;
    for x in -(w * 1.25) as i64..=(w * 1.25) as i64 {
        s.dot(c + x, deck, ('=', shade));
        s.dot(
            c + x,
            deck - 1,
            (if x % 3 == 0 { '|' } else { '-' }, shade * 0.7),
        );
    }
    let high = tall / 7;
    s.form(
        c,
        (top - high, top),
        shade,
        |v| w * 0.66 * Stage::bow(v, high),
        |_, u, _, _, _| if u > 0.3 { ('%', shade * 0.7) } else { DARK },
    );
    // Four sails, a lattice on one side of each arm.
    let (hub, long) = ((c as f64, top as f64 - 1.0), tall as f64 * 0.62);
    let turn = 0.5 + 0.5 * s.h(c, foot);
    for i in 0..4 {
        let a = turn + f64::from(i) * std::f64::consts::FRAC_PI_2;
        let (dx, dy) = (
            crate::math::sin(a + std::f64::consts::FRAC_PI_2),
            crate::math::sin(a),
        );
        let at = |along: f64, out: f64| {
            (
                (hub.0 + (dx * along - dy * out) * s.wide).round() as i64,
                (hub.1 + dy * along + dx * out).round() as i64,
            )
        };
        let wide = long * 0.17;
        let (a0, a1, b0, b1) = (
            at(0.0, 0.0),
            at(long, 0.0),
            at(long * 0.2, wide),
            at(long, wide),
        );
        let steps: Vec<_> = (0..7)
            .map(|k| {
                let d = long * (0.2 + 0.8 * f64::from(k) / 6.0);
                (at(d, 0.0), at(d, wide))
            })
            .collect();
        for (a, b) in steps {
            s.line(a, b, shade * 0.66);
        }
        s.line(b0, b1, shade * 0.8);
        s.line(a0, a1, shade + 0.1);
    }
    s.dot(c, top - 1, ('O', shade + 0.1));
    let reach = (long * s.wide * 0.8) as i64;
    s.hide(c - reach, c + reach, top - (long * 0.9) as i64);
}

/// Bands of tulips to the horizon, a mill over them.
pub(super) fn tulips(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.05,
            amp: 0.02,
            ..HILLS
        },
        WOODS,
    ]);
    let (vc, vr) = (s.at(0.02) as f64, s.ground as f64 - 3.0);
    let (first, foot) = (s.ground - 1, s.rows);
    const BLOOM: [(&[char], f64); 5] = [
        (&['*', '*', 'o', '.'], 0.8),
        (&['o', '.', 'o', '\''], 0.56),
        (&['@', '%', '@', '&'], 0.72),
        (&['+', '\'', '+', '.'], 0.5),
        (&['O', 'o', 'o', '*'], 0.68),
    ];
    s.mass((0, s.cols - 1), (first, foot), |st, c, r| {
        // Where the cell lies on the ground: bands run to one point.
        let deep = (r as f64 - vr).max(0.5);
        let x = (c as f64 + 0.5 - vc) / deep / 2.3;
        let lane = x.floor();
        let (i, f) = (lane as i64, x - lane);
        if f < 0.16 || f > 0.94 {
            return Some(if deep > 9.0 && f < 0.05 {
                (if x > 0.0 { '\\' } else { '/' }, 0.44)
            } else if st.h(c, r) < 0.1 {
                ('.', 0.34)
            } else {
                DARK
            });
        }
        let (marks, shade) = BLOOM[(st.h(i, 3) * 5.0) as usize % 5];
        let rows = (60.0 / deep).fract();
        let near = clamp01(deep / (foot as f64 - vr));
        Some(if near > 0.25 && rows > 0.72 {
            DARK
        } else if st.h(c, r) < 0.72 {
            (
                marks[(st.h(c, r * 3) * 4.0) as usize],
                shade * (0.66 + 0.34 * near),
            )
        } else {
            DARK
        })
    });
    let (c, r, h) = (
        s.at(if s.tall { 0.24 } else { 0.3 }),
        s.row(0.1),
        s.size(30.0),
    );
    mill(s, c, r, h, 0.8);
    let (c, h) = (s.at(-0.43), s.size(13.0));
    if s.free(c, s.span(6.0)) {
        let r = s.row(0.02);
        mill(s, c, r, h, 0.5);
    }
    // The nearest ones, whole.
    if s.big {
        for i in 0..30 {
            let c = ((i as f64 + 0.7 * s.h(i, 5)) / 30.0 * s.cols as f64) as i64;
            let r = s.rows - 1 - (s.h(i, 6) * 5.0) as i64;
            s.put(TULIPS[0], c, r, 0.9, "");
        }
    }
}

const LADDER: &[&str] = &[
    r"    | |", r"    |=|", r"   |=| ", r"   |=| ", r"  |=|  ", r"  |=|  ", r" |=|   ", r" |=|   ",
    r"|=|    ", r"| |    ",
];
const BASKET: &[&str] = &[r"  .-'-.  ", r" /oOoOo\ ", r"|=#=#=#=|", r" \#=#=#/ "];
const CRATE: &[&str] = &[r" oOoOoOo ", r"|=======|", r"|=======|"];
const CART: &[&str] = &[
    r"   .oOoOoOoOo.    ",
    r" |=============|  ",
    r" |_____________|==",
    r"   \_/O\_/    |   ",
    r"    '---'     |   ",
];

/// Apple trees in rows, their fruit in baskets, a ladder up one.
pub(super) fn orchard(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.12,
            ..HILLS
        },
        Layer {
            base: -0.05,
            ..HILLS
        },
        GRASS,
    ]);
    let mut trees = Vec::new();
    for (row, n) in [(0, 13), (1, 9), (2, 7), (3, 5)] {
        let t = row as f64 / 3.0;
        let foot = s.row(0.03 + 0.12 * t + 0.5 * t * t);
        let tall = s.size(9.0 + 21.0 * t);
        for i in 0..n {
            let c = s.at((i as f64 + 0.5 + 0.5 * (row % 2) as f64) / n as f64 * 1.1 - 0.55);
            if s.free(c, (tall as f64 * 0.42 * s.wide) as i64) {
                s.tree(c, foot, tall, 0.44 + 0.34 * t, 0.06);
                trees.push((c, foot, tall, row));
                s.keep((c - 3, c + 3), (foot - 4, foot));
                // Apples in it, and a few under it.
                let (high, half) = (tall as f64 * 0.66, tall as f64 * 0.34 * s.wide);
                for a in 0..4 + row * 6 {
                    let (u, v) = (s.h(c, a) * 2.0 - 1.0, s.h(c, a + 50) * 2.0 - 1.0);
                    if u * u + v * v < 0.8 {
                        let x = c + (u * half) as i64;
                        let y = foot - tall + (high * (0.5 + 0.44 * v)) as i64;
                        s.dot(x, y, ('O', 0.96));
                        if row > 1 {
                            s.dot(x - 1, y, DARK);
                            s.dot(x + 1, y, DARK);
                        }
                    }
                    if a % 3 == 0 {
                        s.faint(c + (u * half * 1.2) as i64, foot + 1 + a % 3, ('o', 0.7));
                    }
                }
            }
        }
    }
    if s.big {
        if let Some(&(c, foot, _, _)) = trees
            .iter()
            .filter(|t| t.3 == 2)
            .max_by_key(|t| (t.0 - s.at(0.0)) * s.side as i64)
        {
            let ladder = s.facing(LADDER, false);
            s.put(&strs(&ladder), c - 6 * s.side as i64, foot + 1, 0.94, "");
            s.keep((c - 12, c + 12), (foot - 9, foot + 1));
        }
        for (off, t, shape) in [
            (0.16, 0.56, CART),
            (0.3, 0.62, BASKET),
            (0.35, 0.7, CRATE),
            (-0.36, 0.7, CRATE),
            (0.24, 0.9, BASKET),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            if s.open(c, r, 7, 4) && s.put(shape, c, r, 0.84, "") {
                s.keep((c - 9, c + 9), (r - 5, r));
            }
        }
    }
    s.scatter(
        46,
        70,
        (0.14, 1.0),
        &[TUFTS[0], TUFTS[1], TUFTS[2], FLOWERS[0]],
        0.56,
    );
}

/// Clipped hedges as high as a house, seen from over them: each cell looks
/// along its line of sight for the hedge it meets.
pub(super) fn hedge_maze(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.09,
            ..HILLS
        },
        WOODS,
        GRASS,
    ]);
    const N: i64 = 91;
    const DEEP: i64 = 29;
    // A maze: every other square is open, joined to one of two neighbours.
    let mut open = vec![false; (N * DEEP) as usize];
    for z in (1..DEEP).step_by(2) {
        for x in (1..N).step_by(2) {
            open[(z * N + x) as usize] = true;
            let right = s.h(x, z) < 0.5;
            let (a, b) = if (right && x + 2 < N) || z + 2 >= DEEP {
                (x + 1, z)
            } else {
                (x, z + 1)
            };
            if a < N - 1 && b < DEEP - 1 {
                open[(b * N + a) as usize] = true;
            }
        }
    }
    // The walls are narrower than the walks between them.
    let square = |x: f64| {
        let (i, f) = ((x / 2.5).floor(), x.rem_euclid(2.5));
        i as i64 * 2 + i64::from(f > 0.8)
    };
    let wide = (N / 2) as f64 * 2.5 + 0.8;
    // A round place in its middle.
    let (mx, mz) = (wide * (0.5 + 0.2 * s.side), 10.0);
    let hedge = |x: f64, z: f64| {
        let (i, j) = (square(x), square(z));
        let (dx, dz) = (x - mx, z - mz);
        (0..N).contains(&i)
            && (0..DEEP).contains(&j)
            && !open[(j * N + i) as usize]
            && dx * dx + dz * dz > 12.0
    };
    let (first, rows) = (s.ground - 2, s.rows);
    let (eye, tall, half) = (13.0, 1.3, s.cols as f64 * 0.5);
    let ratio = 1.0 / s.wide;
    let deep = (rows - first) as f64;
    // The far edge of the garden is under the horizon, the near one under
    // the foot of the screen.
    let (focal, start) = (deep * 0.76, 8.0);
    s.mass((0, s.cols - 1), (first, rows), |st, c, r| {
        let down = (r as f64 - first as f64 + 1.5) / focal;
        let across = (c as f64 - half) * ratio / focal;
        let (near, far) = ((eye - tall) / down, eye / down);
        // From where the sight drops under the tops of the hedges to where
        // it meets the ground.
        let steps = 24;
        for i in 0..=steps {
            let z = near + (far - near) * f64::from(i) / f64::from(steps);
            let x = across * z + wide * 0.5;
            if !hedge(x, z - start) {
                continue;
            }
            let bright = 0.44 + 0.4 * clamp01(1.0 - (z - start) / 30.0);
            // The top, clipped flat: bare but for its edges. Then the side.
            let (dx, dz) = (0.6 * ratio * z / focal, 0.7 * z * z / (eye * focal));
            return Some(if i > 0 {
                (
                    ['&', '%', '&', '@', '%'][(st.h(c, r) * 5.0) as usize],
                    bright,
                )
            } else if !hedge(x, z - start + dz) {
                ('_', bright)
            } else if !hedge(x - dx, z - start) || !hedge(x + dx, z - start) {
                ('|', bright)
            } else {
                (if st.h(c, r) < 0.16 { '\'' } else { ' ' }, bright * 0.7)
            });
        }
        let gravel = far - start < DEEP as f64 * 1.3 && st.h(c, r) < 0.04;
        Some(if gravel { ('.', 0.4) } else { DARK })
    });
    // A fountain in the middle, clipped balls and cones round the edge.
    let place = |x: f64, z: f64| {
        let z = z + start;
        (
            (half + (x - wide * 0.5) / z * focal / ratio) as i64,
            (first as f64 + eye / z * focal) as i64,
        )
    };
    let (c, r) = place(mx, mz);
    if s.big {
        s.put(
            &[
                r"      .:.      ",
                r"    .' | '.    ",
                r"   ' .-'-. '   ",
                r"  ' '-.|.-' '  ",
                r" .  .--|--.  . ",
                r"/=============\",
                r"\_____________/",
            ],
            c,
            r + 1,
            0.96,
            "",
        );
    }
    for (i, off) in [0.14, 0.4, -0.4].into_iter().enumerate() {
        let (c, foot) = (s.at(off), s.row(0.05));
        let (half, high) = (s.span(3.0), s.size(9.0));
        if s.free(c, half) && i != 1 {
            s.form(
                c,
                (foot - high, foot),
                0.66,
                |v| half as f64 * (0.1 + 0.9 * v),
                |st, u, _, c, r| st.leaves(c, r, 0.3 - Stage::round(u), 0.56),
            );
        }
    }
    let (c, foot) = (s.at(0.34), s.row(0.03));
    let (half, high) = (s.span(15.0), s.size(6.0));
    s.block((c - half, c + half), (foot - high, foot), 0.56, (6, 4), 0.7);
    s.roof((c - half, c + half), foot - high, s.size(4.0), 0.56, '\'');
    for d in [-half, half] {
        let top = foot - s.size(10.0);
        s.block((c + d - 4, c + d + 4), (top, foot), 0.6, (4, 4), 0.6);
        s.roof((c + d - 4, c + d + 4), top, s.size(5.0), 0.6, '\'');
    }
}

const HIVES: [&[&str]; 2] = [
    &[
        r"  ___________  ",
        r" /___________\ ",
        r"  |  .---.  |  ",
        r"  |  '---'  |  ",
        r"  |=========|  ",
        r"  |  .---.  |  ",
        r"  |  '---'  |  ",
        r"  |=========|  ",
        r"  |  ##_##  |  ",
        r" _|_________|_ ",
        r"   ||     ||   ",
    ],
    &[
        r"  _________  ",
        r" /_________\ ",
        r"  | '---' |  ",
        r"  |=======|  ",
        r"  |  ###  |  ",
        r"  '-------'  ",
        r"   |     |   ",
    ],
];
const BEE: &[&str] = &[r" \/ ", r"o##>"];

/// Hives standing in a meadow in flower, bees coming and going.
pub(super) fn beehives(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.11,
            ..HILLS
        },
        Layer {
            base: -0.04,
            ..WOODS
        },
        GRASS,
    ]);
    let (c, foot, h) = (s.at(0.45), s.row(0.18), s.size(34.0));
    if s.free(c, s.span(6.0)) {
        s.tree(c, foot, h, 0.66, 0.05);
        s.keep((c - 4, c + 4), (foot - 6, foot));
    }
    let r = s.row(0.1);
    fence(s, (0, s.cols), r, 3, 0.46);
    let mut doors = Vec::new();
    for (i, (off, t)) in [
        (0.11, 0.24),
        (0.21, 0.2),
        (0.315, 0.26),
        (-0.4, 0.26),
        (-0.48, 0.34),
        (0.16, 0.58),
        (0.37, 0.62),
        (-0.35, 0.7),
    ]
    .into_iter()
    .enumerate()
    {
        let (c, r) = (s.at(off), s.row(t));
        let shape = HIVES[usize::from(t < 0.25 && i % 2 == 0)];
        let half = shape[0].len() as i64 / 2;
        if s.big && s.open(c, r, half, 11) && s.put(shape, c, r, 0.82, "") {
            s.keep((c - half, c + half), (r - 11, r + 1));
            doors.push((c, r - 2));
        }
    }
    // A straw one on a stump.
    let (c, foot) = (s.at(0.27), s.row(0.84));
    let (half, high) = (s.span(5.0), s.size(10.0));
    if s.free(c, half) {
        s.form(
            c,
            (foot - high, foot),
            0.86,
            |v| half as f64 * Stage::bow(v, high),
            |_, u, v, _, r| {
                if v > 0.72 && u.abs() < 0.24 {
                    ('#', 0.5)
                } else if r % 2 == 0 {
                    ('=', 0.66 - 0.2 * u)
                } else if u > 0.5 {
                    (':', 0.5)
                } else {
                    DARK
                }
            },
        );
        s.keep((c - half - 2, c + half + 2), (foot - high, foot + 1));
        doors.push((c, foot - 1));
    }
    // Where the bees have been: loops of dots from the hives.
    for (i, &(c, r)) in doors.iter().enumerate() {
        for k in 0..2i64 {
            let way = if s.h(i as i64, k) < 0.5 { -1.0 } else { 1.0 };
            let (x, y) = (
                s.span(9.0 + 9.0 * s.h(i as i64, k + 4)) as f64,
                s.size(5.0 + 9.0 * s.h(i as i64, k + 8)) as f64,
            );
            let n = 26;
            let at = |t: f64| {
                let loops = crate::math::sin(t * 7.0) * 0.16;
                (
                    c as f64 + way * x * (t + loops),
                    r as f64 - y * (t + crate::math::sin(t * 7.0 + 1.6) * 0.2 - 0.18),
                )
            };
            for j in 2..n {
                let (a, b) = at(f64::from(j) / f64::from(n));
                s.faint(a as i64, b as i64, ('.', 0.6));
            }
            let (a, b) = at(1.0);
            if s.free(a as i64, 3) {
                let bee = s.facing(BEE, way * s.side < 0.0);
                s.put(&strs(&bee), a as i64, b as i64, 0.96, "");
            }
        }
    }
    s.scatter(
        120,
        70,
        (0.12, 1.0),
        &[
            FLOWERS[0], FLOWERS[1], FLOWERS[2], FLOWERS[3], TUFTS[0], FERNS[2],
        ],
        0.72,
    );
    s.scatter(6, 76, (0.3, 1.0), &[STONES[0]], 0.6);
}

const LOCO: &[&str] = &[
    r"                                   _________        ",
    r"     ___                          /_________\       ",
    r"     \_/        _      __          | .---. |        ",
    r"     | |      _| |_   /  \   _     | |###| |_______ ",
    r"   __|_|_____/_____\__|__|__|_|____| |###| |       |",
    r"  /  |     |       |       |    o  | '---' |oOoOoOo|",
    r" |   |     |       |       |       |       |=======|",
    r" | O |=====|=======|=======|=======|  ___  |       |",
    r" |   |     |       |       |       | |   | |  = =  |",
    r"  \__|_____|_______|_______|_______|_|___|_|_______|",
    r"  /|=|__.---.___.---.___.---.______|___________|___|",
    r" //|   /  |  \=/==|==\=/==|==\=|    .-.  .-. | .-. |",
    r"//_|   \  |  / \  |  / \  |  /      |o|  |o|   |o|  ",
    r"        '---'   '---'   '---'       '-'  '-'   '-'  ",
];
const CARRIAGE: &[&str] = &[
    r"   _____________________________________   ",
    r" _/_____________________________________\_ ",
    r"| .----. .----. .----. .----. .----. .--. |",
    r"| |####| |####| |####| |####| |####| |  | |",
    r"| |####| |####| |####| |####| |####| |  | |",
    r"| '----' '----' '----' '----' '----' |  | |",
    r"|=========================================|",
    r"|______________________________________|__|",
    r"'--.-.-.-.---------------------.-.-.-.----'",
    r"   |o| |o|                     |o| |o|     ",
    r"   '-' '-'                     '-' '-'     ",
];

/// A steam train across the fields, its smoke behind it.
pub(super) fn steam_train(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.14,
            ..HILLS
        },
        Layer {
            base: -0.06,
            ..WOODS
        },
        GRASS,
    ]);
    for i in 0..9 {
        let c = (s.h(i, 1) * s.cols as f64) as i64;
        let (foot, h) = (
            s.row(0.02 + 0.05 * s.h(i, 2)),
            s.size(8.0 + 6.0 * s.h(i, 3)),
        );
        if s.free(c, 7) {
            s.tree(c, foot, h, 0.44, 0.06);
        }
    }
    let way = s.side as i64;
    let rail = s.row(if s.tall { 0.3 } else { 0.5 });
    // The bank and the track on it.
    for c in 0..s.cols {
        s.dot(c, rail + 1, ('=', 0.8));
        s.dot(c, rail + 2, (if c % 4 < 2 { '#' } else { ' ' }, 0.6));
        for d in 3..6 {
            if s.h(c, d) < 0.5 - 0.1 * d as f64 + 0.2 {
                s.dot(
                    c,
                    rail + d,
                    (['.', 'o', ':', '.'][(s.h(d, c) * 4.0) as usize], 0.46),
                );
            } else {
                s.dot(c, rail + d, DARK);
            }
        }
    }
    // Poles and wires along it.
    let (far, tall) = (rail - s.size(3.0), s.size(19.0));
    let gap = s.span(26.0).max(8);
    for k in -1..=s.cols / gap {
        let c = k * gap + gap / 3;
        for w in 0..2 {
            s.rope(
                (c, far - tall + 2 + w * 2),
                (c + gap, far - tall + 2 + w * 2),
                2.4,
                0.3,
                |st, c, r| {
                    st.hide(c, c, r);
                },
            );
        }
    }
    for k in 0..=s.cols / gap {
        let c = k * gap + gap / 3;
        if s.free(c, 3) {
            for r in far - tall..=far {
                s.dot(c, r, ('|', 0.6));
            }
            for d in [2, 4] {
                for x in -2..=2 {
                    s.dot(c + x, far - tall + d, (if x == 0 { '+' } else { '=' }, 0.6));
                }
            }
            s.hide(c - 2, c + 2, far - tall);
        }
    }
    let loco = s.facing(LOCO, false);
    let c = s.at(if s.tall { 0.18 } else { 0.3 });
    let car = CARRIAGE[0].len() as i64 + 1;
    let first = c - way * (LOCO[0].len() as i64 + car) / 2;
    if s.big {
        for k in 0..8 {
            let x = first - way * k * car;
            if x > -car && x < s.cols + car {
                let shape = s.facing(CARRIAGE, false);
                s.stamp(&strs(&shape), x, rail, 0.8, "#");
            }
        }
        s.stamp(&strs(&loco), c, rail, 0.94, "#");
    }
    // Smoke, blown back over the train.
    let (x, y) = (
        c + way * (LOCO[0].len() as i64 / 2 - 7),
        rail - LOCO.len() as i64 + 1,
    );
    let long = s.span(34.0);
    for i in 0..13 {
        let t = i as f64 / 12.0;
        let half = (2.0 + 13.0 * t) * s.ctx.row_scale();
        let px = x as f64 - way as f64 * t * long as f64;
        let py = y as f64 - s.size(15.0) as f64 * smoothstep(-0.1, 1.0, t) - half * 0.16;
        let key = i as u64 * 77;
        s.mass(
            ((px - half * 1.3) as i64, (px + half * 1.3) as i64),
            ((py - half * 0.6) as i64, (py + half * 0.6) as i64),
            |st, a, b| {
                let (u, v) = ((a as f64 - px) / half, (b as f64 - py) * st.wide / half);
                let d = u * u + v * v + (st.noise(key, u * 1.6 + 4.0, v * 1.6) - 0.5) * 1.1;
                if d > 1.0 || !st.free(a, 0) && b > st.ground - st.size(16.0) {
                    return None;
                }
                let fade = 0.8 - 0.4 * t;
                Some(match d + 0.5 * v {
                    d if d > 0.9 => ('.', fade),
                    d if d > 0.7 => ('o', fade),
                    d if d > 0.46 && st.h(a, b) < 0.5 => ('~', fade * 0.8),
                    _ => DARK,
                })
            },
        );
    }
    let band = (rail - 15, rail + 6);
    s.keep((0, s.cols), band);
    s.scatter(
        50,
        70,
        (0.1, 1.0),
        &[TUFTS[0], TUFTS[1], FLOWERS[1], FLOWERS[0], STONES[1]],
        0.6,
    );
}
