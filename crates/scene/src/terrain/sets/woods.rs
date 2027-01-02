//! Woods: birches, redwoods, a temple in the jungle, a cabin, cherry trees in
//! flower, mangroves, an avenue in autumn, a campsite.

use super::super::layers::Layer;
use super::super::stage::*;
use crate::math::smoothstep;

pub(super) const FERNS: [&[&str]; 3] = [
    &[" \\ | / ", "\\_\\|/_/", "  \\|/  "],
    &["\\\\ | //", " \\\\|// "],
    &["\\|/"],
];
pub(super) const STONES: [&[&str]; 3] = [
    &["  .--.  ", " /'  .\\ ", "/__.___\\"],
    &[" __ ", "/ .\\"],
    &[".o."],
];
pub(super) const TUFTS: [&[&str]; 3] = [&["\\|//"], &["\\|/"], &["'\\|"]];
pub(super) const FLOWERS: [&[&str]; 4] = [
    &["*", "|"],
    &["o *", "\\|/"],
    &["  @  ", "\\_|_/"],
    &[" * o ", "\\|/|/"],
];
const TOADSTOOLS: [&[&str]; 2] = [&[" .o. ", "/o_o\\", "  |  "], &[".-.", " | "]];

/// A white trunk `half` columns either side, its bark marked in bands.
fn birch(s: &mut Stage, c: i64, (top, foot): (i64, i64), half: i64, shade: f64) {
    let k = (c as u64) ^ 0xB1;
    s.mass(
        (c - half * 2 - 2, c + half * 2 + 2),
        (top, foot),
        |st, x, r| {
            let sway = ((st.wave(k, r as f64 * 0.035) - 0.5) * half as f64 * 1.8) as i64;
            let flare = half as f64 * 0.8 * (1.0 - smoothstep(0.0, 4.0, (foot - r) as f64));
            let (u, w) = (x - c - sway, half + flare as i64);
            if u.abs() > w {
                return None;
            }
            if u.abs() == w {
                return Some(('|', shade));
            }
            let key = c * 31 + r;
            let band = st.h(key, 3);
            let from = if st.h(key, 4) < 0.5 { -w } else { w };
            let reach = ((0.3 + 0.9 * st.h(key, 5)) * w as f64) as i64;
            let marked = (u - from).abs() <= reach;
            Some(match band {
                b if marked && b < 0.08 => ('#', shade * 0.9),
                b if marked && b < 0.2 => ('=', shade * 0.86),
                b if marked && b < 0.28 => ('-', shade * 0.7),
                _ if u > w / 2 && st.h(x, r) < 0.25 => (':', shade * 0.5),
                _ => DARK,
            })
        },
    );
    s.keep((c - half - 2, c + half + 2), (foot - 3, foot + 1));
}

/// White trunks going back into the wood, leaves coming down.
pub(super) fn birches(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.1,
            ..WOODS
        },
        Layer {
            shade: 0.36,
            ..GRASS
        },
    ]);
    // Trunks far off, close together.
    for i in 0..70 {
        let c = (s.h(i, 1) * s.cols as f64) as i64;
        let foot = s.ground - 2 + (s.h(i, 2) * 3.0) as i64;
        if s.free(c, 0) {
            for r in 0..=foot {
                if s.h(c, r) > 0.16 {
                    s.dot(c, r, ('|', 0.26 + 0.1 * s.h(i, 3)));
                }
            }
            s.hide(c, c, 0);
        }
    }
    let (way, near) = (s.at(0.1), s.at(0.26));
    let (r0, r1) = (s.ground - 1, s.rows);
    s.way(
        (way, r0, 1.5),
        (near, r1, 26.0),
        14.0,
        0.44,
        |st, _, _, c, r| match st.h(c, r) {
            h if h < 0.05 => ('.', 0.4),
            h if h < 0.07 => (',', 0.4),
            _ => DARK,
        },
    );
    s.canopy(7, s.ground as f64 * 0.36, 0.26, 0.46);
    // The nearer ones, the closest at the sides.
    for i in 0..9 {
        let t = i as f64 / 9.0;
        let off = [0.16, -0.3, 0.33, 0.42, -0.42, 0.24, 0.48, -0.36, 0.385][i as usize];
        let half = s.span(0.9 + 1.5 * t).max(1);
        let (c, foot) = (s.at(off + 0.02 * s.h(i, 9)), s.row(0.04 + 0.62 * t * t));
        if s.free(c, half + 1) {
            birch(s, c, (0, foot), half, 0.5 + 0.4 * t);
            // A few boughs, leaves at their ends.
            for b in 0..3 {
                let to = if s.h(i, 20 + b) < 0.5 { -1 } else { 1 };
                let r = (s.h(i, 24 + b) * s.ground as f64 * 0.62) as i64 + 6;
                let long = s.span(5.0 + 4.0 * s.h(i, 28 + b));
                for x in 0..long {
                    let y = r - x / 3;
                    let g = if to > 0 { '/' } else { '\\' };
                    s.dot(
                        c + to * (half + x),
                        y,
                        (if x % 3 == 2 { g } else { '-' }, 0.56),
                    );
                    if x * 2 > long && s.h(x, r) < 0.7 {
                        s.faint(c + to * (half + x), y - 1, ('o', 0.6));
                        s.faint(c + to * (half + x), y + 1, ('\'', 0.6));
                    }
                }
            }
        }
    }
    s.drift(90, 40, (-0.8, 0.9), &['\'', ',', 'o', '~', '*'], 0.62);
    s.scatter(
        26,
        50,
        (0.1, 1.0),
        &[FERNS[1], FERNS[2], TUFTS[0], TOADSTOOLS[0], STONES[1]],
        0.62,
    );
}

/// An old giant: bark in long seams, flaring at the foot.
fn giant(s: &mut Stage, c: i64, half: i64, foot: i64, shade: f64) {
    let k = (c as u64) ^ 0x6E;
    let w = move |r: i64| {
        let up = (foot - r) as f64;
        half as f64 * (1.0 + 0.5 * (1.0 - smoothstep(0.0, half as f64 * 1.1, up)))
    };
    s.mass((c - half * 2, c + half * 2), (0, foot), |st, x, r| {
        let w = w(r);
        let u = (x - c) as f64;
        // Roots: the foot ends lower between them.
        let root = (st.wave(k, x as f64 * 0.2) * 5.0) as i64;
        if u.abs() > w || r > foot - root {
            return None;
        }
        if u.abs() > w - 1.0 {
            let lean = (foot - r) < half;
            return Some((
                match (lean, u > 0.0) {
                    (true, true) => '\\',
                    (true, false) => '/',
                    _ => '|',
                },
                shade + 0.14,
            ));
        }
        let a = u / w;
        let seam = (a * (5.0 + half as f64 * 0.34) + st.wave(k ^ 2, r as f64 * 0.06) * 2.4).fract();
        let seam = (seam + 1.0).fract();
        let dark = Stage::round(a);
        Some(match st.h(x, r) {
            h if seam < 0.17 && h < 0.86 => (if h < 0.2 { '!' } else { '|' }, shade),
            h if seam < 0.3 && h < 0.3 + dark => (':', shade * 0.8),
            h if h < dark * 0.5 => (';', shade * 0.8),
            _ => DARK,
        })
    });
    s.keep((c - half * 3 / 2, c + half * 3 / 2), (foot - 6, foot + 2));
}

const CAR: &[&str] = &[
    "   .-----.   ",
    "  /__|_|__\\  ",
    " |o  ___  o| ",
    " |___[_]___| ",
    "  U       U  ",
];

/// Giants too wide to see round, a road through the foot of one.
pub(super) fn redwoods(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.08,
            ..WOODS
        },
        Layer {
            shade: 0.36,
            ..GRASS
        },
    ]);
    for i in 0..26 {
        let c = (s.h(i, 1) * s.cols as f64) as i64;
        let half = (1.0 + 2.6 * s.h(i, 2)) as i64;
        let foot = s.ground - 1;
        if s.free(c, half) {
            s.mass((c - half, c + half), (0, foot), |st, x, r| {
                Some(if (x - c).abs() == half {
                    ('|', 0.34)
                } else if st.h(x, r / 3) < 0.16 {
                    (':', 0.26)
                } else {
                    DARK
                })
            });
        }
    }
    for (i, off) in [-0.34, 0.1, 0.47, -0.49].into_iter().enumerate() {
        let c = s.at(off);
        let half = s.span(5.0 + 1.6 * i as f64);
        if s.free(c, half) {
            let foot = s.row(0.08 + 0.07 * i as f64);
            giant(s, c, half, foot, 0.44 + 0.04 * i as f64);
        }
    }
    // The one with the road through it.
    let c = s.at(if s.tall { 0.24 } else { 0.285 });
    let (half, foot) = (s.span(13.0), s.row(0.3));
    giant(s, c, half, foot, 0.62);
    let (arch, high) = (s.span(5.6), s.size(14.0));
    s.form(
        c,
        (foot - high, foot),
        0.9,
        |v| arch as f64 * smoothstep(-0.12, 0.3, v),
        |st, u, v, c, r| {
            // The road and the light on the far side.
            if v > 0.62 {
                let w = 0.16 + 0.84 * (v - 0.62) / 0.38;
                return match u.abs() / w {
                    d if d > 1.0 => (if st.h(c, r) < 0.3 { '\'' } else { ' ' }, 0.4),
                    d if d > 0.86 => (if u > 0.0 { '\\' } else { '/' }, 0.7),
                    _ => DARK,
                };
            }
            match st.h(c / 2, 77) {
                h if h < 0.2 => ('|', 0.36),
                _ if v > 0.56 => ('_', 0.4),
                _ => DARK,
            }
        },
    );
    let (r1, off) = (s.rows, s.at(if s.tall { 0.16 } else { 0.22 }));
    s.way(
        (c, foot, arch as f64 - 1.0),
        (off, r1, 46.0),
        0.0,
        0.66,
        |st, u, t, c, r| {
            if u.abs() < 0.02 + 0.03 * t && r.rem_euclid(5) < 3 {
                ('|', 0.6)
            } else if st.h(c, r) < 0.03 {
                ('.', 0.36)
            } else {
                DARK
            }
        },
    );
    s.keep((c - half, c + half), (foot - high, r1));
    if s.big {
        let car: Vec<String> = CAR
            .iter()
            .map(|l| l.replace(['[', ']'], "=").replace('U', "O"))
            .collect();
        let car: Vec<&str> = car.iter().map(String::as_str).collect();
        s.put(&car, c, foot + 3, 0.96, "o");
    }
    s.canopy(9, s.ground as f64 * 0.2, 0.04, 0.5);
    // Light coming down between them.
    for i in 0..5 {
        let c = (s.h(i, 60) * s.cols as f64) as i64;
        for r in 0..s.ground {
            for x in 0..3 {
                if s.h(r, i * 3 + x) < 0.4 {
                    s.faint(c - r / 2 + x * 3, r, ('/', 0.16));
                }
            }
        }
    }
    s.scatter(
        44,
        70,
        (0.06, 1.0),
        &[FERNS[0], FERNS[1], FERNS[2], STONES[0]],
        0.66,
    );
}

/// A stepped temple, its stair overgrown, lianas and palms about it.
pub(super) fn jungle_temple(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.13,
            ..HILLS
        },
        Layer {
            base: -0.08,
            amp: 0.05,
            ..WOODS
        },
        GRASS,
    ]);
    let (off, base) = if s.tall { (0.2, 17.0) } else { (0.24, 21.0) };
    let (base, foot) = (s.span(base), s.row(0.2));
    let c = s.beside(off, base);
    let tiers = 7;
    let mut r = foot;
    for i in 0..tiers {
        let half = base - i * base / (tiers + 2);
        let high = s.size(5.4 - 0.34 * i as f64).max(2);
        let top = r - high;
        let stair = s.span(4.2 - 0.2 * i as f64);
        s.mass((c - half, c + half), (top, r), |st, x, y| {
            let u = (x - c).abs();
            let moss = st.noise(33, x as f64 * 0.09, y as f64 * 0.24);
            Some(if y == top {
                ('_', 0.8)
            } else if u < stair {
                (
                    if (y - foot).rem_euclid(2) == 0 {
                        '='
                    } else {
                        '-'
                    },
                    0.74,
                )
            } else if u <= stair + 1 {
                ('|', 0.86)
            } else if u == half {
                ('|', 0.8)
            } else if moss > 0.57 {
                st.leaves(x, y, 0.1, 0.62)
            } else if y == top + 1 {
                (if x.rem_euclid(4) < 2 { '#' } else { '=' }, 0.56)
            } else {
                Stage::brick(x, y, 9, 0.44)
            })
        });
        // Creepers over the edge.
        for v in 0..half / 3 {
            let x = c + ((s.h(v, 100 + i) * 2.0 - 1.0) * half as f64) as i64;
            if (x - c).abs() > stair + 2 {
                for d in 0..(s.h(v, 110 + i) * high as f64 * 1.5) as i64 {
                    let g = if d % 2 == 0 { '|' } else { '&' };
                    s.dot(x, top + d, (g, 0.6));
                }
            }
        }
        r = top;
    }
    // The shrine on top.
    let (half, high) = (base / 5, s.size(6.0));
    s.block((c - half, c + half), (r - high, r), 0.84, (0, 1), 0.0);
    let door = (half / 3).max(1);
    for y in r - high * 2 / 3..=r {
        for x in -door..=door {
            let m = if x.abs() == door {
                ('|', 0.9)
            } else if s.lit {
                ('#', 0.96)
            } else {
                ('.', 0.5)
            };
            s.dot(c + x, y, m);
        }
    }
    for (i, d) in [(0, 1), (1, 3), (2, 2)] {
        let h = half + d;
        for x in -h..=h {
            s.dot(c + x, r - high - i, (if i == 1 { '=' } else { '_' }, 0.84));
        }
        s.hide(c - h, c + h, r - high - i);
    }
    for x in (-half + 1..half).step_by(3) {
        s.dot(c + x, r - high - 3, ('^', 0.8));
    }
    s.keep((c - base - 2, c + base + 2), (r, foot + 1));
    // The jungle round it.
    for i in 0..7 {
        let off = [-0.47, 0.49, -0.37, 0.43, 0.03, -0.43, 0.46][i as usize];
        let (c, foot) = (s.at(off), s.row(0.1 + 0.05 * i as f64));
        let tall = s.size(22.0 + 10.0 * s.h(i, 1));
        if !s.free(c, s.span(5.0)) {
            continue;
        }
        if i % 2 == 0 {
            s.tree(c, foot, tall, 0.5, 0.06);
        } else {
            let lean = if s.h(i, 2) < 0.5 { -0.3 } else { 0.3 };
            s.palm(c, foot, tall, lean, 0.66);
        }
        s.keep((c - 3, c + 3), (foot - 4, foot));
    }
    s.canopy(5, s.ground as f64 * 0.2, 0.0, 0.5);
    for i in 0..16 {
        let c = ((i as f64 + s.h(i, 3)) / 16.0 * s.cols as f64) as i64;
        let long = (s.ground as f64 * (0.2 + 0.36 * s.h(i, 4))) as i64;
        if s.free(c, 2) {
            for r in 0..long {
                let sway = ((s.wave(i as u64, r as f64 * 0.08) - 0.5) * 5.0) as i64;
                let g = match r % 5 {
                    0 => '&',
                    3 => ';',
                    _ => '|',
                };
                s.dot(c + sway, r, (g, 0.5));
                s.hide(c + sway, c + sway, 0);
            }
        }
    }
    s.scatter(
        40,
        70,
        (0.14, 1.0),
        &[FERNS[0], FERNS[1], STONES[0], FLOWERS[2]],
        0.66,
    );
}

/// A cabin of logs under the firs, smoke over it, a stream by its door.
pub(super) fn forest_cabin(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.17,
            ..PEAKS
        },
        Layer {
            base: -0.07,
            ..WOODS
        },
        GRASS,
    ]);
    // Firs behind, then the cabin.
    for i in 0..30 {
        let c = ((i as f64 + 0.8 * s.h(i, 1)) / 30.0 * s.cols as f64) as i64;
        let (foot, h) = (
            s.row(0.02 + 0.03 * s.h(i, 2)),
            s.size(13.0 + 14.0 * s.h(i, 3)),
        );
        if s.free(c, 8) {
            s.fir(c, foot, h, 0.42, false);
        }
    }
    let (half, foot) = (s.span(12.0), s.row(0.24));
    let c = s.beside(if s.tall { 0.2 } else { 0.27 }, half + 4);
    let (wall, high) = (s.size(9.0), s.size(10.0));
    log_cabin(s, c, half, (foot, wall, high), false);
    // The stream, over its stones to the front.
    let (from, to) = (s.at(0.1), s.at(0.14));
    let (r0, r1) = (s.ground, s.rows);
    s.way(
        (from, r0, 2.0),
        (to, r1, 20.0),
        12.0 * s.side,
        0.66,
        |st, _, _, c, r| match st.noise(44, c as f64 * 0.12, r as f64 * 0.8) {
            n if n > 0.6 => ('~', 0.6),
            n if n > 0.54 => ('-', 0.5),
            _ => DARK,
        },
    );
    s.keep((from.min(to) - 16, from.max(to) + 20), (r0, r1));
    for i in 0..7 {
        let off = [-0.36, 0.49, -0.46, 0.44, -0.41, 0.1, -0.5][i as usize];
        let (c, foot) = (s.at(off), s.row(0.2 + 0.11 * i as f64));
        let h = s.size(24.0 + 12.0 * s.h(i, 5));
        if s.open(c, foot, 9, 2) {
            s.fir(c, foot, h, 0.66, false);
            s.keep((c - 9, c + 9), (foot - 6, foot));
        }
    }
    s.scatter(
        30,
        70,
        (0.2, 1.0),
        &[FERNS[1], FERNS[2], STONES[1], TOADSTOOLS[0], TUFTS[0]],
        0.62,
    );
}

/// A cabin of logs: `foot` row, rows of `wall`, rows of roof. Snow on it or
/// not.
pub(super) fn log_cabin(
    s: &mut Stage,
    c: i64,
    half: i64,
    (foot, wall, high): (i64, i64, i64),
    snowy: bool,
) {
    let eave = foot - wall;
    // The chimney, of stones.
    let (x0, x1) = (c + half / 2, c + half / 2 + s.span(2.0));
    s.mass((x0, x1), (eave - high - s.size(2.0), eave), |st, x, r| {
        Some(if x == x0 || x == x1 {
            ('|', 0.8)
        } else {
            (if st.h(x, r) < 0.5 { 'o' } else { ' ' }, 0.56)
        })
    });
    s.mass((c - half, c + half), (eave, foot), |_, x, r| {
        let u = (x - c).abs();
        Some(match (foot - r).rem_euclid(2) {
            _ if u >= half - 1 => (if r % 2 == 0 { 'O' } else { '|' }, 0.84),
            0 => ('_', 0.5),
            _ => DARK,
        })
    });
    // Its roof, wide over the porch.
    let over = half + s.span(2.0);
    s.mass((c - over, c + over), (eave - high, eave), |st, x, r| {
        let v = (r - eave + high) as f64 / high as f64;
        let inner = over as f64 * 0.62 + over as f64 * 0.38 * v;
        let u = (x - c) as f64;
        if u.abs() > inner {
            return None;
        }
        Some(if u.abs() > inner - 1.0 {
            (if u > 0.0 { '\\' } else { '/' }, 0.9)
        } else if r == eave - high {
            ('_', 0.9)
        } else if r == eave {
            (if snowy && st.h(x, 3) < 0.3 { '!' } else { '=' }, 0.84)
        } else if snowy {
            (if st.h(x, r) < 0.05 { '.' } else { ' ' }, 0.5)
        } else if (x + (r % 2) * 2).rem_euclid(4) == 0 {
            ('|', 0.5)
        } else if r % 2 == 0 {
            ('_', 0.42)
        } else {
            DARK
        })
    });
    let lit = s.lit;
    // Windows, the door, the porch.
    let (w, h) = (s.span(2.4), s.size(3.4));
    for x in [c - half / 2, c + half / 2] {
        s.mass((x - w, x + w), (foot - h - 2, foot - 2), |_, a, r| {
            let edge = (a - x).abs() == w || r == foot - 2 || r == foot - h - 2;
            Some(if edge {
                (if (a - x).abs() == w { '|' } else { '=' }, 0.84)
            } else if a == x {
                ('|', 0.7)
            } else if lit {
                ('#', 0.98)
            } else {
                ('.', 0.5)
            })
        });
    }
    let (w, h) = (s.span(1.6), s.size(5.6));
    s.mass((c - w, c + w), (foot - h, foot), |_, x, r| {
        let edge = (x - c).abs() == w;
        Some(if r == foot - h {
            ('_', 0.9)
        } else if edge {
            ('|', 0.9)
        } else if x == c + w - 1 && r == foot - h / 2 {
            ('o', 0.9)
        } else {
            (if x % 2 == 0 { ':' } else { ' ' }, 0.5)
        })
    });
    for x in [-half - s.span(1.0), half + s.span(1.0)] {
        for r in eave + 1..=foot {
            s.dot(c + x, r, ('|', 0.84));
        }
    }
    for x in -half - s.span(1.6)..=half + s.span(1.6) {
        s.dot(c + x, foot + 1, ('=', 0.8));
    }
    // Logs stacked at its side.
    let pile = c + half + s.span(4.0);
    for k in 0..4i64 {
        for x in 0..(5 - k) {
            s.dot(pile + x * 2 + k, foot + 1 - k, ('O', 0.74));
            s.dot(pile + x * 2 + k + 1, foot + 1 - k, ('-', 0.4));
        }
    }
    // Smoke, away over the trees.
    let (from, top) = ((x0 + x1) / 2, eave - high - s.size(2.0) - 1);
    for d in 0..s.size(20.0) {
        let t = d as f64;
        let x = from + (t * 0.5 + (s.wave(91, t * 0.16) - 0.5) * 9.0) as i64;
        let wide = 1 + d / 7;
        for k in -wide..=wide {
            if s.h(x + k, d) < 0.62 {
                let g = ['~', '\'', 'o', '.'][(s.h(d, x + k) * 4.0) as usize];
                s.dot(x + k, top - d, (g, 0.5 - 0.014 * t));
                s.hide(x + k, x + k, top - d);
            }
        }
    }
    s.keep((c - over, pile + 12), (eave - high, foot + 2));
}

/// A cherry tree in flower: a bent trunk, and blossom in clouds on its
/// boughs.
pub(super) fn cherry(s: &mut Stage, c: i64, foot: i64, tall: i64, shade: f64) {
    let (t, w) = (tall as f64, s.wide);
    let lean = (s.h(c, foot) - 0.5) * 0.5;
    let fork = (c as f64 + lean * t * 0.4 * w, foot as f64 - t * 0.42);
    let puffs = [
        (-0.46, -0.66, 0.24),
        (0.5, -0.62, 0.23),
        (-0.2, -0.86, 0.25),
        (0.24, -0.84, 0.24),
        (0.02, -0.66, 0.26),
        (-0.68, -0.5, 0.15),
        (0.72, -0.47, 0.15),
    ];
    let at = |x: f64, y: f64| (c as f64 + (x + lean * 0.5) * t * w, foot as f64 + y * t);
    let thick = (tall / 9).max(1);
    for k in 0..=thick {
        let x = k as f64 - thick as f64 / 2.0;
        s.curve(shade, |v| {
            (
                c as f64 + x * (1.4 - 0.5 * v) + (fork.0 - c as f64) * v * v,
                foot as f64 + (fork.1 - foot as f64) * v,
            )
        });
    }
    for (i, &(x, y, r)) in puffs.iter().enumerate() {
        let (px, py) = at(x, y);
        for k in 0..=i64::from(tall > 16) {
            s.curve(shade * 0.9, |v| {
                (
                    fork.0 + k as f64 + (px - fork.0) * v,
                    fork.1 + (py - fork.1) * v * (1.5 - 0.5 * v),
                )
            });
        }
        let (half, high) = (r * t * w * 1.25, r * t * 0.72);
        let key = c as u64 ^ (i as u64) << 9;
        s.mass(
            ((px - half * 1.3) as i64, (px + half * 1.3) as i64),
            ((py - high * 1.3) as i64, (py + high * 1.3) as i64),
            |st, a, b| {
                let (u, v) = ((a as f64 - px) / half, (b as f64 - py) / high);
                let n = st.noise(key, u * 2.0 + 5.0, v * 2.0) - 0.5;
                if u * u + v * v + n * 1.1 > 1.0 {
                    return None;
                }
                let light = 0.5 - 0.34 * v - 0.2 * u + n * 0.7;
                Some(match st.h(a, b) {
                    h if light > 0.62 => (if h < 0.16 { '\'' } else { ' ' }, shade * 0.8),
                    h if light > 0.44 => match h {
                        h if h < 0.3 => ('*', shade),
                        h if h < 0.44 => ('.', shade * 0.8),
                        _ => DARK,
                    },
                    h => match h {
                        h if h < 0.4 => ('o', shade * 0.9),
                        h if h < 0.72 => ('*', shade),
                        h if h < 0.84 => ('%', shade * 0.86),
                        _ => DARK,
                    },
                })
            },
        );
    }
}

const STONE_LAMP: &[&str] = &[
    "    ^    ",
    " .-'^'-. ",
    "'-.___.-'",
    "  |#|#|  ",
    "  '---'  ",
    "   |:|   ",
    "   |:|   ",
    "  /___\\  ",
];
const BENCH: &[&str] = &["===========", "===========", " |       | ", " |       | "];

/// Cherry trees in flower along a path, petals everywhere.
pub(super) fn blossom_grove(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.16,
            ..PEAKS
        },
        Layer {
            base: -0.05,
            ..HILLS
        },
        GRASS,
    ]);
    for i in 0..13 {
        let c = ((i as f64 + 0.7 * s.h(i, 1)) / 13.0 * s.cols as f64) as i64;
        let (foot, h) = (
            s.row(0.03 + 0.02 * s.h(i, 2)),
            s.size(10.0 + 4.0 * s.h(i, 3)),
        );
        if s.free(c, 6) {
            cherry(s, c, foot, h, 0.48);
        }
    }
    let (r0, r1) = (s.row(0.06), s.rows);
    let (from, to) = (s.at(0.12), s.at(0.2));
    s.way(
        (from, r0, 1.5),
        (to, r1, 30.0),
        30.0 * s.side,
        0.56,
        |st, _, t, c, r| match st.h(c, r) {
            h if h < 0.06 => ('*', 0.5),
            h if h < 0.11 => ('.', 0.4),
            h if h < 0.13 && t > 0.3 => ('\'', 0.5),
            _ => DARK,
        },
    );
    for i in 0..6 {
        let off = [0.36, -0.4, 0.06, 0.46, -0.48, 0.41][i as usize];
        let t = [0.12, 0.2, 0.09, 0.42, 0.56, 0.9][i as usize];
        let (c, foot) = (s.at(off), s.row(t));
        let h = s.size(22.0 + 26.0 * t);
        if s.free(c, s.span(4.0)) {
            cherry(s, c, foot, h, 0.66 + 0.24 * t);
            s.keep((c - 8, c + 8), (foot - 6, foot));
        }
    }
    if s.big {
        let (c, r) = (s.at(0.245), s.row(0.3));
        s.put(STONE_LAMP, c, r, 0.84, "#");
        s.keep((c - 6, c + 6), (r - 7, r));
        let (c, r) = (s.at(0.34), s.row(0.34));
        s.put(BENCH, c, r, 0.76, "");
        s.keep((c - 7, c + 7), (r - 4, r));
    }
    // Petals: fallen, and on their way.
    for i in 0..420 {
        let (c, r) = (
            (s.h(i, 80) * s.cols as f64) as i64,
            s.row(0.08 + 0.92 * s.h(i, 81)),
        );
        s.faint(c, r, (['*', '.', '\'', 'o'][(i % 4) as usize], 0.46));
    }
    s.drift(80, 90, (-0.75, 0.05), &['*', '\'', '.', '~'], 0.62);
    s.scatter(
        20,
        70,
        (0.15, 1.0),
        &[TUFTS[0], TUFTS[1], STONES[1], FLOWERS[1]],
        0.6,
    );
}

pub(super) const MANGROVE_WATER: f64 = -0.02;

/// A mangrove: roots arched out of the water, a low spreading crown.
fn mangrove(s: &mut Stage, c: i64, foot: i64, tall: i64, shade: f64) {
    let (t, w) = (tall as f64, s.wide);
    let knee = foot as f64 - t * 0.34;
    let n = 4 + (tall / 9).min(4);
    for i in 0..n * 2 + 1 {
        let u = (i - n) as f64 / n as f64;
        let reach = u * t * 0.62 * w * (0.8 + 0.3 * s.h(c, i));
        let from = knee + t * 0.1 * u.abs();
        s.curve(shade, |v| {
            let fall = v * v * v;
            (
                c as f64 + reach * (1.0 - (1.0 - v) * (1.0 - v)),
                from + (foot as f64 - from) * (0.3 * v + 0.7 * fall),
            )
        });
    }
    for side in [-1.0, 0.0, 1.0] {
        for k in 0..=(tall / 14) {
            s.curve(shade * 0.96, |v| {
                (
                    c as f64 + k as f64 + side * v * v * t * 0.42 * w,
                    knee + 1.0 - t * 0.38 * v,
                )
            });
        }
    }
    let (half, high, mid) = (t * 0.72 * w, t * 0.22, foot as f64 - t * 0.78);
    let key = c as u64 ^ 0x3A;
    s.mass(
        (
            (c as f64 - half * 1.2) as i64,
            (c as f64 + half * 1.2) as i64,
        ),
        ((mid - high * 1.6) as i64, (mid + high * 1.4) as i64),
        |st, a, b| {
            let (u, v) = ((a - c) as f64 / half, (b as f64 - mid) / high);
            let n = st.noise(key, u * 3.4 + 5.0, v * 1.6) - 0.5;
            if u * u + v * v + n * 1.5 > 1.0 {
                return None;
            }
            Some(st.leaves(a, b, 0.04 - 0.16 * v, shade))
        },
    );
}

const HERON: &[&str] = &["  .=>", " /|  ", "<_|  ", " ||  "];
const CANOE: &[&str] = &["\\_              _/", " \\=____________=/ "];

/// Trees standing in still water on arches of root.
pub(super) fn mangroves(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.07,
            ..HILLS
        },
        Layer {
            base: -0.035,
            amp: 0.05,
            ..WOODS
        },
    ]);
    let water = s.row(MANGROVE_WATER);
    s.pond(water);
    for i in 0..11 {
        let c = ((i as f64 + 0.6 * s.h(i, 1)) / 11.0 * s.cols as f64) as i64;
        let (foot, h) = (water + 1 + i % 3, s.size(11.0 + 5.0 * s.h(i, 2)));
        if s.free(c, 5) {
            mangrove(s, c, foot, h, 0.46);
        }
    }
    s.mirror(water + 2, s.size(8.0), 0.5);
    for (i, (off, t, h)) in [
        (0.24, 0.24, 31.0),
        (-0.38, 0.3, 27.0),
        (0.45, 0.56, 42.0),
        (-0.5, 0.74, 40.0),
    ]
    .into_iter()
    .enumerate()
    {
        let (c, foot, h) = (s.at(off), s.row(t), s.size(h));
        if s.free(c, s.span(5.0)) {
            mangrove(s, c, foot, h, 0.62 + 0.08 * i as f64);
            // Rings where the roots go in, and its dark twin below.
            let half = (h as f64 * 0.66 * s.wide) as i64;
            for x in -half..=half {
                if s.h(c + x, 7) < 0.6 {
                    s.dot(c + x, foot + 1, ('~', 0.5));
                }
                let deep = s.size(7.0);
                for d in 2..deep {
                    if s.noise(61, (c + x) as f64 * 0.16, (foot + d) as f64 * 0.7)
                        > 0.5 + 0.02 * d as f64
                    {
                        s.faint(c + x, foot + d, (if d % 2 == 0 { '|' } else { ':' }, 0.36));
                    }
                }
            }
        }
    }
    if s.big {
        let (c, r) = (s.at(0.1), s.row(0.2));
        s.put(HERON, c, r, 0.94, "");
        let (c, r) = (s.at(0.32), s.row(0.74));
        s.put(CANOE, c, r, 0.9, "");
        s.dot(c - 8, r + 1, ('~', 0.5));
        s.dot(c + 9, r + 1, ('~', 0.5));
    }
}

const BICYCLE: &[&str] = &[
    "      __     ",
    "  _   |  _,  ",
    "   \\__|_/    ",
    " .-\\./ /\\-.  ",
    "|  o|'=' o | ",
    " '-'    '-'  ",
];

/// Old trees on both sides of a road that goes on and on, their leaves on
/// it.
pub(super) fn autumn_road(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.09,
            ..HILLS
        },
        Layer {
            base: -0.03,
            ..WOODS
        },
        GRASS,
    ]);
    let (c0, r0) = (s.at(0.17), s.ground - 1);
    let (c1, deep) = (s.at(0.2), s.rows - s.ground);
    s.way(
        (c0, r0, 0.6),
        (c1, s.rows, 62.0),
        0.0,
        0.66,
        |st, u, t, c, r| {
            let leaves = st.noise(31, c as f64 * 0.09, r as f64 * 0.3) + 0.3 * u.abs();
            match st.h(c, r) {
                _ if u.abs() < 0.03 && (40.0 / (0.1 + t)) as i64 % 4 < 2 => ('|', 0.6),
                h if leaves > 0.62 && h < 0.3 => ('o', 0.56),
                h if leaves > 0.62 && h < 0.5 => (',', 0.5),
                h if h < 0.02 => ('*', 0.56),
                _ => DARK,
            }
        },
    );
    // Far to near, in pairs.
    for (i, z) in [13.0, 9.0, 6.6, 5.0, 3.8, 2.9, 2.2, 1.6]
        .into_iter()
        .enumerate()
    {
        let k = 1.0 / z;
        let foot = r0 + (deep as f64 * k) as i64;
        let tall = s.size(3.0 + 78.0 * k);
        for side in [-1.0, 1.0] {
            let c = c0
                + (side
                    * (78.0 + 24.0 * k)
                    * k
                    * s.ctx.row_scale()
                    * if s.tall { 0.8 } else { 1.3 }) as i64;
            let crown = (tall as f64 * 0.4 * s.wide) as i64;
            if s.free(c, crown.min(s.span(9.0))) {
                s.tree(c, foot, tall, 0.4 + 0.07 * i as f64, 0.2);
                s.keep((c - 4, c + 4), (foot - 6, foot));
                for d in 0..(tall * 2) {
                    let x = c + ((s.h(d, c) - 0.5) * crown as f64 * 2.2) as i64;
                    let y = foot + ((s.h(d, c + 1) - 0.3) * 4.0) as i64;
                    s.faint(x, y, (['o', ',', '\'', '*'][(d % 4) as usize], 0.5));
                }
            }
        }
    }
    s.drift(110, 40, (-0.6, 0.7), &['o', ',', '\'', '*', '~'], 0.66);
    if s.big {
        let (c, r) = (s.at(0.33), s.row(0.5));
        s.put(BICYCLE, c, r, 0.86, "");
    }
}

const TENT: &[&str] = &[
    "         /\\______________  ",
    "        /  \\             \\ ",
    "       / /\\ \\             \\",
    "      / /##\\ \\            /",
    "     / /####\\ \\          / ",
    "    / /######\\ \\        /  ",
    "   / /###..###\\ \\      /   ",
    "  / /###.  .###\\ \\    /    ",
    "./_/___/____\\___\\_\\__/.    ",
];
const DOME: &[&str] = &[
    "       __---__       ",
    "    .-'  / \\  '-.    ",
    "  .'    /   \\    '.  ",
    " /     /.---.\\     \\ ",
    "/     / |###| \\     \\",
    "|    /  |###|  \\    |",
    "|___/___|###|___\\___|",
];
const CAMPER: &[&str] = &[
    "   _______________________    ",
    "  /_______________________\\   ",
    " |  ____   ____   ____  | |\\  ",
    " | |####| |####| |####| | | \\ ",
    " | |####| |####| |    | | |__\\",
    " |                |    | |   o|",
    " |=======================|====|",
    " '--.-.-----------------.-.---'",
    "    'O'                 'O'    ",
];
const FIRE: &[&str] = &[
    "    ^    ",
    "   /*\\   ",
    "  /***\\  ",
    " .\\***/. ",
    "oO=====Oo",
];

/// Tents among tall pines, bulbs strung over them, a fire.
pub(super) fn campsite(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.15,
            ..PEAKS
        },
        Layer {
            base: -0.06,
            ..WOODS
        },
        GRASS,
    ]);
    for i in 0..34 {
        let c = ((i as f64 + 0.8 * s.h(i, 1)) / 34.0 * s.cols as f64) as i64;
        let (foot, h) = (s.row(0.03 * s.h(i, 2)), s.size(16.0 + 16.0 * s.h(i, 3)));
        if s.free(c, 8) {
            s.fir(c, foot, h, 0.36 + 0.1 * s.h(i, 4), false);
        }
    }
    let tents: &[(f64, f64, &[&str])] = if s.tall {
        &[(0.24, 0.24, TENT), (-0.3, 0.16, DOME)]
    } else {
        &[
            (0.15, 0.17, DOME),
            (0.41, 0.13, CAMPER),
            (-0.4, 0.2, DOME),
            (0.29, 0.38, TENT),
        ]
    };
    for &(off, t, shape) in tents {
        let (c, r) = (s.at(off), s.row(t));
        if s.big && s.put(shape, c, r, 0.8, "#") {
            s.keep((c - 16, c + 16), (r - 9, r + 1));
        }
    }
    // Bulbs between two poles and a third.
    let posts = [0.1, 0.27, 0.47].map(|o| s.at(o));
    let top = s.row(-0.2);
    let on = if s.lit { 1.0 } else { 0.7 };
    for p in posts.windows(2) {
        let hang = s.size(5.0) as f64;
        s.rope((p[0], top), (p[1], top), hang, 0.6, |st, c, r| {
            if c.rem_euclid(6) == 0 {
                st.dot(c, r + 1, ('o', on));
                st.hide(c - 1, c + 1, r - 1);
            }
        });
    }
    for c in posts {
        for r in top - 1..s.row(0.1) {
            s.dot(c, r, ('|', 0.7));
        }
        s.hide(c, c, top - 1);
    }
    if s.big {
        let (c, r) = (s.at(if s.tall { 0.1 } else { 0.18 }), s.row(0.52));
        if s.put(FIRE, c, r, 0.94, "*") {
            s.keep((c - 14, c + 14), (r - 5, r + 1));
            for d in [-1, 1] {
                s.put(&[".=======.", "'-------'"], c + d * 15, r + 1, 0.7, "");
            }
        }
    }
    s.scatter(
        34,
        70,
        (0.1, 1.0),
        &[FERNS[2], TUFTS[0], STONES[1], STONES[0], TUFTS[1]],
        0.6,
    );
}
