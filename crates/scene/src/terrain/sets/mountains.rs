//! Mountains: a monastery on a cliff, a rope bridge over a gorge, a mine, a
//! pass with hairpin bends, a lake in a crater.

use super::super::layers::Layer;
use super::super::stage::*;
use crate::math::{clamp01, smoothstep};

/// White houses stacked on a cliff over the clouds, stairs cut down its
/// face, prayer flags strung from it.
pub(super) fn cliff_monastery(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.24,
        ..WHITE_PEAKS
    }]);
    let sea = s.row(-0.1) as f64;
    s.clouds(
        1,
        |st, c| sea + 3.0 * (st.wave(3, c as f64 * 0.02) - 0.5),
        9,
        0.4,
    );
    let near = s.at(if s.tall { 0.1 } else { 0.14 });
    let (way, head) = (s.side as i64, s.row(-0.46));
    let far = near + way * s.cols;
    // The cliff, leaning out toward its foot.
    let face = |st: &Stage, r: i64| {
        let down = (r - head) as f64;
        let ledges = (st.wave(7, r as f64 * 0.16) - 0.5) * 13.0;
        near - way * (down * 0.22 + ledges) as i64
    };
    s.mass(
        (near.min(far) - 40, near.max(far) + 40),
        (head, s.rows),
        |st, c, r| {
            let inside = (c - face(st, r)) * way;
            let top = head + ((st.wave(8, c as f64 * 0.06) - 0.5) * 7.0) as i64;
            if inside < 0 || r < top {
                return None;
            }
            Some(if inside == 0 {
                ('|', 0.74)
            } else if r <= top + 1 {
                ('_', 0.7)
            } else {
                let lean =
                    0.3 * smoothstep(0.0, 30.0, inside as f64) + 0.1 * (r % 9 == 0) as i32 as f64;
                st.rock(c, r, lean, 0.52)
            })
        },
    );
    // The houses, each storey set back from the one below.
    let w = s.span(13.0);
    let mid = near + way * (w + s.span(4.0));
    let mut foot = head + 3;
    for i in 0..4i64 {
        let half = w - i * w / 5;
        let wall = s.size(6.4 - 0.7 * i as f64);
        let c = mid + way * i * w / 9;
        s.block((c - half, c + half), (foot - wall, foot), 0.72, (5, 3), 0.7);
        for x in -half - 1..=half + 1 {
            s.dot(c + x, foot - wall, ('=', 0.8));
            if x % 3 == 0 {
                s.dot(c + x, foot - wall + 1, ('#', 0.5));
            }
        }
        foot -= wall;
        if i == 3 {
            s.roof(
                (c - half / 2, c + half / 2),
                foot - 1,
                s.size(3.0),
                0.8,
                '=',
            );
            s.dot(c, foot - 2 - s.size(3.0), ('!', 0.9));
        }
        for x in [-half, half] {
            s.dot(c + x, foot - 1, ('!', 0.8));
        }
    }
    // Stairs cut into the face, to and fro.
    let (mut r, mut x, mut turn) = (head + 4, 5, 1);
    while r < s.rows - 2 {
        let c = face(s, r) + way * x;
        let g = if (turn * way) > 0 { '\\' } else { '/' };
        s.dot(c, r, (g, 0.9));
        s.dot(c + way, r, ('_', 0.8));
        x += 2 * turn;
        if !(4..=24).contains(&x) {
            turn = -turn;
        }
        r += 1;
    }
    // Flags on ropes, down to the group's side.
    let from = (mid - way * w, head - s.size(3.0));
    for k in 0..2i64 {
        let to = (s.at(-0.3 - 0.16 * k as f64), s.row(-0.5 - 0.2 * k as f64));
        let hang = s.size(7.0) as f64;
        s.rope(from, to, hang, 0.5, |st, c, r| {
            if c.rem_euclid(5) < 3 {
                let g = ['#', '=', '%', '+', 'x'][c.div_euclid(5).rem_euclid(5) as usize];
                st.dot(c, r + 1, (g, 0.62));
                st.hide(c, c, r);
            }
        });
    }
}

/// A gorge with a river far down in it, a rope bridge over it with planks
/// missing, a waterfall behind.
pub(super) fn rope_bridge(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.2,
        ..PEAKS
    }]);
    let (head, rows) = (s.row(-0.12), s.rows);
    let falls = s.at(0.02);
    // The walls of the gorge: far ones, then the two the bridge hangs from.
    let wall = |s: &mut Stage, from: i64, way: i64, top: i64, lean: f64, shade: f64, k: u64| {
        let edge = move |st: &Stage, r: i64| {
            let d = (r - top).max(0) as f64;
            from + way * (d * lean + (st.wave(k, r as f64 * 0.17) - 0.5) * 9.0) as i64
        };
        s.mass((0, s.cols - 1), (top - 4, rows), move |st, c, r| {
            let inside = (edge(st, r) - c) * way;
            let crest = top + ((st.wave(k ^ 3, c as f64 * 0.05) - 0.5) * 6.0) as i64;
            if inside < 0 || r < crest {
                return None;
            }
            Some(match inside {
                0 => ('|', shade + 0.2),
                _ if r == crest => ('_', shade + 0.2),
                _ => {
                    let seam = (c as f64 * 0.16 + st.wave(k ^ 5, r as f64 * 0.1) * 3.0).fract();
                    if seam < 0.09 {
                        ('|', shade * 0.9)
                    } else {
                        st.rock(c, r, 0.1 + 0.2 * (way > 0) as i32 as f64, shade)
                    }
                }
            })
        });
    };
    let gap = if s.tall { 0.2 } else { 0.12 };
    let (l, r) = (s.at(-gap * s.side), s.at(gap * s.side));
    wall(s, l - 8, 1, head - s.size(9.0), 0.2, 0.34, 11);
    wall(s, r + 8, -1, head - s.size(6.0), 0.2, 0.34, 13);
    // The fall between them, and its mist.
    let half = s.span(3.0);
    let top = head - s.size(5.0);
    s.mass((falls - half, falls + half), (top, rows), |st, c, r| {
        let x = (c - falls).abs();
        let m = match st.noise(21, c as f64 * 0.8, r as f64 * 0.11) {
            _ if x == half => ('|', 0.5),
            n if n > 0.56 => ('|', 0.66),
            n if n > 0.5 => (':', 0.5),
            n if n > 0.46 => ('!', 0.5),
            _ => DARK,
        };
        Some(m)
    });
    for i in 0..90 {
        let c = falls + ((s.h(i, 1) - 0.5) * half as f64 * 7.0) as i64;
        let d = (s.h(i, 2) * s.size(9.0) as f64) as i64;
        s.faint(
            c,
            s.row(0.62) - d,
            (['.', '\'', '~'][(i % 3) as usize], 0.4),
        );
    }
    wall(s, s.at(-0.3 * s.side), 1, head + 4, 0.34, 0.52, 17);
    wall(s, s.at(0.3 * s.side), -1, head + 2, 0.34, 0.52, 19);
    // The bridge, over in front of the group's ledge.
    let (a, b) = ((s.at(-0.31), s.row(0.03)), (s.at(0.34), s.row(-0.03)));
    let sag = s.size(11.0) as f64;
    let rail = s.size(4.0).max(2);
    let (posts, lo) = ([a, b], a.0.min(b.0));
    s.rope(a, b, sag, 0.9, |st, c, r| {
        // Planks, a few gone, and the cords up to the hand rope.
        let gone = st.h((c - lo) / 3, 5) < 0.14;
        if !gone {
            st.dot(c, r + 1, (if (c - lo) % 3 == 0 { '#' } else { '=' }, 0.86));
        }
        for d in 1..rail {
            st.dot(c, r - d, if (c - lo) % 6 == 0 { ('|', 0.6) } else { DARK });
        }
        st.hide(c, c, r - rail);
    });
    let (up_a, up_b) = ((a.0, a.1 - rail), (b.0, b.1 - rail));
    s.rope(up_a, up_b, sag, 0.84, |_, _, _| ());
    for (c, r) in posts {
        for d in -2..rail + 3 {
            s.dot(c, r - d, ('|', 0.95));
            s.dot(c + 1, r - d, ('|', 0.95));
        }
        s.dot(c, r - rail - 3, ('^', 0.95));
    }
}

const HEAD_FRAME: &[&str] = &[
    "       .=O=.       ",
    "      / |X| \\      ",
    "     /__|X|__\\     ",
    "    /|  |X|  |\\    ",
    "   / |\\ |X| /| \\   ",
    "  /  | \\|X|/ |  \\  ",
    " /   |__|X|__|   \\ ",
    "/    | /|X|\\ |    \\",
    "|    |/ |X| \\|    |",
    "|    |__|X|__|    |",
    "|   _|__|X|__|_   |",
    "|  | # |   | # |  |",
    "|__|___|___|___|__|",
];
const MINE_CART: &[&str] = &["  .oOo.o.  ", " \\=======/ ", "  \\_____/  ", "   O   O   "];
const SHED: &[&str] = &[
    "  ___________  ",
    " /'  '  '  ' \\ ",
    "/_____________\\",
    " |  #  |  #  | ",
    " |     |     | ",
    " |_____|_____| ",
];

/// A mine in the side of a mountain: timbers round its mouth, a head frame
/// with its wheel, rails with carts of ore, lamps.
pub(super) fn mine(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.22,
            ..PEAKS
        },
        Layer {
            base: -0.1,
            amp: 0.05,
            shade: 0.36,
            label: "mine_spur",
            ..ROCK
        },
    ]);
    // The mountainside the mine goes into.
    let (from, way) = (s.at(0.2), s.side as i64);
    let (head, foot) = (s.row(-0.52), s.row(0.16));
    s.mass((0, s.cols - 1), (head - 8, foot), |st, c, r| {
        let x = (c - from) * way;
        let ridge = (st.wave(5, c as f64 * 0.05) - 0.5) * 12.0;
        let top = foot as f64 - (x as f64 * 0.72 + 9.0) * 0.9 + ridge;
        let top = (top as i64).max(head + ridge as i64);
        if r < top || x < -8 {
            return None;
        }
        Some(if r == top {
            (
                if top == head + ridge as i64 {
                    '_'
                } else if way > 0 {
                    '/'
                } else {
                    '\\'
                },
                0.66,
            )
        } else {
            st.rock(c, r, 0.22, 0.46)
        })
    });
    s.land(&[Layer { base: 0.03, ..ROCK }]);
    let floor = s.row(0.14);
    // Its mouth, a dark arch in timbers.
    let (c, half, high) = (s.at(0.33), s.span(5.0), s.size(11.0));
    s.mass(
        (c - half - 2, c + half + 2),
        (floor - high - 2, floor),
        |_, x, r| {
            let d = (x - c).abs();
            Some(if r <= floor - high {
                ('=', 0.9)
            } else if d > half {
                ('|', 0.9)
            } else if d == half {
                ('#', 0.5)
            } else if r == floor - high + 1 + (half - d).min(1) && d > half - 3 {
                ('/', 0.4)
            } else {
                DARK
            })
        },
    );
    let on = if s.lit { 1.0 } else { 0.7 };
    for d in [-half + 2, half - 2] {
        s.dot(c + d, floor - high + 2, ('|', 0.6));
        s.dot(c + d, floor - high + 3, ('O', on));
    }
    // Rails out of it toward the front.
    let out = s.at(0.14);
    for r in floor - 1..s.rows {
        let t = (r - floor + 1) as f64 / (s.rows - floor) as f64;
        let mid = c as f64 + (out - c) as f64 * t;
        let gap = 1.6 + 7.0 * t;
        if r % 2 == 0 {
            for x in -(gap as i64) - 2..=gap as i64 + 2 {
                s.dot(mid as i64 + x, r, ('=', 0.4 + 0.16 * t));
            }
        }
        for g in [-gap, gap] {
            let lean = (out - c) as f64 / (s.rows - floor) as f64;
            let m = if lean > 0.4 {
                '\\'
            } else if lean < -0.4 {
                '/'
            } else {
                '|'
            };
            s.dot((mid + g).round() as i64, r, (m, 0.84));
        }
    }
    let at = |t: f64| (c as f64 + (out - c) as f64 * t) as i64;
    let row = |s: &Stage, t: f64| floor + ((s.rows - floor) as f64 * t) as i64;
    if s.big {
        let (c, r) = (at(0.3), row(s, 0.3));
        s.put(MINE_CART, c, r, 0.86, "");
        let (c, r) = (s.at(-0.28), s.row(0.2));
        s.put(SHED, c, r, 0.66, "#");
        for (off, t) in [(0.1, 0.05), (-0.14, 0.12), (-0.42, 0.24), (0.47, 0.5)] {
            let (c, r, h) = (s.at(off), s.row(t), s.size(8.0));
            s.lamp(c, r, h, 0.7);
        }
    }
    let (c, r) = (s.at(if s.tall { -0.34 } else { -0.4 }), s.row(0.09));
    s.put(HEAD_FRAME, c, r, 0.74, "#");
    // Heaps of ore.
    s.strew(9, 40, (0.4, 0.96), |st, c, r, near, _| {
        let half = (4.0 + 7.0 * near) as i64;
        if !st.free(c, half + 2) || (c - at(0.6)).abs() < half + 12 {
            return;
        }
        let high = half / 3 + 1;
        st.form(
            c,
            (r - high, r),
            0.62,
            |v| half as f64 * (0.25 + 0.75 * v),
            |st, _, _, c, r| {
                (
                    ['o', 'O', '.', 'o', '*', ' '][(st.h(c, r) * 6.0) as usize],
                    0.56,
                )
            },
        );
    });
}

const VAN: &[&str] = &["  _____  ", " |_|_|#\\ ", "'-O---O-'"];
const TINY_VAN: &[&str] = &[" ___ ", "|_#_\\", " o o "];

/// A road up a mountainside in hairpin bends, a wall along its edge, a van
/// on it, and its tunnel at the top.
pub(super) fn mountain_pass(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.27,
        ..WHITE_PEAKS
    }]);
    let (way, rows) = (s.side as i64, s.rows);
    let (head, foot) = (s.row(-0.62), s.row(1.0));
    let slope = s.at(0.1);
    // The mountainside, its crest falling toward the group.
    let crest = move |st: &Stage, c: i64| {
        let x = ((c - slope) * way) as f64 / st.cols as f64;
        let y = head as f64 + (foot - head) as f64 * 0.62 * (1.0 - smoothstep(-0.3, 0.34, x));
        (y + (st.wave(5, c as f64 * 0.04) - 0.5) * 11.0) as i64
    };
    s.mass((0, s.cols - 1), (head - 8, rows), |st, c, r| {
        let top = crest(st, c);
        let (l, n) = (crest(st, c - 1), crest(st, c + 1));
        (r >= top).then(|| {
            if r == top {
                (
                    if n < l - 1 {
                        '/'
                    } else if n > l + 1 {
                        '\\'
                    } else {
                        '_'
                    },
                    0.7,
                )
            } else {
                st.rock(c, r, 0.12, 0.34)
            }
        })
    });
    // The road: to and fro, each leg lower and wider than the last.
    let legs = if s.tall { 7 } else { 6 };
    let edge = |s: &Stage, i: i64| {
        let t = i as f64 / legs as f64;
        let inner = 0.46 - 0.05 * s.h(i, 3);
        let outer = 0.14 + 0.05 * s.h(i, 4) - 0.08 * t;
        let c = s.at(if i % 2 == 0 { inner } else { outer });
        (
            c,
            s.row(-0.5 + 0.2 * t)
                + ((rows - s.row(-0.5)) as f64 * (0.16 * t + 0.78 * t * t)) as i64,
        )
    };
    for i in 0..legs {
        let (a, b) = (edge(s, i), edge(s, i + 1));
        let t = i as f64 / legs as f64;
        let thick = (1.0 + 3.6 * t * s.ctx.row_scale()).round() as i64;
        let n = (b.0 - a.0).abs().max(1);
        for k in 0..=n {
            let c = a.0 + (b.0 - a.0).signum() * k;
            let e = k as f64 / n as f64;
            let r = a.1 + ((b.1 - a.1) as f64 * (0.3 * e + 0.7 * e * e)).round() as i64;
            for d in 0..=thick {
                let m = if d == 0 {
                    ('-', 0.66)
                } else if d == thick {
                    (if c.rem_euclid(3) == 0 { '#' } else { '=' }, 0.84)
                } else if d == thick / 2 && thick > 2 && c.rem_euclid(8) < 4 {
                    ('-', 0.5)
                } else {
                    DARK
                };
                s.dot(c, r + d, m);
            }
        }
        // The bend itself.
        let bow = (b.0 - a.0).signum();
        for d in 0..=thick + 1 {
            s.dot(
                b.0 + bow * (1 + d.min(thick + 1 - d)),
                b.1 + d,
                (
                    if (bow > 0) == (d * 2 <= thick) {
                        '\\'
                    } else {
                        '/'
                    },
                    0.8,
                ),
            );
        }
    }
    // The tunnel it comes out of.
    let (c, r) = edge(s, 0);
    let (half, high) = (s.span(2.4), s.size(5.0));
    s.form(
        c,
        (r - high, r + 1),
        0.9,
        |v| half as f64 * Stage::bow(v, high),
        |_, u, _, _, _| if u.abs() > 0.8 { ('#', 0.5) } else { DARK },
    );
    for (leg, e, shape) in [(legs - 2, 0.5, VAN), (2, 0.4, TINY_VAN)] {
        let (a, b) = (edge(s, leg), edge(s, leg + 1));
        let c = a.0 + ((b.0 - a.0) as f64 * e) as i64;
        let r = a.1 + ((b.1 - a.1) as f64 * (0.3 * e + 0.7 * e * e)) as i64;
        s.put(shape, c, r + 1, 0.98, "#");
    }
    // Firs between the bends.
    for i in 0..46 {
        let c = (s.h(i, 30) * s.cols as f64) as i64;
        let r = s.row(-0.4 + 1.3 * i as f64 / 46.0);
        let road = (0..legs).any(|k| {
            let (a, b) = (edge(s, k), edge(s, k + 1));
            r > a.1 - 2 && r < b.1 + 9 && (c - a.0.min(b.0)) > -9 && (c - a.0.max(b.0)) < 9
        });
        if r > crest(s, c) + 2 && !road && s.free(c, 5) {
            let h = s.size(4.0 + 7.0 * i as f64 / 46.0);
            s.fir(c, r, h, 0.6, false);
        }
    }
}

pub(super) const CRATER_WATER: f64 = -0.12;

/// A round lake in an old crater, its walls mirrored in it, a cone of an
/// island with firs and a small boat.
pub(super) fn crater_lake(s: &mut Stage) {
    let water = s.row(CRATER_WATER);
    // The far wall, higher at the sides.
    let wall = s.size(20.0) as f64;
    s.mass((0, s.cols - 1), (0, water), |st, c, r| {
        let x = c as f64 / st.cols as f64 * 2.0 - 1.0;
        let rough =
            (st.wave(4, c as f64 * 0.035) - 0.5) * 13.0 + (st.wave(6, c as f64 * 0.16) - 0.5) * 4.0;
        let top = water as f64 - wall * (0.52 + 0.9 * x * x) - rough;
        let d = r as f64 - top;
        if d < 0.0 {
            return None;
        }
        let snow = d < 5.0 + 3.0 * st.h(c / 3, 8);
        let gully = (c as f64 * 0.13 + st.wave(7, r as f64 * 0.12) * 2.0).fract();
        Some(if d < 1.0 {
            (
                if x < -0.1 {
                    '\\'
                } else if x > 0.1 {
                    '/'
                } else {
                    '-'
                },
                0.7,
            )
        } else if snow {
            if st.h(c, r) < 0.06 { ('.', 0.5) } else { DARK }
        } else if r >= water - 1 {
            ('_', 0.5)
        } else if gully < 0.14 {
            (if x < 0.0 { '\\' } else { '/' }, 0.44)
        } else {
            st.rock(c, r, 0.08 + 0.2 * clamp01(x), 0.42)
        })
    });
    s.pond(water);
    // The island.
    let (c, half, high) = (s.at(0.2), s.span(12.0), s.size(12.0));
    let foot = water + s.size(5.0);
    s.form(
        c,
        (foot - high, foot),
        0.74,
        |v| half as f64 * (0.1 + 0.34 * v + 0.56 * v * v),
        |st, u, _, c, r| st.rock(c, r, Stage::round(u) + 0.06, 0.56),
    );
    for i in 0..12 {
        let u = s.h(i, 50) * 1.7 - 0.85;
        let x = c + (u * half as f64) as i64;
        let r = foot - ((1.0 - u.abs()) * high as f64 * 0.66 * s.h(i, 51)) as i64;
        let h = s.size(3.0 + 2.5 * s.h(i, 52));
        s.fir(x, r, h, 0.84, false);
    }
    s.mirror(foot, high, 0.6);
    s.mirror(water, s.size(4.0), 0.5);
    if s.big {
        let (c, r) = (s.at(-0.2), s.row(0.1));
        s.put(
            &["    |\\    ", "    | \\   ", "    |__\\  ", " \\_______/"],
            c,
            r,
            0.9,
            "",
        );
    }
    // The near rim, rocks and firs at its ends.
    s.land(&[Layer {
        base: 0.16,
        amp: 0.05,
        outline: Some(0.66),
        label: "crater_rim",
        ..ROCK
    }]);
    for i in 0..9 {
        let off = [0.47, 0.41, -0.46, 0.35, -0.4, 0.5, -0.5, 0.29, -0.34][i as usize];
        let c = s.at(off);
        let r = s.row(0.5) + (s.h(i, 60) * s.rows as f64 * 0.1) as i64;
        let h = s.size(14.0 + 8.0 * s.h(i, 61));
        if s.free(c, 9) {
            s.fir(c, r, h, 0.72, false);
        }
    }
}
