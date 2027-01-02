//! Town: a canal, a square under a clock, a street with a tram, a city of
//! signs, a cathedral, roofs under a pagoda.

use super::super::layers::Layer;
use super::super::stage::*;
use super::fields::strs;
use super::woods::cherry;
use crate::math::smoothstep;

const BICYCLE: &[&str] = &[
    r"   __   _, ",
    r"   \__|_/  ",
    r" .-.\ / .-.",
    r" \_/ ' '\_/",
];
const BENCH: &[&str] = &[r"===========", r"===========", r" |       | "];
const PIGEONS: [&[&str]; 3] = [&[r".@>"], &[r"<@,"], &[r" _ ", r"/@>"]];

pub(super) const CANAL_WATER: f64 = 0.16;

/// A tall narrow house: `kind` is how its gable ends.
fn gabled(s: &mut Stage, (c0, c1): (i64, i64), (top, foot): (i64, i64), kind: i64, shade: f64) {
    let (c, half) = ((c0 + c1).div_euclid(2), (c1 - c0) / 2);
    s.block((c0, c1), (top, foot), shade, (4, 4), 0.56);
    let high = (half as f64 / s.wide * 1.1).round() as i64 + 1;
    for d in 0..=high {
        let v = d as f64 / high as f64;
        let w = match kind {
            // Steps, a bell, a neck, a plain point.
            0 => ((1.0 - v) * 4.0).ceil() / 4.0 * half as f64,
            1 => half as f64 * (1.0 - smoothstep(0.1, 0.8, v) * 0.7),
            2 => half as f64 * if v < 0.24 { 1.0 } else { 0.46 },
            _ => half as f64 * (1.0 - v),
        } as i64;
        let r = top - d;
        for x in -w..=w {
            let m = if d == high {
                (if kind == 3 { '^' } else { '_' }, shade)
            } else if x.abs() == w {
                (
                    match kind {
                        3 if x > 0 => '\\',
                        3 => '/',
                        _ => '|',
                    },
                    shade,
                )
            } else {
                DARK
            };
            s.dot(c + x, r, m);
        }
        if kind == 0 && w < half && d < high {
            s.dot(c - w - 1, r + 1, ('_', shade));
            s.dot(c + w + 1, r + 1, ('_', shade));
        }
        s.hide(c - w, c + w, r);
    }
    // The loft, a door under it all.
    let on = if s.lit && s.h(c, 9) < 0.5 {
        ('#', 0.96)
    } else {
        ('o', shade * 0.8)
    };
    s.dot(c, top - high / 3, on);
    for r in foot - 3..=foot {
        s.dot(c - 1, r, ('|', shade));
        s.dot(c, r, DARK);
        s.dot(c + 1, r, ('|', shade));
    }
    s.dot(c, foot - 3, ('_', shade));
}

const BARGE: &[&str] = &[
    r"         ________________      ",
    r"     ___|_##_|_##_|_##_|_|     ",
    r" \__/                     \__/ ",
    r"  \  o    o    o    o    o  /  ",
    r"~~~'-----------------------'~~~",
];
const ROWBOAT: &[&str] = &[r"\_          _/", r" \'-.____.-'/ ", r"~~'--------'~~"];

/// Narrow houses along a canal, a bridge in arches, boats tied up.
pub(super) fn canal_town(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.04,
        ..HILLS
    }]);
    // A church far behind the roofs.
    let (c, foot) = (s.at(0.05), s.row(0.02));
    let (half, high) = (s.span(1.8).max(2), s.size(21.0));
    if s.free(c, half) {
        s.block((c - half, c + half), (foot - high, foot), 0.44, (0, 1), 0.0);
        s.roof((c - half, c + half), foot - high, s.size(8.0), 0.44, '\'');
    }
    let water = s.row(CANAL_WATER);
    let quay = water - 2;
    let mut c = -(s.h(0, 1) * 9.0) as i64;
    let mut i = 0;
    while c < s.cols {
        let w = s.span(4.6 + 2.8 * s.h(i, 2)).max(7);
        let high = s.size(13.0 + 11.0 * s.h(i, 3));
        if s.free(c + w / 2, w / 2 - 2) {
            let kind = (s.h(i, 4) * 4.0) as i64;
            let shade = 0.66 + 0.2 * s.h(i, 5);
            gabled(s, (c, c + w), (quay - high, quay), kind, shade);
        }
        c += w + i64::from(s.h(i, 6) < 0.2) * 3;
        i += 1;
    }
    for c in 0..s.cols {
        s.dot(c, quay + 1, ('=', 0.8));
        s.dot(c, quay + 2, (if c % 5 == 0 { '|' } else { '_' }, 0.5));
    }
    s.pond(water + 1);
    s.mirror(water + 1, s.size(17.0), 0.66);
    for i in 0..13 {
        let c = (i * 2 + 1) * s.cols / 26;
        let h = s.size(6.0);
        s.lamp(c, quay, h, 0.84);
    }
    // The bridge over to this side, three arches of it.
    let (a, b) = (s.at(if s.tall { 0.02 } else { 0.1 }), s.at(0.5));
    let (c0, c1) = (a.min(b), a.max(b));
    let (foot, high) = (s.row(0.56), s.size(12.0));
    let mid = (c0 + c1) as f64 / 2.0;
    let half = (c1 - c0) as f64 / 2.0;
    s.mass((c0, c1), (foot - high - 4, foot), |_, c, r| {
        let u = (c as f64 - mid) / half;
        let deck = foot - (high as f64 * (1.0 - 0.34 * u * u)) as i64;
        if r < deck {
            return None;
        }
        // Which arch this column is under, and how high it is there.
        let (at, wide, tall) = match u {
            u if u.abs() < 0.3 => (0.0, 0.26, 0.74),
            u => (0.58 * u.signum(), 0.2, 0.56),
        };
        let a = (u - at) / wide;
        let under = foot - (tall * high as f64 * (1.0 - a * a).max(0.0).sqrt()) as i64;
        if a.abs() < 1.0 && r > under {
            return None;
        }
        Some(match r - deck {
            0 | 2 => ('=', 0.94),
            1 => (if c.rem_euclid(3) == 0 { '|' } else { ' ' }, 0.84),
            _ if a.abs() < 1.0 && r >= under - 1 => ('#', 0.66),
            _ => Stage::brick(c, r, 8, 0.56),
        })
    });
    for c in c0..=c1 {
        for d in 1..s.size(6.0) {
            if s.h(c, d + 60) < 0.5 - 0.07 * d as f64 {
                s.dot(
                    c,
                    foot + d,
                    (['~', '-', '|', '~'][c.rem_euclid(4) as usize], 0.5),
                );
            }
        }
    }
    s.keep((c0, c1), (foot - high - 4, foot + 2));
    if s.big {
        for t in [-0.6, 0.0, 0.6] {
            let c = (mid + t * half) as i64;
            let r = foot - (high as f64 * (1.0 - 0.34 * t * t)) as i64;
            let h = s.size(6.0);
            s.lamp(c, r - 1, h, 0.9);
        }
        let c = (mid + 0.3 * half) as i64;
        s.put(BICYCLE, c, foot - (high as f64 * 0.96) as i64, 0.9, "");
        for (off, t, shape) in [
            (-0.43, 0.56, BARGE),
            (0.3, 0.92, BARGE),
            (-0.36, 0.9, ROWBOAT),
            (0.14, 0.9, ROWBOAT),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, shape.len() as i64) && s.put(shape, c, r, 0.9, "#") {
                s.keep((c - half, c + half), (r - 5, r + 1));
            }
        }
    }
}

/// A square paved to one point, in rows that close up with distance.
fn paving(s: &mut Stage, first: i64, vanish: f64, shade: f64) {
    let (rows, deep) = (s.rows, (s.rows - first) as f64);
    let mut last = -1;
    for r in first..rows {
        let d = (r - first) as f64 + 2.0;
        let course = (62.0 / d) as i64;
        let joint = course != last;
        last = course;
        for c in 0..s.cols {
            let x = (c as f64 - vanish) / d * 1.3 + 400.0 + 0.5 * (course % 2) as f64;
            let edge = x.fract() * d / 1.3 < 1.0;
            let m = if joint && s.h(c, r) < 0.8 {
                ('_', shade * 0.8)
            } else if edge && d > deep * 0.16 {
                (if c as f64 > vanish { '\\' } else { '/' }, shade * 0.7)
            } else {
                DARK
            };
            s.dot(c, r, m);
        }
    }
}

const FOUNTAIN: &[&str] = &[
    r"           .:|:.           ",
    r"         .' \|/ '.         ",
    r"        '  '.|.'  '        ",
    r"       .  '--|--'  .       ",
    r"      '  / \_|_/ \  '      ",
    r"     .  '  .-|-.  '  .     ",
    r"   _____'______|____'_____ ",
    r"  /~ ~ ~~~ ~ ~~ ~ ~~~ ~ ~\ ",
    r"  \_______________________/",
    r"  '=======================' ",
];

/// A clock tower over an arcaded square, its four faces lit.
pub(super) fn clock_tower(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.05,
        ..HILLS
    }]);
    // Arcades on both sides, lower than the tower.
    let foot = s.row(0.12);
    let c = s.at(if s.tall { 0.24 } else { 0.25 });
    let on = if s.lit { ('#', 0.9) } else { ('#', 0.36) };
    for (a, b) in [(0.07, 0.5), (-0.27, -0.5)] {
        let (a, b) = (s.at(a), s.at(b));
        let (c0, c1) = (a.min(b) - i64::from(a.min(b) < 9) * 4, a.max(b) + 4);
        let high = s.size(15.0);
        s.mass((c0, c1), (foot - high - 2, foot), |_, x, r| {
            Some(match r - foot + high {
                -2 => (if (x - c0) % 6 < 3 { '^' } else { ' ' }, 0.6),
                -1 => ('_', 0.7),
                0 => ('=', 0.7),
                _ if x == c0 || x == c1 => ('|', 0.7),
                d if d == high * 46 / 100 => ('=', 0.66),
                _ => DARK,
            })
        });
        let gap = s.span(3.6).max(6);
        let mut x = c0 + gap / 2 + 1;
        while x + gap / 2 < c1 {
            let (half, tall) = ((gap / 2 - 1).max(1), high * 42 / 100);
            s.arch(x, foot, (half, tall), false, 0.66, on);
            let lit = s.lit && s.h(x, 3) < 0.6;
            for d in 0..(high / 5).max(1) {
                for e in 0..(half).max(1) {
                    let m = if lit { ('#', 0.96) } else { (':', 0.4) };
                    s.dot(x - half / 2 + e, foot - high * 66 / 100 - d, m);
                }
            }
            x += gap;
        }
    }
    let vanish = s.at(0.1) as f64;
    paving(s, foot + 1, vanish, 0.44);
    // The tower.
    let (half, high) = (s.span(6.0), s.size(52.0));
    if s.free(c, half + 2) {
        let top = foot - high;
        s.mass((c - half, c + half), (top, foot), |_, x, r| {
            let u = (x - c).abs();
            Some(if u == half || u == half - 3 {
                ('|', 0.86)
            } else if r == top {
                ('_', 0.9)
            } else if u > half - 3 {
                (if r % 3 == 0 { '=' } else { ' ' }, 0.6)
            } else {
                Stage::brick(x, r, 8, 0.36)
            })
        });
        for d in [24, 46, 66] {
            let r = foot - high * d / 100;
            for x in -half - 1..=half + 1 {
                s.dot(c + x, r, ('=', 0.9));
            }
        }
        for d in [6, 30, 52] {
            let (w, h) = (s.span(1.3).max(1), s.size(6.0));
            let r = foot - high * d / 100;
            s.arch(c, r, (w, h), true, 0.84, on);
        }
        // The face: a ring, its hours, two hands.
        let (size, cy) = (half as f64 / s.wide * 0.96, foot - high * 84 / 100);
        let now = s.h(c, 2);
        s.mass(
            (c - half, c + half),
            (cy - size as i64 - 1, cy + size as i64 + 1),
            |st, x, r| {
                let (u, v) = ((x - c) as f64 / st.wide / size, (r - cy) as f64 / size);
                let d = (u * u + v * v).sqrt();
                if d > 1.04 {
                    return Some(Stage::brick(x, r, 8, 0.4));
                }
                let hand = |turn: f64, long: f64| {
                    let a = turn * std::f64::consts::TAU;
                    let (x, y) = (
                        crate::math::sin(a),
                        -crate::math::sin(a + std::f64::consts::FRAC_PI_2),
                    );
                    let along = u * x + v * y;
                    (u * y - v * x).abs() < 0.1 && along > -0.04 && along < long
                };
                Some(if d > 0.84 {
                    let hour = (0..12).any(|k| {
                        let a = f64::from(k) * std::f64::consts::FRAC_PI_6;
                        (u * crate::math::sin(a + std::f64::consts::FRAC_PI_2)
                            - v * crate::math::sin(a))
                        .abs()
                            < 0.1
                    });
                    (if hour { '#' } else { 'o' }, 0.98)
                } else if hand(now, 0.72) || hand(now * 12.0, 0.46) {
                    ('#', if st.lit { 0.3 } else { 0.98 })
                } else if st.lit {
                    ('-', 0.66)
                } else {
                    DARK
                })
            },
        );
        // The belfry and the spire over it.
        let (w, h) = (half * 7 / 10, s.size(7.0));
        s.block((c - w, c + w), (top - h, top), 0.84, (0, 1), 0.0);
        for d in [-1, 0, 1] {
            let (x, a, b) = (c + d * w * 6 / 10, (w / 5).max(1), h * 7 / 10);
            s.arch(x, top - 1, (a, b), false, 0.8, ('#', 0.5));
        }
        for d in [-half + 1, half - 1] {
            s.roof((c + d - 1, c + d + 1), top - 1, s.size(4.0), 0.86, ' ');
        }
        let spire = s.size(15.0);
        s.roof((c - w, c + w), top - h, spire, 0.9, '\'');
        for d in 1..4 {
            s.dot(
                c,
                top - h - spire - d,
                (if d == 2 { '+' } else { '|' }, 0.95),
            );
        }
    }
    s.keep((c - half - 2, c + half + 2), (foot - high, foot + 1));
    if s.big {
        let (c, r) = (s.at(if s.tall { 0.14 } else { 0.36 }), s.row(0.56));
        if s.put(FOUNTAIN, c, r, 0.9, "") {
            s.keep((c - 14, c + 14), (r - 10, r + 1));
        }
        for (off, t, h) in [
            (0.13, 0.34, 10.0),
            (0.47, 0.34, 10.0),
            (-0.38, 0.34, 10.0),
            (0.22, 0.84, 15.0),
            (-0.45, 0.8, 15.0),
        ] {
            let (c, r, h) = (s.at(off), s.row(t), s.size(h));
            if s.open(c, r, 2, 4) {
                s.lamp(c, r, h, 0.88);
                s.keep((c - 2, c + 2), (r - h, r));
            }
        }
        let (c, r) = (s.at(0.45), s.row(0.9));
        s.put(BENCH, c, r, 0.84, "");
        s.keep((c - 6, c + 6), (r - 3, r));
    }
    s.scatter(20, 70, (0.3, 1.0), &PIGEONS, 0.8);
}

const TRAM: &[&str] = &[
    r"           ___|___           ",
    r"    ______/_______\______    ",
    r"   /______=======_________\  ",
    r"  |  ___________________  |  ",
    r"  | |  ~~ ~~~~ ~~~ ~~~  | |  ",
    r"  | |___________________| |  ",
    r"  | .------. .---. .-----.|  ",
    r"  | |######| |###| |#####||  ",
    r"  | |######| |###| |#####||  ",
    r"  | |######| |###| |#####||  ",
    r"  | '------' '---' '-----'|  ",
    r"  |=======================|  ",
    r"  |  .-.             .-.  |  ",
    r"  |  |O|    \\_//    |O|  |  ",
    r"  |  '-'             '-'  |  ",
    r"  |_______________________|  ",
    r"  '=\___/=============\___/='",
    r"      '-'             '-'    ",
];

/// A tram on its way up a steep street, houses stepping up beside it.
pub(super) fn tram_street(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.05,
            ..HILLS
        },
        Layer { base: 0.0, ..GRASS },
    ]);
    let (vc, top) = (s.at(if s.tall { 0.14 } else { 0.24 }), s.row(-0.36));
    let (near, foot) = (s.at(if s.tall { 0.16 } else { 0.24 }), s.rows);
    // Half the street's width at a row: it widens as it comes down.
    let deep = (foot - top) as f64;
    let half = |r: i64| {
        let t = (r - top) as f64 / deep;
        2.0 + (3.0 + 50.0 * t) * t
    };
    let mid = |r: i64| vc as f64 + (near - vc) as f64 * (r - top) as f64 / deep;
    // The hill it climbs.
    s.mass((0, s.cols - 1), (top, s.row(0.2)), |st, c, r| {
        let x = (c - vc).abs() as f64 / st.cols as f64;
        let y = top as f64 + (st.row(0.06) - top) as f64 * smoothstep(0.02, 0.4, x);
        (r as f64 >= y).then_some(if r as f64 - y < 1.0 { ('_', 0.5) } else { DARK })
    });
    // Houses up both sides, far ones first.
    for k in 0..9 {
        let t = 0.05 + 0.6 * (k as f64 / 8.0) * (k as f64 / 8.0);
        let r = top + (deep * t) as i64;
        for side in [-1i64, 1] {
            let w = (4.0 + 24.0 * t) * s.ctx.row_scale();
            let c0 = mid(r) + side as f64 * (half(r) + 1.0 + w * 0.9);
            let (c, w) = (c0 as i64, w as i64);
            let high = s.size(7.0 + 32.0 * t);
            if !s.free(c, w + 1) {
                continue;
            }
            let shade = 0.5 + 0.5 * t;
            gabled(
                s,
                (c - w, c + w),
                (r - high, r),
                (k + side + 1).rem_euclid(2) * 2 + 1,
                shade,
            );
            // A bay window, steps to the door.
            if w > 9 {
                let bay = (c - side * w / 2, (w / 4).max(2));
                for y in r - high * 3 / 4..r - high / 5 {
                    for x in -bay.1..=bay.1 {
                        let m = match (x.abs() == bay.1, (y - r).rem_euclid(5)) {
                            (true, _) => ('|', shade),
                            (_, 0) => ('=', shade),
                            (_, 2 | 3) => (
                                if s.lit { '#' } else { ':' },
                                if s.lit { 0.96 } else { shade * 0.5 },
                            ),
                            _ => DARK,
                        };
                        s.dot(bay.0 + x, y, m);
                    }
                }
            }
        }
    }
    // The street: kerbs, setts, two rails, a cable overhead.
    for r in top..foot {
        let (w, m) = (half(r), mid(r));
        let t = (r - top) as f64 / deep;
        for x in -(w as i64)..=w as i64 {
            let c = (m + x as f64) as i64;
            let u = x as f64 / w;
            let sett = (r + x / 3).rem_euclid(4) == 0 && s.h(c, r) < 0.16 + 0.1 * t;
            let g = if u > 0.0 { '\\' } else { '/' };
            let line = |at: f64| ((u.abs() - at) * w).abs() < 0.5;
            let m = if x.abs() == w as i64 {
                (g, 0.8)
            } else if line(0.26) {
                (if t < 0.4 { '|' } else { g }, 0.84)
            } else if line(0.9) && t > 0.2 {
                (g, 0.5)
            } else if sett {
                ('_', 0.4)
            } else {
                DARK
            };
            s.dot(c, r, m);
        }
    }
    let w = half(foot) as i64;
    s.keep((near - w, near + w), (top, foot));
    if s.big {
        let r = s.row(0.56);
        let c = mid(r) as i64;
        let wire = r - TRAM.len() as i64 + 1;
        s.line((vc, top - s.size(7.0)), (c, wire), 0.5);
        s.put(TRAM, c, r, 0.94, "#");
        // Another far up.
        let r = s.row(-0.2);
        let c = mid(r) as i64;
        s.put(&[r" ___ ", r"|###|", r"|___|", r"'o-o'"], c, r, 0.84, "#");
    }
    for (off, t, h) in [
        (-0.4, 0.3, 13.0),
        (-0.47, 0.66, 18.0),
        (0.48, 0.96, 20.0),
        (0.03, 0.3, 11.0),
    ] {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.open(c, r, 2, 3) {
            s.lamp(c, r, h, 0.84);
        }
    }
    // The other side of town, on the group's side.
    let (mut c, mut i) = (s.at(-0.5).min(s.at(-0.3)), 0);
    let end = s.at(-0.5).max(s.at(-0.3));
    while c < end {
        let w = s.span(4.0 + 2.0 * s.h(i, 40)).max(6);
        let (foot, high) = (s.row(0.12), s.size(9.0 + 7.0 * s.h(i, 41)));
        if s.free(c + w / 2, w / 2) {
            gabled(
                s,
                (c, c + w),
                (foot - high, foot),
                (s.h(i, 42) * 4.0) as i64,
                0.6,
            );
        }
        c += w;
        i += 1;
    }
}

/// Towers hung with signs, bridges between them, the street wet.
pub(super) fn neon_city(s: &mut Stage) {
    s.land(&[Layer {
        base: -0.02,
        ..HILLS
    }]);
    let street = s.row(0.18);
    // Three ranks of towers, the nearest at the sides.
    let mut signs = Vec::new();
    for (rank, n, low, high) in [(0, 22, 26.0, 30.0), (1, 15, 20.0, 34.0), (2, 9, 30.0, 34.0)] {
        let shade = [0.26, 0.42, 0.7][rank];
        for i in 0..n {
            let key = rank as i64 * 100 + i;
            let off = (i as f64 + 0.5 + 0.5 * (s.h(key, 1) - 0.5)) / n as f64 - 0.5;
            let c = s.at(off);
            let half = s
                .span([2.6, 3.6, 5.0][rank] * (0.7 + 0.6 * s.h(key, 2)))
                .max(2);
            let up = s.size((low + high * s.h(key, 3)) * (0.6 + 0.8 * off.abs()));
            if !s.free(c, half + 1) || rank == 2 && off.abs() < 0.16 {
                continue;
            }
            let (top, foot) = (street - up, street);
            s.block(
                (c - half, c + half),
                (top, foot),
                shade,
                (3, 3),
                0.44 - 0.08 * rank as f64,
            );
            // Tanks, masts and a crown on the roof.
            match (s.h(key, 4) * 4.0) as i64 {
                0 => {
                    for d in 1..s.size(8.0) {
                        s.dot(c, top - d, ('|', shade));
                    }
                    let r = top - s.size(8.0);
                    s.dot(c, r, ('*', if s.lit { 1.0 } else { shade }));
                    s.hide(c, c, r);
                }
                1 => {
                    let w = half / 2;
                    s.block((c - w, c + w), (top - s.size(4.0), top), shade, (0, 1), 0.0);
                }
                2 => s.roof((c - half, c + half), top, s.size(5.0), shade, '-'),
                _ => (),
            }
            if rank > 0 && s.h(key, 5) < 0.84 {
                let tall = s.size(9.0 + 9.0 * s.h(key, 6));
                let side = if s.h(key, 7) < 0.5 { -1 } else { 1 };
                let r = top + s.size(4.0 + 8.0 * s.h(key, 8));
                signs.push((c + side * (half - 1), r, tall.min(foot - r - 3), rank, key));
            }
        }
    }
    // Signs down the fronts: a frame, and strokes that could be letters.
    const STROKES: [&str; 8] = ["=+=", "|#|", "%=%", "/-\\", "o=o", "+|+", "<X>", "^#^"];
    let glow = if s.lit { 1.0 } else { 0.84 };
    for &(c, r, tall, rank, key) in &signs {
        if !s.free(c, 4) || tall < 4 {
            continue;
        }
        let w: i64 = if rank == 2 { 3 } else { 2 };
        for d in 0..=tall {
            for x in -w..=w {
                let inner = (x + 1) as usize;
                let m = if d == 0 || d == tall {
                    ('=', glow)
                } else if x.abs() == w {
                    ('|', glow)
                } else if w == 3 && x.abs() == 2 {
                    DARK
                } else if d % 3 != 0 {
                    let row = STROKES[(s.h(key, d / 3 * 2 + d % 3) * 8.0) as usize];
                    (row.as_bytes()[inner] as char, glow)
                } else {
                    DARK
                };
                s.dot(c + x, r + d, m);
            }
        }
        s.hide(c - w, c + w, r);
    }
    // Bridges from tower to tower, a train on one.
    for (k, t) in [-0.3, -0.56].into_iter().enumerate() {
        let r = s.row(t);
        let (a, b) = (s.at(0.1), s.at(0.5));
        for c in a.min(b)..=a.max(b) {
            s.dot(c, r, ('=', 0.84));
            s.dot(c, r + 1, (if c % 4 == 0 { 'x' } else { '-' }, 0.6));
            s.hide(c, c, r);
        }
        let (c, n) = (s.at(0.24 + 0.1 * k as f64), s.span(7.0));
        for x in -n..=n {
            let m = match x.rem_euclid(6) {
                _ if x.abs() == n => ('|', 0.9),
                0 => ('|', 0.8),
                _ => ('#', if s.lit { 0.98 } else { 0.5 }),
            };
            s.dot(c + x, r - 1, m);
            s.dot(c + x, r - 2, ('_', 0.9));
            s.hide(c + x, c + x, r - 2);
        }
    }
    // Cars in the air, in two lanes.
    for i in 0..12 {
        let c = (s.h(i, 60) * s.cols as f64) as i64;
        let r = s.row(-0.44 - 0.2 * (i % 2) as f64) + (s.h(i, 61) * 3.0) as i64;
        if s.free(c, 4) {
            let m = if i % 2 == 0 { "<=o-" } else { "-o=>" };
            for (x, g) in m.chars().enumerate() {
                s.dot(c + x as i64, r, (g, glow * 0.9));
            }
            s.hide(c, c + 3, r);
        }
    }
    // The street: every light again in the wet, drawn out.
    for r in street..s.rows {
        for c in 0..s.cols {
            s.dot(c, r, if r == street { ('=', 0.8) } else { DARK });
        }
    }
    let long = (s.rows - street) as f64;
    for &(c, _, _, rank, key) in &signs {
        for d in 1..(long * 0.9) as i64 {
            let t = d as f64 / long;
            for x in -3..=3i64 {
                if s.h(c + x + key, d) < (0.74 - 0.7 * t) * (1.0 - 0.16 * x.abs() as f64) {
                    let g = if x.abs() < 2 { '#' } else { '-' };
                    s.dot(
                        c + x,
                        street + d,
                        (g, (0.7 - 0.5 * t) * (0.66 + 0.2 * rank as f64)),
                    );
                }
            }
        }
    }
    for i in 0..220 {
        let (c, r) = (
            (s.h(i, 70) * s.cols as f64) as i64,
            street + 2 + (s.h(i, 71) * long) as i64,
        );
        s.faint(c, r, (['-', '_', '~', '.'][(i % 4) as usize], 0.4));
    }
    if s.big {
        const STALL: &[&str] = &[
            r"  .=================.  ",
            r" /=|=|=|=|=|=|=|=|=|=\ ",
            r"'v'v'v'v'v'v'v'v'v'v'v'",
            r" |  o    o    o    o | ",
            r" |__#____#____#____#_| ",
            r" |===================| ",
            r" |  |  |  |  |  |  | | ",
            r" |__|__|__|__|__|__|_| ",
        ];
        const BIKE: &[&str] = &[
            r"     __/%\_    ",
            r"  __/=====\__> ",
            r" /.-.\===/.-.\ ",
            r" '\_/'   '\_/' ",
        ];
        for (off, t, shape, back) in [
            (0.18, 0.56, STALL, false),
            (0.38, 0.66, STALL, false),
            (-0.42, 0.6, STALL, false),
            (0.29, 0.9, BIKE, false),
            (-0.37, 0.94, BIKE, true),
        ] {
            let (c, r) = (s.at(off), s.row(t));
            let shape = s.facing(shape, back);
            let half = shape[0].len() as i64 / 2;
            if s.open(c, r, half, 6) && s.put(&strs(&shape), c, r, 0.9, "o#") {
                s.keep((c - half, c + half), (r - 8, r + 1));
            }
        }
    }
}

/// Two towers and a rose window between, buttresses flying at the sides.
pub(super) fn cathedral(s: &mut Stage) {
    s.land(&[
        Layer {
            base: -0.05,
            ..HILLS
        },
        Layer {
            base: -0.01,
            ..WOODS
        },
    ]);
    let foot = s.row(0.14);
    let vanish = s.at(0.24) as f64;
    paving(s, foot + 1, vanish, 0.4);
    // Old roofs round the square.
    for i in 0..20 {
        let c = s.at((i as f64 + 0.5) / 20.0 - 0.5);
        let w = s.span(3.6 + 1.6 * s.h(i, 1));
        let high = s.size(5.0 + 4.0 * s.h(i, 2));
        if s.free(c, w / 2 + 2) {
            s.block(
                (c - w / 2, c + w / 2),
                (foot - high, foot),
                0.5,
                (5, 3),
                0.6,
            );
            let up = (w as f64 / s.wide * 0.5) as i64;
            s.roof((c - w / 2, c + w / 2), foot - high, up, 0.5, '\'');
        }
    }
    s.fit(if s.tall { 0.2 } else { 0.27 }, 15.6, |s, c| {
        minster(s, c, foot)
    });
    for (off, t, h) in [(-0.43, 0.2, 21.0), (0.49, 0.3, 24.0)] {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.open(c, r, 9, 4) {
            s.tree(c, r, h, 0.66, 0.06);
            s.keep((c - 9, c + 9), (r - 9, r));
        }
    }
    for (off, t, h) in [
        (0.11, 0.44, 12.0),
        (0.4, 0.52, 13.0),
        (-0.36, 0.5, 13.0),
        (0.2, 0.86, 17.0),
    ] {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.open(c, r, 2, 4) {
            s.lamp(c, r, h, 0.86);
            s.keep((c - 2, c + 2), (r - h, r));
        }
    }
    if s.big {
        for (off, t) in [(0.32, 0.72), (-0.44, 0.8)] {
            let (c, r) = (s.at(off), s.row(t));
            if s.open(c, r, 6, 3) {
                s.put(BENCH, c, r, 0.84, "");
                s.keep((c - 6, c + 6), (r - 3, r));
            }
        }
    }
    s.scatter(26, 70, (0.24, 1.0), &PIGEONS, 0.8);
}

fn minster(s: &mut Stage, c: i64, foot: i64) {
    let (tower, gap, high) = (s.span(4.4), s.span(11.0), s.size(39.0));
    let whole = gap + tower;
    let on = if s.lit { ('#', 0.96) } else { ('#', 0.44) };
    // The nave behind, its ridge and the thin spire over the crossing.
    let nave = s.size(29.0);
    s.mass((c - gap, c + gap), (foot - nave - 2, foot), |_, x, r| {
        Some(match r - foot + nave {
            d if d < 0 => (if x % 4 == 0 { '+' } else { ' ' }, 0.7),
            0 => ('=', 0.84),
            _ => DARK,
        })
    });
    let (h, w) = (s.size(24.0), s.span(1.4).max(1));
    s.form(
        c,
        (foot - nave - h, foot - nave),
        0.84,
        |v| w as f64 * v + if v > 0.8 { 1.0 } else { 0.0 },
        |_, _, _, _, r| (if r % 2 == 0 { 'x' } else { ' ' }, 0.6),
    );
    // Buttresses, two arcs to each side.
    for side in [-1i64, 1] {
        for k in 0..2 {
            let (x0, y0) = (c + side * (whole + 1), foot - high * (64 - 26 * k) / 100);
            let (x1, y1) = (x0 + side * s.span(5.0), y0 + s.size(9.0));
            for d in 0..2 {
                s.curve(0.76, |v| {
                    let k = 1.0 - (1.0 - v) * (1.0 - v);
                    (
                        x0 as f64 + (x1 - x0) as f64 * v,
                        d as f64 + y0 as f64 + (y1 - y0) as f64 * (v * v * 0.8 + 0.2 * k),
                    )
                });
            }
        }
        let x = c + side * (whole + s.span(5.6));
        let top = foot - high / 2;
        s.block((x - 1, x + 1), (top, foot), 0.76, (0, 1), 0.0);
        s.roof((x - 1, x + 1), top, s.size(4.0), 0.8, ' ');
    }
    // The two towers.
    for side in [-1i64, 1] {
        let x = c + side * gap;
        let top = foot - high;
        s.mass((x - tower, x + tower), (top, foot), |_, a, r| {
            let u = (a - x).abs();
            let band = (r - top).rem_euclid((high / 4).max(4));
            Some(if u == tower || u == tower - 2 {
                ('|', 0.88)
            } else if r == top || band == 0 {
                ('=', 0.88)
            } else if band == 1 {
                (if a % 2 == 0 { '^' } else { ' ' }, 0.6)
            } else if u > tower - 2 {
                (if r % 4 == 0 { '-' } else { ' ' }, 0.6)
            } else {
                DARK
            })
        });
        for k in 1..4 {
            let r = top + high * k / 4 - 2;
            for d in [-1, 1] {
                let size = ((tower / 4).max(1), high * 15 / 100);
                s.arch(
                    x + d * tower * 4 / 10,
                    r,
                    size,
                    true,
                    0.8,
                    if k == 1 { ('#', 0.4) } else { on },
                );
            }
        }
        let spire = s.size(if side > 0 { 21.0 } else { 18.0 });
        s.form(
            x,
            (top - spire, top - 1),
            0.9,
            |v| (tower - 1) as f64 * v,
            |_, u, v, _, r| {
                if r % 4 == 0 && v > 0.2 {
                    ('-', 0.6)
                } else if u > 0.2 {
                    (':', 0.5)
                } else {
                    DARK
                }
            },
        );
        for d in [-tower + 1, tower - 1] {
            s.roof((x + d - 1, x + d + 1), top, s.size(5.0), 0.86, ' ');
        }
        for d in 1..4 {
            s.dot(x, top - spire - d, (if d == 2 { '+' } else { '|' }, 0.95));
        }
    }
    // Between them: the rose, a row of saints, three doors.
    let inner = gap - tower;
    let (size, cy) = (inner as f64 / s.wide * 0.94, foot - nave * 66 / 100);
    s.mass(
        (c - inner + 1, c + inner - 1),
        (cy - size as i64 - 1, cy + size as i64 + 1),
        |st, x, r| {
            let (u, v) = ((x - c) as f64 / st.wide / size, (r - cy) as f64 / size);
            let d = (u * u + v * v).sqrt();
            if d > 1.03 {
                return None;
            }
            let petal = (0..6).any(|k| {
                let a = f64::from(k) * std::f64::consts::FRAC_PI_6;
                (u * crate::math::sin(a + std::f64::consts::FRAC_PI_2) - v * crate::math::sin(a))
                    .abs()
                    < 0.075
            });
            let glass = |bright: f64| {
                if st.lit {
                    (['#', '%', '*'][(st.h(x, r) * 3.0) as usize], bright)
                } else {
                    (['o', '%', '*'][(st.h(x, r) * 3.0) as usize], bright * 0.66)
                }
            };
            Some(match d {
                d if d > 0.86 => ('O', 0.98),
                d if d < 0.16 => ('@', 0.98),
                d if (0.5..0.58).contains(&d) => ('o', 0.9),
                _ if petal => (
                    if v.abs() > u.abs() * 1.6 {
                        '|'
                    } else if u.abs() > v.abs() * 1.6 {
                        '-'
                    } else if (u > 0.0) == (v > 0.0) {
                        '\\'
                    } else {
                        '/'
                    },
                    0.9,
                ),
                _ => glass(0.96),
            })
        },
    );
    let row = foot - nave * 32 / 100;
    for x in -inner + 1..inner {
        s.dot(c + x, row, ('=', 0.84));
        s.dot(c + x, row - 1, (if x % 3 == 0 { '!' } else { ' ' }, 0.8));
        s.dot(c + x, row - 2, (if x % 3 == 0 { 'o' } else { ' ' }, 0.8));
    }
    for (x, size) in [(0, 1.0), (-gap, 0.7), (gap, 0.7)] {
        for (k, m) in [(0, ('.', 0.5)), (1, on)] {
            let half = (s.span(3.2 * size) - k * 2).max(1);
            let tall = (nave as f64 * 0.3 * size) as i64 - k;
            s.arch(c + x, foot, (half, tall), true, 0.94 - 0.1 * k as f64, m);
        }
    }
    for i in 0..3 {
        for x in -whole - i * 2..=whole + i * 2 {
            s.dot(c + x, foot + 1 + i, (if i == 1 { '_' } else { '=' }, 0.7));
        }
    }
    let reach = whole + s.span(7.0);
    s.keep((c - reach, c + reach), (foot - high, foot + 4));
    // Birds round the spires.
    for i in 0..9 {
        let (c, r) = (
            c + ((s.h(i, 90) - 0.5) * whole as f64 * 5.0) as i64,
            foot - high - (s.h(i, 91) * 15.0) as i64,
        );
        for (d, g) in [(-1, '\\'), (0, 'v'), (1, '/')] {
            s.faint(c + d, r, (g, 0.7));
        }
    }
}

/// A roof with its eaves turned up at the ends: `half` columns either side
/// at the eaves, `high` rows from there to the ridge, `flat` of its width
/// at the top.
fn swept(s: &mut Stage, c: i64, eave: i64, (half, high): (i64, i64), flat: f64, shade: f64) {
    let (w, h) = (half as f64, high as f64);
    let lift = (h * 0.5).max(1.0);
    s.mass((c - half, c + half), (eave - high - 1, eave), |st, x, r| {
        let u = (x - c).abs() as f64 / w;
        let low = eave as f64 - lift * u * u * u * u;
        // Hollow slopes from the ridge to the eaves.
        let k = ((u - flat) / (1.0 - flat)).max(0.0);
        let top = eave as f64 - h + (h - lift - 0.5) * (1.0 - (1.0 - k) * (1.0 - k));
        let (low, top) = (low.round() as i64, top.round() as i64);
        if r < top.min(low) || r > low {
            return None;
        }
        Some(if r == low {
            ('=', shade)
        } else if r == top.min(low) {
            (
                if k == 0.0 {
                    '_'
                } else if x > c {
                    '\\'
                } else {
                    '/'
                },
                shade,
            )
        } else if (x - c).rem_euclid(3) == 0 {
            ('|', shade * 0.6)
        } else if st.h(x, r) < 0.1 {
            ('\'', shade * 0.5)
        } else {
            DARK
        })
    });
    for d in [-half, half] {
        s.dot(c + d, eave - lift.round() as i64 - 1, ('\'', shade));
    }
}

/// A pagoda, its roofs smaller the higher they are.
fn pagoda(s: &mut Stage, c: i64, foot: i64, tiers: i64, (half, high): (i64, i64), shade: f64) {
    let on = if s.lit { ('#', 0.96) } else { ('#', 0.46) };
    let mut r = foot;
    for i in 0..tiers {
        let k = 1.0 - 0.52 * i as f64 / tiers as f64;
        let (body, up) = (
            (half as f64 * 0.6 * k) as i64,
            (high as f64 * (0.8 + 0.2 * k)) as i64,
        );
        s.mass((c - body, c + body), (r - up, r), |_, x, y| {
            let u = x - c;
            Some(match (u + body).rem_euclid(5) {
                _ if u.abs() == body => ('|', shade),
                _ if y == r => ('=', shade),
                _ if y == r - 1 && i > 0 => ('-', shade * 0.7),
                0 => ('|', shade * 0.8),
                2 | 3 if y < r - 1 && y > r - up + 1 => on,
                _ => DARK,
            })
        });
        let size = ((half as f64 * k) as i64, (high as f64 * 0.66) as i64 + 1);
        swept(s, c, r - up, size, 0.5, shade + 0.06);
        r -= up + size.1 - 1;
    }
    for d in 1..=high {
        let g = if d == high {
            '^'
        } else if d % 2 == 0 {
            'o'
        } else {
            '='
        };
        for x in -1..=1i64 {
            if x == 0 || d % 2 == 1 && d < high {
                s.dot(
                    c + x,
                    r - d,
                    (
                        if x == 0 {
                            if d % 2 == 0 || d == high { g } else { '|' }
                        } else {
                            '-'
                        },
                        shade + 0.06,
                    ),
                );
            }
        }
    }
    s.hide(c - 1, c + 1, r - high);
}

/// A pagoda over old roofs, lanterns along the street, a white cone far
/// behind.
pub(super) fn pagoda_town(s: &mut Stage) {
    // The mountain, alone and even.
    let (c, foot) = (s.at(-0.02 + 0.06 * s.h(0, 1)), s.row(0.0));
    let (high, wide) = (s.size(31.0), s.span(50.0) as f64);
    s.form(
        c,
        (foot - high, foot),
        0.5,
        |v| wide * (0.06 + 0.3 * v + 0.64 * v * v),
        |st, u, v, c, r| {
            let snow = v < 0.3 + 0.12 * st.wave(6, c as f64 * 0.12);
            match st.h(c, r) {
                h if snow => (if h < 0.05 { '\'' } else { ' ' }, 0.4),
                h if h < 0.12 + 0.16 * Stage::round(u) => (if u > 0.0 { '\\' } else { '/' }, 0.3),
                _ => DARK,
            }
        },
    );
    s.land(&[
        Layer {
            base: -0.03,
            amp: 0.04,
            ..WOODS
        },
        GRASS,
    ]);
    // Roofs on roofs down the hill.
    for (row, n) in [(0, 13), (1, 10), (2, 8)] {
        let t = row as f64 / 2.0;
        for i in 0..n {
            let key = row * 50 + i;
            let c = s.at((i as f64 + 0.5 * (row % 2) as f64 + 0.3) / n as f64 * 1.06 - 0.53);
            let half = s.span(4.6 + 2.6 * t + 1.6 * s.h(key, 1));
            let foot = s.row(0.05 + 0.2 * t);
            let wall = s.size(4.0 + 1.6 * t);
            if !s.free(c, half) {
                continue;
            }
            let shade = 0.5 + 0.2 * t;
            s.block(
                (c - half * 8 / 10, c + half * 8 / 10),
                (foot - wall, foot),
                shade,
                (4, 3),
                0.7,
            );
            let up = s.size(3.4 + 1.2 * t);
            swept(s, c, foot - wall, (half, up), 0.46, shade + 0.06);
        }
    }
    let (half, high, foot) = (s.span(8.6), s.size(6.4), s.row(0.2));
    let c = s.beside(if s.tall { 0.24 } else { 0.28 }, half);
    if s.free(c, half) {
        pagoda(s, c, foot, 5, (half, high), 0.86);
    }
    s.keep((c - half, c + half), (0, foot + 1));
    let (c, foot) = (s.at(-0.44), s.row(0.12));
    let (half, high) = (s.span(5.0), s.size(4.2));
    if s.free(c, half) {
        pagoda(s, c, foot, 3, (half, high), 0.7);
    }
    // The street, and lanterns strung over it.
    let (from, r0, r1) = (s.at(0.16), s.row(0.26), s.rows);
    let to = s.at(0.2);
    s.way(
        (from, r0, 7.0),
        (to, r1, 44.0),
        0.0,
        0.7,
        |st, _, t, c, r| {
            let n = (18.0 / (0.2 + t)) as i64;
            match st.h(c / 4, r) {
                _ if (n + c / 9) % 5 == 0 && st.h(c, r) < 0.5 => ('_', 0.44),
                h if h < 0.06 => ('.', 0.4),
                _ => DARK,
            }
        },
    );
    let glow = if s.lit { 1.0 } else { 0.8 };
    for (k, (t, hang)) in [(0.0, 3.0), (0.26, 4.0), (0.5, 5.0)]
        .into_iter()
        .enumerate()
    {
        let r = s.row(t);
        let (a, b) = (s.at(0.06 - 0.01 * k as f64), s.at(0.36 + 0.06 * k as f64));
        let (a, b) = (a.min(b), a.max(b));
        let gap = 10 + 4 * k as i64;
        for c in [a, b] {
            if s.free(c, 1) {
                for y in r..s.row(0.3 + 0.24 * k as f64) {
                    s.dot(c, y, ('|', 0.8));
                }
                s.hide(c, c, r);
            }
        }
        s.rope((a, r), (b, r), hang, 0.66, |st, c, r| {
            if (c - a) % gap == gap / 2 && st.free(c, 2) && st.big {
                st.put(
                    &[" _ ", "|#|", "|#|", " ' "][..if k == 0 { 2 } else { 4 }],
                    c,
                    r + if k == 0 { 2 } else { 4 },
                    glow,
                    "#",
                );
            }
        });
    }
    for (off, t, h) in [(0.47, 0.5, 30.0), (-0.47, 0.6, 31.0), (-0.36, 0.28, 18.0)] {
        let (c, r, h) = (s.at(off), s.row(t), s.size(h));
        if s.free(c, s.span(4.0)) {
            cherry(s, c, r, h, 0.8);
        }
    }
    s.drift(50, 90, (-0.5, 0.8), &['*', '\'', '.', '~'], 0.6);
}
