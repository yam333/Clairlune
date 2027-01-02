//! Snow: igloos, a palace of ice, ski slopes, a glacier, a cabin in winter,
//! penguins, falls frozen in place, a cave of ice, a polar station, snowmen,
//! a ship held in the ice.

use super::super::layers::Layer;
use super::super::stage::*;
use super::fields::strs;
use super::woods::log_cabin;
use crate::math::smoothstep;

const DRIFTS: [&[&str]; 3] = [&[r"  .-''-.  ", r".'      '."], &[r" .--. "], &[r"_.-'-._"]];
const ROCKS: [&[&str]; 2] = [
    &[r"  .''-.  ", r" /##%  \ ", r"/%#%%   \"],
    &[r" ._. ", r"/%# \"],
];

/// Snow under white peaks: where most of these stand.
fn white(s: &mut Stage, base: f64) {
    s.land(&[
        Layer {
            base,
            ..WHITE_PEAKS
        },
        SNOW,
    ]);
}

/// Firs in snow here and there from `t0` to `t1` of the way down.
fn snowy_firs(s: &mut Stage, n: i64, salt: i64, (t0, t1): (f64, f64), tall: f64, shade: f64) {
    s.strew(n, salt, (t0, t1), |st, c, r, near, key| {
        let h = st.size(tall * (0.6 + 0.5 * near) * (0.8 + 0.4 * st.h(key, 1)));
        let half = (h as f64 * 0.24 * st.wide) as i64;
        // Not in front of anything that matters.
        if st.open(c, r, half, h * 8 / 10) {
            st.fir(c, r, h, shade * (0.7 + 0.3 * near), true);
            st.keep((c - half, c + half), (r - 2, r));
        }
    });
}

/// A dome of blocks, a low tunnel to its door.
fn igloo(s: &mut Stage, c: i64, foot: i64, half: i64, shade: f64, way: i64) -> bool {
    let high = (half as f64 / s.wide * 0.92).round() as i64;
    if !s.free(c, half * 2) {
        return false;
    }
    s.form(
        c,
        (foot - high, foot),
        shade,
        |v| half as f64 * Stage::bow(v, high),
        |st, u, v, c, r| {
            // Courses of blocks that curve in toward the top.
            let d = foot - r;
            let round = (1.0 - u * u).max(0.05).sqrt();
            let along = (u.clamp(-0.98, 0.98) / round).clamp(-4.0, 4.0);
            let joint = (along * 2.3 + 20.0 + 0.5 * (d / 3 % 2) as f64).fract();
            if d % 3 == 0 {
                ('_', shade * 0.64)
            } else if joint < 0.12 && v > 0.16 {
                ('|', shade * 0.6)
            } else if u > 0.5 && st.h(c, r) < 0.3 {
                ('.', shade * 0.6)
            } else {
                DARK
            }
        },
    );
    // The tunnel and its mouth.
    let (x, w, h) = (c + way * half, half * 46 / 100, (high * 55 / 100).max(2));
    let mouth = x + way * w / 2;
    s.arch(x, foot, (w + 1, h + 1), false, shade, DARK);
    let on = s.lit;
    s.arch(
        mouth,
        foot,
        (w * 7 / 10, h),
        false,
        shade + 0.1,
        if on { ('#', 0.96) } else { ('#', shade * 0.5) },
    );
    s.keep((c - half * 2, c + half * 2), (foot - high, foot + 1));
    true
}

const SLEDGE: &[&str] = &[
    r"           __    ",
    r"  .oO%o.  |  \   ",
    r" /=======\|   |  ",
    r"|====|====|===|_ ",
    r" '-|---|---|---'\",
    r"\___________________/",
];
const DOG: &[&str] = &[r" /\__     ", r"<o   \___~", r" '-|  _  |", r"   |_| |_|"];
const FISH_RACK: &[&str] = &[
    r"\/_____________\/",
    r"/\  |  |  |  | /\",
    r"|  <o><o><o><o> |",
    r"|   v  v  v  v  |",
    r"|               |",
    r"|_             _|",
];

/// Snow houses, light at their doors, a sledge and its dogs.
pub(super) fn igloos(s: &mut Stage) {
    white(s, -0.14);
    let all: &[(f64, f64, f64, i64)] = if s.tall {
        &[
            (0.24, 0.16, 7.0, -1),
            (-0.38, 0.1, 4.0, 1),
            (0.3, 0.56, 9.0, 1),
        ]
    } else {
        &[
            (0.12, 0.07, 4.0, 1),
            (-0.33, 0.06, 4.0, 1),
            (0.42, 0.14, 6.4, -1),
            (0.25, 0.26, 9.6, -1),
            (-0.43, 0.3, 7.4, 1),
        ]
    };
    for (i, &(off, t, half, way)) in all.iter().enumerate() {
        let (c, r, half) = (s.at(off), s.row(t), s.span(half));
        igloo(s, c, r, half, 0.58 + 0.06 * i as f64, way * s.side as i64);
    }
    if s.big {
        for (off, t, shape, back) in [
            (0.36, 0.56, SLEDGE, false),
            (0.47, 0.58, DOG, false),
            (0.16, 0.62, DOG, true),
            (-0.36, 0.66, FISH_RACK, false),
            (-0.46, 0.9, DOG, true),
            (0.24, 0.9, DOG, false),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, 6) && s.put(&strs(&shape), c, r, 0.9, "") {
                s.keep((c - half, c + half), (r - 6, r));
            }
        }
    }
    s.scatter(
        26,
        70,
        (0.14, 1.0),
        &[DRIFTS[0], DRIFTS[1], DRIFTS[2], ROCKS[1]],
        0.56,
    );
}

/// A tower of ice: facets down its sides, a long point.
fn ice_spire(s: &mut Stage, c: i64, foot: i64, (half, high): (i64, i64), shade: f64, door: bool) {
    let w = half as f64;
    let neck = 0.34 + 0.16 * s.h(c, foot);
    s.form(
        c,
        (foot - high, foot),
        shade,
        |v| {
            if v < neck {
                w * 1.16 * v / neck
            } else {
                w * (0.84 + 0.16 * (v - neck) / (1.0 - neck))
            }
        },
        |st, u, v, c, r| {
            // The edges between facets, and light caught in them.
            let (a, b) = (-0.3, 0.42);
            let near = |x: f64| ((u - x) * w * if v < neck { v / neck } else { 1.0 }).abs() < 0.55;
            if near(a) || near(b) {
                return ('|', shade * 0.8);
            }
            if (v - neck).abs() < 0.5 / high as f64 {
                return ('=', shade);
            }
            match (u, st.h(c + r, c - r)) {
                (u, h) if u > b && h < 0.5 => ('/', shade * 0.5),
                (u, h) if u > a && h < 0.07 => ('\'', shade * 0.7),
                (u, h) if u < a && h < 0.16 => ('\\', shade * 0.5),
                _ => DARK,
            }
        },
    );
    if door {
        return;
    }
    let on = if s.lit {
        ('#', 0.96)
    } else {
        ('#', shade * 0.5)
    };
    for k in 0..3 {
        let r = foot - high * (20 + 16 * k) / 100;
        for d in 0..s.size(2.4) {
            for x in 0..=(half / 6) {
                s.dot(c + x, r - d, on);
            }
        }
    }
}

/// Towers of cut ice, a gate with light in it, steps down from it.
pub(super) fn ice_palace(s: &mut Stage) {
    white(s, -0.2);
    let (off, wide) = if s.tall { (0.2, 0.7) } else { (0.275, 1.0) };
    s.fit(off, 23.0 * wide, |s, c| ice_towers(s, c, wide));
    // Blocks of ice round about.
    s.strew(16, 30, (0.26, 1.0), |st, c, r, near, key| {
        let (half, high) = (
            st.span(1.0 + 2.0 * near * st.h(key, 1)),
            st.size(3.0 + 9.0 * near * st.h(key, 2)),
        );
        if st.open(c, r, half + 1, high) {
            ice_spire(st, c, r, (half, high), 0.72, true);
            st.keep((c - half, c + half), (r - high, r));
        }
    });
    s.scatter(20, 70, (0.2, 1.0), &[DRIFTS[0], DRIFTS[1], DRIFTS[2]], 0.56);
}

fn ice_towers(s: &mut Stage, c: i64, wide: f64) {
    let foot = s.row(0.16);
    for &(off, half, high, shade) in &[
        (-20.0, 2.0, 21.0, 0.6),
        (20.0, 2.2, 24.0, 0.6),
        (-14.0, 2.8, 33.0, 0.68),
        (14.4, 2.6, 30.0, 0.68),
        (-7.0, 3.2, 43.0, 0.76),
        (8.0, 3.0, 39.0, 0.76),
        (0.4, 4.4, 56.0, 0.84),
    ] {
        let x = c + (off * wide * s.zoom * s.wide * s.ctx.row_scale()) as i64;
        let (half, high) = (s.span(half), s.size(high));
        ice_spire(s, x, foot, (half, high), shade, false);
    }
    // The wall between them, icicles along it.
    let (half, wall) = (s.span(21.0 * wide), s.size(10.0));
    s.mass((c - half, c + half), (foot - wall, foot), |st, x, r| {
        let d = r - foot + wall;
        Some(if (x - c).abs() == half {
            ('|', 0.84)
        } else if d == 0 {
            (if x % 6 < 3 { '^' } else { '_' }, 0.9)
        } else if d == 1 {
            ('=', 0.8)
        } else if d < 2 + (st.h(x, 4) * 4.0) as i64 {
            (if st.h(x, 5) < 0.5 { '|' } else { '!' }, 0.6)
        } else if (x + r).rem_euclid(13) == 0 {
            ('/', 0.44)
        } else {
            DARK
        })
    });
    let on = if s.lit { ('#', 0.96) } else { ('#', 0.46) };
    for d in [-3, -2, 2, 3] {
        let (x, half, high) = (c + d * half / 4, s.span(1.6), wall * 6 / 10);
        s.arch(x, foot, (half, high), true, 0.84, on);
    }
    let (half, high) = (s.span(3.6), wall + s.size(3.0));
    s.arch(c, foot, (half + 2, high + 2), true, 0.9, DARK);
    s.arch(c, foot, (half, high), true, 0.96, on);
    for i in 0..4 {
        for x in -half - 3 - i * 4..=half + 3 + i * 4 {
            s.dot(
                c + x,
                foot + 1 + i,
                (if i % 2 == 0 { '=' } else { '-' }, 0.8),
            );
        }
    }
    let reach = s.span(23.0 * wide);
    s.keep((c - reach, c + reach), (foot - high, foot + 5));
}

const CHAIR: &[&str] = &[r"  |   ", r"  |__ ", r"  o|  ", r" /_|= ", r" '-'  "];
const LODGE: &[&str] = &[
    r"                 _               ",
    r"          ______| |_______       ",
    r"        _/'  '  '-'  '  ' \_     ",
    r"      _/'  '  '  '  '  '  ' \_   ",
    r"    _/__________________________\_ ",
    r"     | |##| |##| |##| |##| |##| |",
    r"     |_'--'_'--'_'--'_'--'_'--'_|",
    r"    =|===|===|===|===|===|===|===|=",
    r"     | |##|  ____  |##|  |###|  |",
    r"     | |##| |    | |##|  |###|  |",
    r"  ___|______|___o|______________|___",
];
const SKIER: &[&str] = &[
    r"   o    ",
    r"  /|\/  ",
    r" / |  \ ",
    r"  / \  \",
    r" /__/___ ",
    r"/__/'    ",
];

/// Pistes down a mountainside, chairs going up over them, a lodge at the
/// foot.
pub(super) fn ski_slopes(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.24,
        ..WHITE_PEAKS
    }]);
    let way = s.side as i64;
    // The mountainside, higher away from the group.
    let head = s.row(-0.72) as f64;
    let low = s.row(0.02) as f64;
    let mid = s.at(0.2);
    let crest = move |st: &Stage, c: i64| {
        let x = ((c - mid) * way) as f64 / st.cols as f64;
        let y = low + (head - low) * smoothstep(-0.42, 0.34, x);
        y + (st.wave(5, c as f64 * 0.03) - 0.5) * 9.0
    };
    let foot = s.row(0.16);
    s.mass((0, s.cols - 1), (0, s.rows), |st, c, r| {
        let top = crest(st, c);
        let d = r as f64 - top;
        if d < 0.0 {
            return None;
        }
        let n = st.noise(6, c as f64 * 0.03, r as f64 * 0.16);
        Some(if d < 1.0 {
            (['_', '-', '.'][(top.fract().abs() * 3.0) as usize], 0.66)
        } else if n > 0.64 {
            ('.', 0.34)
        } else if st.h(c, r) < 0.006 {
            ('\'', 0.5)
        } else {
            DARK
        })
    });
    // Woods between the pistes.
    for i in 0..90 {
        let t = i as f64 / 90.0;
        let c = (s.h(i, 1) * s.cols as f64) as i64;
        let r = crest(s, c) + (foot as f64 - crest(s, c)) * (0.16 + 0.84 * s.h(i, 2));
        let lane = (c as f64 * 0.018 * way as f64 + r * 0.05 + 50.0).fract();
        if lane < 0.56 && s.free(c, 5) && r > crest(s, c) + 4.0 {
            let h = s.size(4.0 + 4.0 * t);
            s.fir(c, r as i64, h, 0.5, true);
        }
    }
    // Tracks down the pistes, flags at their edge.
    for k in 0..6 {
        let from = s.at(0.44 - 0.07 * k as f64);
        let top = crest(s, from) + 3.0;
        for r in top as i64..foot {
            let t = (r as f64 - top) / (foot as f64 - top).max(1.0);
            let bend = crate::math::sin(t * 9.0 + k as f64) * 7.0;
            let c = from - way * (t * 24.0 + bend) as i64;
            let g = if crate::math::sin(t * 9.0 + k as f64 + 1.57) * way as f64 > 0.0 {
                '\\'
            } else {
                '/'
            };
            s.dot(c, r, (g, 0.4));
            if r % 7 == 3 {
                s.dot(c - 4 * way, r, ('|', 0.9));
                s.dot(c - 4 * way, r - 1, ('>', 0.9));
            }
        }
    }
    // The chairlift: pylons up the slope, a cable, chairs.
    let n = if s.tall { 4 } else { 6 };
    let post = |s: &Stage, i: i64| {
        let c = s.at(0.02 + 0.49 * i as f64 / (n - 1) as f64);
        (c, crest(s, c) as i64 - s.size(9.0))
    };
    for i in 0..n - 1 {
        let (a, b) = (post(s, i), post(s, i + 1));
        let gap = s.span(9.0).max(12);
        s.rope(a, b, 2.6, 0.66, |st, c, r| {
            if (c - a.0).abs() % gap == gap / 2 && st.free(c, 3) && st.big {
                st.put(CHAIR, c, r + 5, 0.9, "");
            }
            st.hide(c, c, r);
        });
    }
    for i in 0..n {
        let (c, r) = post(s, i);
        if s.free(c, 3) {
            let foot = crest(s, c) as i64 + 1;
            for y in r..=foot {
                s.dot(c, y, ('|', 0.9));
                s.dot(c + 1, y, ('|', 0.9));
            }
            for x in -3..=4 {
                s.dot(c + x, r, ('=', 0.9));
            }
        }
    }
    s.land(&[Layer { base: 0.07, ..SNOW }]);
    if s.big {
        let (c, r) = (s.beside(if s.tall { 0.18 } else { 0.24 }, 17), s.row(0.34));
        if s.put(LODGE, c, r, 0.86, "#") {
            s.keep((c - 19, c + 19), (r - 11, r + 1));
        }
        for (off, t, back) in [
            (0.41, 0.5, false),
            (0.14, 0.64, true),
            (-0.36, 0.4, false),
            (0.33, 0.86, false),
            (-0.43, 0.8, true),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(SKIER, back);
            if s.open(c, r, 5, 6) && s.put(&strs(&shape), c, r, 0.94, "") {
                s.keep((c - 5, c + 5), (r - 6, r));
            }
        }
    }
    snowy_firs(s, 15, 50, (0.3, 1.0), 19.0, 0.76);
    s.scatter(16, 70, (0.3, 1.0), &[DRIFTS[0], DRIFTS[1], DRIFTS[2]], 0.56);
}

/// A river of ice down between the peaks to a broken front.
pub(super) fn glacier(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.3,
        amp: 0.13,
        ..WHITE_PEAKS
    }]);
    let (rows, cols) = (s.rows, s.cols);
    let (from, to) = (s.at(0.1), s.at(0.24));
    let (r0, r1) = (s.row(-0.3), s.row(0.32));
    // Walls of rock on both sides, snow in their ledges.
    for side in [-1i64, 1] {
        let base = s.at(0.17 + 0.17 * side as f64 * s.side);
        let head = s.row(-0.52) as f64;
        s.mass((0, cols - 1), (0, r1 + 4), |st, c, r| {
            let x = (c - base) as f64 * side as f64 / cols as f64;
            let rough = (st.wave(20 + side as u64 % 7, c as f64 * 0.05) - 0.5) * 13.0;
            let top =
                r0 as f64 + 12.0 - (r0 as f64 + 12.0 - head) * smoothstep(-0.02, 0.3, x) + rough;
            if x < -0.02 || (r as f64) < top {
                return None;
            }
            let g = st.noise(
                8,
                c as f64 * 0.07 + r as f64 * 0.05 * side as f64,
                r as f64 * 0.2,
            );
            Some(if (r as f64) < top + 1.0 {
                (
                    if x < 0.2 {
                        if side > 0 { '/' } else { '\\' }
                    } else {
                        '_'
                    },
                    0.7,
                )
            } else if g > 0.55 {
                st.rock(c, r, 0.26, 0.5)
            } else {
                DARK
            })
        });
    }
    // The ice: long bands along its way, crevasses across it.
    s.way(
        (from, r0, 7.0),
        (to, r1, s.span(25.0) as f64),
        -26.0 * s.side,
        0.72,
        |st, u, t, c, r| {
            let band = ((u * 4.0 + st.wave(31, t * 5.0) * 1.2 + 10.0).fract() - 0.5).abs();
            let crack =
                (t * t * 15.0 + 1.6 * u * u + (st.wave(32, u * 2.0 + 3.0) - 0.5) * 2.4).fract();
            match st.h(c, r) {
                h if crack < 0.12 + 0.1 * t && h < 0.9 => (if h < 0.5 { '_' } else { '=' }, 0.62),
                h if band < 0.05 && h < 0.8 => (if u > 0.0 { '\\' } else { '/' }, 0.44),
                h if h < 0.03 => ('\'', 0.5),
                _ => DARK,
            }
        },
    );
    // Its front: a wall of ice, in blocks.
    let (half, high) = (s.span(26.0), s.size(11.0));
    s.mass((to - half, to + half), (r1 - high, r1 + 2), |st, c, r| {
        let u = (c - to) as f64 / half as f64;
        let top =
            r1 as f64 - high as f64 * (0.5 + 0.5 * (1.0 - u * u)) + (st.h(c / 5, 41) - 0.5) * 5.0;
        let foot = r1 as f64 + 1.6 * (1.0 - u * u) + (st.h(c / 4, 42) - 0.5) * 2.0;
        if (r as f64) < top || r as f64 > foot {
            return None;
        }
        let seam = c.rem_euclid(5) == 0;
        Some(if (r as f64) < top + 1.0 {
            ('_', 0.94)
        } else if seam {
            ('|', 0.84)
        } else if st.h(c, r) < 0.1 {
            (['/', '\\', '\''][(st.h(r, c) * 3.0) as usize], 0.6)
        } else if (r as f64) > foot - 2.0 && st.h(c, r) < 0.5 {
            (':', 0.6)
        } else {
            DARK
        })
    });
    s.keep((to - half, to + half), (r1 - high, r1 + 2));
    // Meltwater before it, floes on it.
    let water = r1 + 2;
    for r in water..rows {
        for c in 0..cols {
            let n = s.noise(50, c as f64 * 0.05, r as f64 * 0.7);
            let m = match n {
                n if n > 0.66 => ('-', 0.3),
                n if n > 0.6 => ('.', 0.26),
                _ => DARK,
            };
            s.faint(c, r, m);
        }
    }
    s.strew(26, 60, (0.4, 1.0), |st, c, r, near, key| {
        let half = (4.0 + 13.0 * near * st.h(key, 1)) as i64;
        let high = (1.0 + 4.0 * near * st.h(key, 2)) as i64;
        if !st.open(c, r, half, high) {
            return;
        }
        st.mass((c - half, c + half), (r - high, r), |st, x, y| {
            let u = (x - c).abs() as f64 / half as f64;
            let top = r - ((1.0 - u * u) * high as f64 + (st.h(x / 3, key) - 0.5) * 1.6) as i64;
            (y >= top.min(r)).then(|| {
                if y == top.min(r) {
                    ('_', 0.84)
                } else if y == r {
                    ('-', 0.7)
                } else if st.h(x, y) < 0.2 {
                    ('/', 0.5)
                } else {
                    DARK
                }
            })
        });
        for x in -half..=half {
            st.dot(
                c + x,
                r + 1,
                (if st.h(c + x, r) < 0.6 { '~' } else { '-' }, 0.44),
            );
        }
        st.keep((c - half, c + half), (r - high, r + 1));
    });
}

const SNOWMEN: [&[&str]; 4] = [
    &[
        r"     _____     ",
        r"    |#####|    ",
        r"  __|=====|__  ",
        r"   /       \   ",
        r"  |  o   o  |  ",
        r"  |   =>    |  ",
        r"   \ '._.' /   ",
        r" \  %%%%%%%  / ",
        r"  \/  o  %\\/  ",
        r"  |   o  %%|   ",
        r"  |   o    |   ",
        r" .'\_____ /'.  ",
        r"|            | ",
        r"|            | ",
        r" '-.______.-'  ",
    ],
    &[
        r"    .@.    ",
        r"   /~~~\   ",
        r"  '=====' ",
        r"  | o o |  ",
        r"  | '>  |  ",
        r"   %%%%%   ",
        r" \/  o  \/ ",
        r" |   o   | ",
        r" '._____.' ",
        r"/         \",
        r"'-._____.-'",
    ],
    &[
        r"   ___   ",
        r"  |###|  ",
        r" '-----' ",
        r"  |o o|  ",
        r" .%%%%%. ",
        r"|   o   |",
        r"'-.___.-'",
    ],
    &[r"  .-.  ", r" |' '| ", r" .===. ", r"|  o  |", r"'-._.-'"],
];
const KNITTED: &[&str] = &[r"  ___  ", r" /\_/\ ", r"|=====|"];

/// Logs under snow, lights along its eaves, a snowman by the door.
pub(super) fn winter_cabin(s: &mut Stage) {
    white(s, -0.17);
    for i in 0..26 {
        let c = ((i as f64 + 0.8 * s.h(i, 1)) / 26.0 * s.cols as f64) as i64;
        let (foot, h) = (
            s.row(0.02 + 0.03 * s.h(i, 2)),
            s.size(12.0 + 12.0 * s.h(i, 3)),
        );
        if s.free(c, 8) {
            s.fir(c, foot, h, 0.44, true);
        }
    }
    let (half, foot) = (s.span(if s.tall { 11.0 } else { 15.0 }), s.row(0.26));
    let c = s.beside(if s.tall { 0.18 } else { 0.26 }, half + 4);
    let (wall, high) = (s.size(9.0), s.size(11.0));
    if s.free(c, half + 4) {
        log_cabin(s, c, half, (foot, wall, high), true);
        // Lights along the eaves and up the gable ends.
        let over = half + s.span(2.0);
        let eave = foot - wall;
        for x in -over..=over {
            if x.rem_euclid(4) == 0 {
                s.dot(c + x, eave + 1, ('o', if s.lit { 1.0 } else { 0.7 }));
            }
        }
        // Snow along the ridge, rounded off.
        for x in -over * 6 / 10..=over * 6 / 10 {
            s.dot(
                c + x,
                eave - high,
                (if s.h(x, 9) < 0.6 { '_' } else { '-' }, 0.9),
            );
        }
    }
    // A path dug to the door.
    let (r0, r1) = (foot + 2, s.rows);
    s.way(
        (c, r0, 2.5),
        (c - s.side as i64 * 24, r1, 12.0),
        0.0,
        0.6,
        |st, _, _, c, r| {
            if st.h(c, r) < 0.05 { ('.', 0.4) } else { DARK }
        },
    );
    let path = c - s.side as i64 * 12;
    s.keep((path - 22, path + 16), (r0 + 4, r1));
    if s.big {
        let (c, r) = (s.at(if s.tall { -0.38 } else { 0.415 }), s.row(0.5));
        if s.open(c, r, 7, 12) && s.put(SNOWMEN[0], c, r, 0.92, "") {
            s.keep((c - 8, c + 8), (r - 15, r));
        }
        let (c, r) = (s.at(-0.43), s.row(0.5));
        if s.open(c, r, 10, 6) {
            let shape = s.facing(SLEDGE, true);
            s.put(&strs(&shape), c, r, 0.84, "");
            s.keep((c - 11, c + 11), (r - 6, r));
        }
    }
    snowy_firs(s, 14, 50, (0.2, 1.0), 26.0, 0.78);
    s.scatter(22, 70, (0.2, 1.0), &[DRIFTS[0], DRIFTS[1], DRIFTS[2]], 0.56);
}

const PENGUINS: [&[&str]; 5] = [
    &[
        r"    .--.     ",
        r"   /%%%%\    ",
        r"  |%o%%%%>   ",
        r"  |%%'  |    ",
        r"  /%|    \   ",
        r" /%%|     \  ",
        r"|%%%|      | ",
        r"|%%%%\     | ",
        r"|%|%%%|    | ",
        r"|%|%%%|    | ",
        r" \|%%%/   /  ",
        r"  '-._.-._'  ",
        r"   ='= ='=   ",
    ],
    &[
        r"   .-.   ",
        r"  /%%%\  ",
        r"  |o%o|  ",
        r"  |\v/|  ",
        r" /%   %\ ",
        r"|%|   |%|",
        r"|%|   |%|",
        r" \%\_/%/ ",
        r"  =' '=  ",
    ],
    &[
        r"  .-.  ",
        r" |%o%> ",
        r" /%' \ ",
        r"|%%   |",
        r"|%%   |",
        r" '=-='  ",
    ],
    &[r" .-. ", r"/%o%>", r"|%  |", r"'='=' "],
    &[r" _ ", r"|%>", r"|_|"],
];
const SLIDING: &[&str] = &[
    r"      __.-----.__.-.   ",
    r"  _.-'%%%%%%%%%%%%o%>  ",
    r"=<_____________.-._/   ",
    r"~~  ~ ~~~  ~   '-'     ",
];

/// A whole colony on the ice, as far as the sea.
pub(super) fn penguins(s: &mut Stage) {
    s.sun();
    s.land(&[Layer {
        base: -0.1,
        amp: 0.05,
        ..WHITE_PEAKS
    }]);
    let sea = s.row(-0.08);
    s.sea(sea);
    // Ice at sea.
    for (off, half, high) in [(0.12, 9.0, 8.0), (0.4, 13.0, 15.0), (-0.38, 8.0, 10.0)] {
        let (c, half, high) = (s.at(off), s.span(half), s.size(high));
        if !s.free(c, half) {
            continue;
        }
        let k = c as u64;
        s.mass((c - half, c + half), (sea - high, sea + 1), |st, x, r| {
            let u = (x - c) as f64 / half as f64;
            let top = sea as f64
                - high as f64 * (1.0 - u.abs() * u.abs()) * (0.4 + 1.0 * st.wave(k, u * 2.6 + 4.0));
            if (r as f64) < top {
                return None;
            }
            Some(if (r as f64) < top + 1.0 {
                ('_', 0.7)
            } else if r == sea + 1 {
                ('~', 0.56)
            } else if u > 0.1 && st.h(x, r) < 0.3 {
                ('/', 0.44)
            } else {
                DARK
            })
        });
    }
    s.land(&[Layer {
        base: 0.0,
        amp: 0.016,
        outline: Some(0.66),
        label: "floe",
        ..SNOW
    }]);
    // The colony: small ones close together far off, then bigger.
    s.strew(150, 30, (0.05, 0.34), |st, c, r, near, key| {
        let shape = PENGUINS[if near > 0.5 { 3 } else { 4 }];
        let half = shape[0].len() as i64 / 2;
        if st.big && st.open(c, r, half, 2) {
            let shape = st.facing(shape, st.h(key, 1) < 0.5);
            st.put(&strs(&shape), c, r, 0.6 + 0.2 * near, "");
            st.keep((c - half, c + half), (r - 2, r));
        }
    });
    s.strew(46, 40, (0.42, 0.98), |st, c, r, near, key| {
        let pick = st.h(key, 2);
        let k = match near {
            n if n > 0.5 => usize::from(pick > 0.55),
            _ => 2 - usize::from(pick > 0.5),
        };
        let shape = PENGUINS[k];
        let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
        if st.big && st.open(c, r, half + 1, high * 7 / 10) {
            let shape = st.facing(shape, st.h(key, 1) < 0.5);
            st.put(&strs(&shape), c, r, 0.9, "");
            st.keep((c - half, c + half), (r - high, r));
        }
    });
    if s.big {
        for (off, t, back) in [(0.3, 0.99, false), (-0.42, 0.44, true)] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(SLIDING, back);
            if s.open(c, r, 11, 3) {
                s.put(&strs(&shape), c, r, 0.9, "");
            }
        }
    }
}

/// A great fall stopped in the cold: pillars of ice down a cliff.
pub(super) fn frozen_falls(s: &mut Stage) {
    white(s, -0.22);
    let c = s.at(if s.tall { 0.16 } else { 0.25 });
    let (half, foot, head) = (
        s.span(if s.tall { 11.0 } else { 17.0 }),
        s.row(0.2),
        s.row(-0.76),
    );
    // The cliff it comes over, to the edge of the open side.
    let way = s.side as i64;
    let from = c - way * (half + s.span(7.0));
    s.mass((0, s.cols - 1), (0, foot), |st, x, r| {
        let edge =
            from + way * (((st.wave(3, r as f64 * 0.12) - 0.5) * 15.0) as i64 - (r - head) / 9);
        let inside = (x - edge) * way;
        let top = head + ((st.wave(4, x as f64 * 0.05) - 0.5) * 9.0) as i64;
        if inside < 0 || r < top {
            return None;
        }
        // Snow on every ledge.
        let ledge = st.noise(5, x as f64 * 0.05, r as f64 * 0.3);
        Some(if inside == 0 {
            ('|', 0.66)
        } else if r == top {
            ('_', 0.8)
        } else if ledge > 0.62 {
            DARK
        } else if ledge > 0.59 {
            ('_', 0.66)
        } else {
            st.rock(x, r, 0.16, 0.44)
        })
    });
    let mid = foot - s.size(11.0);
    // Pillars, each with its own length and width, thin at the lower end
    // or joined to the one that grew up to it.
    let n = (half * 2 / 4).max(6);
    for i in 0..n {
        let x = c - half + (half * 2 + 1) * i / n + (s.h(i, 1) * 3.0) as i64;
        let w = 1.3 + 2.7 * s.h(i, 2);
        let whole = s.h(i, 3) < 0.66;
        let top = head + ((s.wave(4, x as f64 * 0.05) - 0.5) * 9.0) as i64;
        let end = if whole {
            foot
        } else {
            top + ((mid - top) as f64 * (0.4 + 0.6 * s.h(i, 4))) as i64
        };
        let bulge = s.h(i, 5) * 6.3;
        s.form(
            x,
            (top, end),
            0.7 + 0.24 * s.h(i, 6),
            |v| {
                let k = if whole {
                    0.66 + 0.24 * crate::math::sin(v * 9.0 + bulge) + 0.9 * smoothstep(0.8, 1.0, v)
                } else {
                    (1.0 - v) * (0.9 + 0.1 * crate::math::sin(v * 20.0))
                };
                (w * k * 1.2).max(0.0)
            },
            |st, u, _, c, r| match st.h(c, r / 3) {
                h if h < 0.24 => ('|', 0.66),
                h if h < 0.34 => (':', 0.56),
                h if u > 0.3 && h < 0.5 => ('!', 0.56),
                _ => DARK,
            },
        );
    }
    // Ice heaped at its foot, a pool frozen flat before it.
    for i in 0..15 {
        let x = c + ((i as f64 / 14.0 * 2.0 - 1.0) * half as f64 * 1.16) as i64;
        let (w, h) = (s.span(1.6 + 2.0 * s.h(i, 7)), s.size(2.0 + 5.0 * s.h(i, 8)));
        s.dome(x, foot + 1, (w, h), false, 0.74);
        for d in 1..4 {
            s.dot(x, foot + 1 - h - d, DARK);
        }
    }
    s.keep((c - half * 5 / 4, c + half * 5 / 4), (head, foot + 2));
    let (pool, r0, r1) = (half as f64 * 1.3, foot + 2, s.row(0.72));
    for r in r0..=r1 {
        let v = (r - r0) as f64 / (r1 - r0).max(1) as f64;
        let w = (pool
            * (1.0 - (2.0 * v - 0.9) * (2.0 * v - 0.9) * 0.6)
                .max(0.0)
                .sqrt()) as i64;
        for x in -w..=w {
            let (a, b) = ((x + r * 3).rem_euclid(41), (x - r * 2 + 99).rem_euclid(53));
            let m = if x.abs() == w {
                (if (v < 0.45) == (x > 0) { '\\' } else { '/' }, 0.66)
            } else if r == r1 {
                ('_', 0.66)
            } else if a == 0 {
                ('/', 0.44)
            } else if b == 0 {
                ('\\', 0.44)
            } else if s.h(c + x, r) < 0.03 {
                ('-', 0.5)
            } else {
                DARK
            };
            s.dot(c + x, r, m);
        }
    }
    let w = pool as i64 + 2;
    s.keep((c - w, c + w), (r0, r1 + 1));
    snowy_firs(s, 17, 50, (0.1, 1.0), 25.0, 0.76);
    s.scatter(
        26,
        70,
        (0.2, 1.0),
        &[DRIFTS[0], DRIFTS[1], DRIFTS[2], ROCKS[0], ROCKS[1]],
        0.6,
    );
}

/// Out of the mouth of a cave of ice: icicles over it, the peaks beyond.
pub(super) fn ice_cave(s: &mut Stage) {
    white(s, -0.13);
    snowy_firs(s, 16, 50, (0.02, 0.2), 11.0, 0.56);
    // A frozen lake beyond the mouth.
    let (r0, r1) = (s.row(0.06), s.row(0.34));
    for r in r0..r1 {
        for c in 0..s.cols {
            let a = (c + r * 5).rem_euclid(67);
            s.dot(
                c,
                r,
                if r == r0 {
                    ('_', 0.5)
                } else if a == 0 {
                    ('/', 0.36)
                } else if s.h(c, r) < 0.02 {
                    ('-', 0.36)
                } else {
                    DARK
                },
            );
        }
    }
    let (w, h) = (
        s.cols as f64 * if s.tall { 0.47 } else { 0.4 },
        s.ground as f64,
    );
    let (cx, cy) = (s.cols as f64 * 0.5, h * 0.94);
    let (rows, cols) = (s.rows, s.cols);
    // How far into the ice a cell is, 0 at the rim of the mouth.
    let deep = move |st: &Stage, c: i64, r: i64| {
        let (u, v) = ((c as f64 - cx) / w, (r as f64 - cy) / h);
        let v = if v > 0.0 { v * 0.5 } else { v * 1.2 };
        let n = st.noise(3, u * 2.4 + 4.0, v * 2.4) - 0.5;
        (u * u + v * v).sqrt() - 1.0 - 0.34 * n
    };
    s.mass((0, cols - 1), (0, rows - 1), |st, c, r| {
        let d = deep(st, c, r);
        if d < 0.0 {
            return None;
        }
        // Scallops: smooth hollows one beside another, lit at their rims.
        let (x, y) = (c as f64 * 0.052, r as f64 * 0.13);
        let hollow = |k: u64| {
            let (a, b) = (
                x + 2.0 * st.wave(k, y * 0.8),
                y + 2.0 * st.wave(k ^ 1, x * 0.8),
            );
            let (f, g) = (a.fract() - 0.5, b.fract() - 0.5);
            f * f + g * g
        };
        let e = hollow(11);
        Some(if d < 0.016 {
            let left = deep(st, c - 1, r) < 0.0;
            let right = deep(st, c + 1, r) < 0.0;
            (if left || right { '|' } else { '=' }, 0.94)
        } else if d < 0.05 && st.h(c, r) < 0.5 {
            (if (c + r) % 2 == 0 { '/' } else { '\'' }, 0.7)
        } else if (0.2..0.24).contains(&e) {
            (if c as f64 > cx { '\\' } else { '/' }, 0.5)
        } else if e > 0.3 && st.h(c, r) < 0.5 {
            (':', 0.44)
        } else if st.h(c, r) < 0.02 {
            ('\'', 0.56)
        } else {
            DARK
        })
    });
    // Icicles from the roof of the mouth.
    for i in 0..cols / 4 {
        let c = (i as f64 * 4.0 + s.h(i, 1) * 4.0) as i64;
        let Some(top) = (0..s.ground).find(|&r| deep(s, c, r) < 0.0) else {
            continue;
        };
        let long = s.size(2.0 + 15.0 * s.h(i, 2) * s.h(i, 3));
        let wide = (long as f64 / 7.0).min(2.6);
        if top > s.ground * 7 / 10 {
            continue;
        }
        s.form(
            c,
            (top - 1, top + long),
            0.9,
            |v| wide * (1.0 - v),
            |st, _, _, c, r| if st.h(c, r) < 0.4 { ('|', 0.7) } else { DARK },
        );
        s.dot(c, top + long, ('!', 0.9));
    }
    // And others up from the floor.
    for i in 0..13 {
        let off = (0.24 + 0.27 * s.h(i, 21)) * if i % 2 == 0 { 1.0 } else { -1.0 };
        let (c, foot) = (s.at(off), s.row(0.5 + 0.5 * s.h(i, 22)));
        let (high, half) = (
            s.size(5.0 + 12.0 * s.h(i, 23)),
            s.span(1.0 + 1.3 * s.h(i, 24)),
        );
        if s.free(c, half + 2) {
            ice_spire(s, c, foot, (half, high), 0.8, true);
        }
    }
}

const MODULE: &[&str] = &[
    r"      __________________________________________      ",
    r"   .-'__________________________________________'-.   ",
    r"  /  .----.  .----.  .----.  .----.  .----.  .--.  \  ",
    r" |   |####|  |####|  |####|  |####|  |####|  |  |   | ",
    r" |   '----'  '----'  '----'  '----'  '----'  |  |   | ",
    r" |===========================================|  |===| ",
    r"  \__________________________________________|__|__/  ",
    r"    ||    \\   ||    //   ||   \\    ||    //  //=||   ",
    r"    ||     \\  ||   //    ||    \\   ||   //  //= ||   ",
    r"    ||      \\ ||  //     ||     \\  ||  //  //=  ||   ",
    r"   _||_______\\||_//_____ ||______\\_||_//__//=___||_  ",
];
const POD: &[&str] = &[
    r"      ______________      ",
    r"   .-'______________'-.   ",
    r"  /  .---.  .--.  .---.\  ",
    r" |   |###|  |##|  |###| | ",
    r" |   '---'  '--'  '---' | ",
    r"  \____________________/  ",
    r"    || \\        // ||    ",
    r"    ||  \\      //  ||    ",
    r"   _||___\\____//___||_   ",
];
const SNOWCAT: &[&str] = &[
    r"      _________         ",
    r"     /   |     \_____   ",
    r"    /____|______|    |  ",
    r" __|  -  |      |____|_ ",
    r"|o=|_____|______|_____=|",
    r" .-o-o-o-o-o-o-o-o-o-.  ",
    r" '-o-o-o-o-o-o-o-o-o-'  ",
];
const DISH_SMALL: &[&str] = &[
    r" \_       ",
    r"  \'-._   ",
    r"   \  _\- ",
    r"    \'|   ",
    r"     '|   ",
    r"    _/|\_ ",
];
const DRUMS: &[&str] = &[
    r" .--. .--. ",
    r" |==| |==| ",
    r" |==| |==| ",
    r" '--' '--' ",
];
const FLAG: &[&str] = &[r"|%%>", r"|%> ", r"|   ", r"|   ", r"|   ", r"|   "];

/// Cabins on legs over the snow, a mast, flags snapping in the wind.
pub(super) fn polar_station(s: &mut Stage) {
    white(s, -0.07);
    let way = s.side as i64;
    let all: &[(f64, f64, &[&str])] = if s.tall {
        &[(0.24, 0.16, POD), (-0.34, 0.08, POD)]
    } else {
        &[(-0.41, 0.14, POD), (0.27, 0.26, MODULE), (0.45, 0.1, POD)]
    };
    // The mast, held up by wires.
    let (c, foot, tall) = (
        s.at(if s.tall { 0.4 } else { 0.12 }),
        s.row(0.08),
        s.size(38.0),
    );
    if s.free(c, 4) {
        let top = foot - tall;
        for d in [-1, 1] {
            s.line((c + d * s.span(9.0), foot), (c, top + tall / 5), 0.4);
            s.line((c + d * s.span(6.0), foot), (c, top + tall / 2), 0.4);
        }
        for r in top..=foot {
            s.dot(c - 1, r, ('|', 0.76));
            s.dot(c + 1, r, ('|', 0.76));
            s.dot(c, r, (if r % 2 == 0 { 'x' } else { ' ' }, 0.6));
            s.hide(c - 1, c + 1, r);
        }
        s.dot(c, top - 1, ('*', if s.lit { 1.0 } else { 0.8 }));
        for k in 0..3 {
            for x in -4..=4 {
                s.dot(c + x, top + 3 + k * 4, ('-', 0.76));
            }
        }
        s.hide(c - 4, c + 4, top - 1);
    }
    for &(off, t, shape) in all {
        let (c, r) = (s.at(off), s.row(t));
        let half = shape[0].len() as i64 / 2;
        if s.big && s.put(shape, c, r, 0.86, "#") {
            s.keep((c - half, c + half), (r - shape.len() as i64, r + 1));
            // What stands on its roof.
            let top = r - shape.len() as i64;
            let dish = s.facing(DISH_SMALL, true);
            s.put(&strs(&dish), c + way * half / 2, top + 1, 0.84, "");
            for d in 0..5 {
                s.dot(c - way * half / 3, top - d, ('|', 0.8));
            }
        }
    }
    if s.big {
        for (off, t, shape, back) in [
            (0.17, 0.58, SNOWCAT, false),
            (0.38, 0.54, DRUMS, false),
            (-0.43, 0.6, SNOWCAT, true),
            (0.46, 0.66, PENGUINS[1], false),
            (-0.33, 0.9, PENGUINS[0], true),
            (0.28, 0.92, DRUMS, false),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
            if s.open(c, r, half, high) && s.put(&strs(&shape), c, r, 0.88, "") {
                s.keep((c - half, c + half), (r - high, r));
            }
        }
        // Flags that mark the way in.
        for i in 0..7 {
            let t = i as f64 / 6.0;
            let (c, r) = (
                s.at(0.06 + 0.4 * t + 0.02 * (i % 2) as f64),
                s.row(0.42 + 0.5 * t * t),
            );
            if s.open(c, r, 3, 6) {
                s.put(FLAG, c, r, 0.94, "");
                s.keep((c - 3, c + 3), (r - 6, r));
            }
        }
    }
    s.scatter(
        30,
        70,
        (0.16, 1.0),
        &[DRIFTS[0], DRIFTS[1], DRIFTS[2]],
        0.56,
    );
}

/// Snowmen all over a hill, no two in the same hat.
pub(super) fn snowmen(s: &mut Stage) {
    white(s, -0.15);
    snowy_firs(s, 20, 50, (0.0, 0.1), 15.0, 0.5);
    for (off, t, h) in [(0.47, 0.2, 31.0), (-0.48, 0.24, 30.0), (0.06, 0.06, 15.0)] {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.free(c, 10) {
            s.fir(c, r, h, 0.66, true);
            s.keep((c - 10, c + 10), (r - 6, r));
        }
    }
    s.strew(26, 20, (0.08, 0.34), |st, c, r, near, key| {
        let shape = SNOWMEN[if near > 0.5 { 2 } else { 3 }];
        let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
        if st.big && st.open(c, r, half + 1, high * 6 / 10) {
            let shape = st.facing(shape, st.h(key, 1) < 0.5);
            st.put(&strs(&shape), c, r, 0.64 + 0.2 * near, "");
            st.keep((c - half, c + half), (r - high, r));
        }
    });
    s.strew(34, 30, (0.46, 1.0), |st, c, r, near, key| {
        let pick = st.h(key, 2);
        let shape = SNOWMEN[if near > 0.3 && pick < 0.45 {
            0
        } else if pick < 0.8 {
            1
        } else {
            2
        }];
        let (half, high) = (shape[0].len() as i64 / 2, shape.len() as i64);
        if st.big && st.open(c, r, half + 2, high * 7 / 10) {
            let turned = st.facing(shape, st.h(key, 1) < 0.5);
            st.put(&strs(&turned), c, r, 0.9, "");
            if pick > 0.55 && high == 11 {
                st.put(KNITTED, c, r - 8, 0.94, "");
            }
            st.keep((c - half, c + half), (r - high, r));
        }
    });
    s.scatter(
        24,
        70,
        (0.1, 1.0),
        &[DRIFTS[0], DRIFTS[1], DRIFTS[2], ROCKS[1]],
        0.56,
    );
}

/// An old ship caught fast, her yards bare, the ice pushed up round her.
pub(super) fn icebound_ship(s: &mut Stage) {
    s.sun();
    white(s, -0.05);
    let (off, tall) = if s.tall { (0.2, 36.0) } else { (0.27, 56.0) };
    s.fit(off, tall * 0.58, |s, c| caught_ship(s, c, tall));
    // Cracks over the floe, men's camp beside her.
    for i in 0..9 {
        let (mut x, mut r) = (
            s.h(i, 30) * s.cols as f64,
            s.row(0.1 + 0.8 * s.h(i, 31)) as f64,
        );
        for k in 0..50 {
            let turn = s.h(i * 100 + k / 5, 32) - 0.5;
            x += 1.0;
            r += turn;
            let g = if turn > 0.2 {
                '\\'
            } else if turn < -0.2 {
                '/'
            } else {
                '_'
            };
            s.faint(x as i64, r as i64, (g, 0.44));
        }
    }
    if s.big {
        const TENTS: &[&str] = &[
            r"    /\____  ",
            r"   /  \   \ ",
            r"  / /\ \   \",
            r" /_/##\_\__/",
        ];
        for (off, t, shape) in [
            (0.14, 0.7, TENTS),
            (-0.4, 0.3, TENTS),
            (0.43, 0.76, SLEDGE),
            (0.3, 0.9, DRUMS),
            (-0.36, 0.76, PENGUINS[1]),
            (0.22, 0.72, DOG),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, shape.len() as i64) && s.put(shape, c, r, 0.84, "#") {
                s.keep((c - half, c + half), (r - shape.len() as i64, r));
            }
        }
    }
    s.scatter(
        24,
        70,
        (0.12, 1.0),
        &[DRIFTS[0], DRIFTS[1], DRIFTS[2]],
        0.56,
    );
}

fn caught_ship(s: &mut Stage, c: i64, tall: f64) {
    let (way, line) = (s.side, s.row(0.3));
    let (t, w) = (s.size(tall) as f64, s.wide);
    let reach = (t * 0.64 * w) as i64;
    // She leans a little: everything over the ice is shifted with its
    // height.
    let lean = 0.1 * way;
    let at = move |u: f64, v: f64| {
        (
            (c as f64 + (way * u + lean * v) * t * w) as i64,
            (line as f64 - v * t) as i64,
        )
    };
    let lit = s.lit;
    s.mass(
        (c - reach - 9, c + reach + 9),
        (at(0.0, 0.3).1, line),
        |st, x, r| {
            let v = (line - r) as f64 / t;
            let u = ((x - c) as f64 / (t * w) - lean * v) * way / 0.6;
            let deck = 0.12
                + 0.06 * u * u
                + if u < -0.56 { 0.07 } else { 0.0 }
                + if u > 0.66 { 0.03 } else { 0.0 };
            let edge = 1.0 - (0.18 - v).max(0.0) * 1.1;
            if v > deck || u.abs() > edge {
                return None;
            }
            let step = 1.0 / t;
            Some(if v > deck - step {
                ('=', 0.95)
            } else if u.abs() > edge - 0.022 {
                (if (u > 0.0) == (way > 0.0) { '/' } else { '\\' }, 0.95)
            } else if u < -0.6 && (v - 0.13).abs() < step * 1.2 && x.rem_euclid(5) < 3 {
                ('#', if lit { 0.98 } else { 0.5 })
            } else if r % 3 == 0 {
                ('-', 0.6)
            } else if st.h(x / 7, r) < 0.16 {
                ('.', 0.5)
            } else if v < 0.05 && st.h(x, r) < 0.4 {
                ('%', 0.56)
            } else {
                DARK
            })
        },
    );
    // Bare masts and yards, lines down to the deck.
    for &(u, high) in &[(-0.36, 0.84), (0.0, 1.0), (0.34, 0.9)] {
        for side in [-1.0, 1.0] {
            for k in 1..4 {
                let (a, b) = (at(u + side * 0.05 * f64::from(k), 0.17), at(u, high * 0.66));
                s.line(a, b, 0.36);
            }
        }
        let (a, b) = (at(u, 0.14), at(u, high));
        for d in 0..2 {
            s.line((a.0 + d, a.1), (b.0 + d, b.1), 0.92);
        }
        s.hide(b.0 - 1, b.0 + 2, b.1);
        for k in 0..4 {
            let v = high * (0.42 + 0.155 * f64::from(k));
            let half = 0.19 - 0.036 * f64::from(k);
            let (a, b) = (at(u - half, v), at(u + half, v));
            for x in a.0.min(b.0)..=a.0.max(b.0) {
                s.dot(x, a.1, ('=', 0.9));
                // Sails furled under it, ice hanging from them.
                if (x - a.0) % 4 != 0 {
                    s.dot(x, a.1 + 1, ('~', 0.7));
                } else {
                    s.dot(x, a.1 + 1, ('!', 0.7));
                }
                if s.h(x, a.1) < 0.24 {
                    s.dot(x, a.1 + 2, ('\'', 0.7));
                }
                s.hide(x, x, a.1);
            }
        }
    }
    for (a, b) in [
        ((0.34, 0.86), (0.86, 0.3)),
        ((0.34, 0.6), (0.74, 0.26)),
        ((0.0, 0.95), (0.34, 0.7)),
        ((-0.36, 0.8), (0.0, 0.5)),
        ((-0.36, 0.8), (-0.62, 0.24)),
    ] {
        s.line(at(a.0, a.1), at(b.0, b.1), 0.46);
    }
    s.line(at(0.56, 0.2), at(0.9, 0.31), 0.95);
    // Ice pushed up in slabs round her.
    for i in 0..26 {
        let u = -0.74 + 1.5 * i as f64 / 25.0;
        let (x, r) = (
            c + (way * u * t * w) as i64,
            line + 1 + (s.h(i, 1) * 3.0) as i64,
        );
        let (half, high) = (s.span(1.4 + 1.8 * s.h(i, 2)), s.size(2.0 + 4.6 * s.h(i, 3)));
        let tip = (s.h(i, 4) * 2.0 - 1.0) * half as f64 * 0.8;
        s.mass((x - half * 2, x + half * 2), (r - high, r), |st, a, b| {
            let v = (r - b) as f64 / high as f64;
            let d = (a - x) as f64 - tip * v;
            let wide = half as f64 * (1.0 - v) + 0.4;
            (d.abs() <= wide).then(|| {
                if d.abs() > wide - 1.0 {
                    (if d > 0.0 { '\\' } else { '/' }, 0.84)
                } else if d > 0.0 && st.h(a, b) < 0.4 {
                    ('/', 0.5)
                } else {
                    DARK
                }
            })
        });
    }
    s.keep((c - reach, c + reach), (line - 20, line + 5));
}
