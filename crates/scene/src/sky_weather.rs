//! Weather with a shape of its own: banks of cloud drifting over, a storm far
//! off trailing its rain, a rainbow, curtains of aurora, dust devils turning
//! over dry ground, hot-air balloons, shafts of sunlight and searchlights. `local_weather` hands these kinds over.
//!
//! Every motion is periodic in [`LOOP_MS`]. They are made for a level
//! horizon at [`HORIZON`] with the focal group on the left, then [`settle`]
//! fits them to the scene: moved to its horizon, mirrored to the far side
//! from the group, and cut where the land or a tower stands in front.

use crate::glyphs::id;
use crate::math::{TAU, sin, smoothstep};
use crate::noise::fbm1;
use crate::particles::{Drop, LOOP_MS, WeatherKind};
use crate::rng::Rng;

/// The horizon they are made for (normalised y).
const HORIZON: f64 = 0.6;
/// A row and a column of the usual grid, in screen heights.
const ROW: f64 = 1.0 / 108.0;
const COL: f64 = 0.0052;

fn frac(x: f64) -> f64 {
    x - x.floor()
}

fn cos(x: f64) -> f64 {
    sin(x + TAU / 4.0)
}

fn drop(x0: f64, y0: f64, glyph: u8, level: u32) -> Drop {
    Drop {
        x0,
        y0,
        wraps: 1,
        sway: 0.0,
        cycles: 0,
        phase: 0.0,
        glyph,
        level: level as u8,
        fall: 0.0,
    }
}

pub(crate) fn set(kind: WeatherKind, seed: u64, aspect: f64) -> Option<Vec<Drop>> {
    Some(match kind {
        WeatherKind::Clouds => clouds(seed, aspect),
        WeatherKind::DistantStorm => distant_storm(seed, aspect),
        WeatherKind::Rainbow => rainbow(seed, aspect),
        WeatherKind::Aurora => aurora(seed, aspect),
        WeatherKind::DustDevil => dust_devils(seed, aspect),
        WeatherKind::Balloons => balloons(seed, aspect),
        WeatherKind::Sunbeams => sunbeams(seed, aspect),
        WeatherKind::Searchlights => searchlights(seed, aspect),
        _ => return None,
    })
}

/// A bank of cloud: round tops over a flat base, `wide` screen heights
/// across, its base centred on `(x, y)`. Calls `put(x, y, glyph, level)`
/// with x in screen heights from the centre.
fn bank(rng: &mut Rng, wide: f64, mut put: impl FnMut(f64, f64, u8, u32)) {
    let n = 5;
    let bumps: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let along = (f64::from(i) + 0.5) / f64::from(n) - 0.5;
            let middle = 1.0 - 1.5 * along.abs();
            let r = wide * rng.range_f64(0.13, 0.23) * (0.5 + 0.8 * middle);
            (along * wide * 0.8, r)
        })
        .collect();
    let top = |x: f64| {
        bumps
            .iter()
            .map(|&(c, r)| (r * r - (x - c) * (x - c)).max(0.0).sqrt())
            .fold(0.0, f64::max)
    };
    let cols = (wide / COL) as i32;
    for i in 0..=cols {
        let x = (f64::from(i) / f64::from(cols) - 0.5) * wide;
        let high = top(x);
        if high < ROW * 0.6 {
            continue;
        }
        let slope = (top(x + COL) - top(x - COL)) / ROW;
        let glyph = match slope {
            s if s > 1.1 => id('/'),
            s if s < -1.1 => id('\\'),
            s if s.abs() < 0.35 => id('-'),
            s if s > 0.0 => id('.'),
            _ => id('`'),
        };
        put(x, -high, glyph, 5);
        if rng.chance(3, 4) {
            put(x, 0.0, *rng.choose(&[id('_'), id('-'), id('~')]), 3);
        }
        // Shaded toward the base.
        let rows = (high / ROW) as i32;
        for r in 1..rows {
            let low = 1.0 - f64::from(r) / f64::from(rows);
            if rng.unit() < 0.06 + 0.4 * low * low {
                let glyph = *rng.choose(&[id('.'), id(':'), id('\''), id('-')]);
                put(x, -f64::from(r) * ROW, glyph, if low > 0.6 { 3 } else { 2 });
            }
        }
    }
}

/// Banks of cloud high up, drifting. Each is drawn twice, half a loop apart:
/// one fades as the other comes in behind it, so it never stops moving on.
fn clouds(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "clouds");
    let count = (1.5 * aspect).round().max(1.0) as u32;
    let mut out = Vec::new();
    for i in 0..count {
        let cx = (f64::from(i) + rng.range_f64(0.25, 0.75)) / f64::from(count);
        let cy = rng.range_f64(0.13, 0.3);
        let wide = rng.range_f64(0.2, 0.4);
        let drift = rng.range_f64(0.03, 0.05) / aspect;
        let phase = rng.unit();
        for half in [0.0, 0.5] {
            bank(&mut rng, wide, |x, y, glyph, level| {
                out.push(Drop {
                    phase: phase + half,
                    fall: drift,
                    ..drop(cx + x / aspect, cy + y, glyph, level)
                });
            });
        }
    }
    out
}

/// A storm a long way off: a dark shelf of cloud low in the sky, its rain
/// slanting to the ground, lightning once a loop. `cycles` tells the parts
/// apart: 0 cloud, 1 rain, 2 lightning.
fn distant_storm(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "distant_storm");
    let cx = rng.range_f64(0.66, 0.8);
    let base = HORIZON - rng.range_f64(0.2, 0.24);
    // (Narrower on a tall screen, so clear sky is left beside it.)
    let wide = rng.range_f64(0.46, 0.6) * aspect.clamp(0.7, 1.0);
    let strike = rng.unit();
    let mut out = Vec::new();
    // Two banks, one over the other, the lower one wider.
    for (dx, dy, w) in [(0.03, -0.045, wide * 0.66), (0.0, 0.0, wide)] {
        bank(&mut rng, w, |x, y, glyph, level| {
            out.push(Drop {
                phase: strike,
                sway: 0.004 / aspect,
                ..drop(
                    cx + (x + dx) / aspect,
                    base + y * 0.6 + dy,
                    glyph,
                    level + 1,
                )
            });
        });
    }
    // Rain in a few shafts, thick and thin.
    let shafts: Vec<(f64, f64)> = (0..4)
        .map(|i| {
            let along = (f64::from(i) + rng.range_f64(0.2, 0.8)) / 4.0 - 0.5;
            (along * wide * 0.8, rng.range_f64(0.02, 0.05))
        })
        .collect();
    for _ in 0..170 {
        let &(s, half) = rng.choose(&shafts);
        let x = s + rng.range_f64(-half, half);
        out.push(Drop {
            cycles: 1,
            phase: rng.unit(),
            fall: HORIZON - base + 0.05,
            // Blown across as it falls.
            sway: -0.05 / aspect,
            ..drop(
                cx + x / aspect,
                base + ROW,
                *rng.choose(&[id('/'), id('/'), id('\''), id('.')]),
                rng.range_u32(2, 3),
            )
        });
    }
    // The bolt: down in jags from under the cloud.
    let (mut x, mut y) = (rng.range_f64(-0.3, 0.3) * wide, base + ROW);
    while y < HORIZON + 0.05 {
        let way = rng.range_u32(0, 2);
        for _ in 0..rng.range_u32(2, 4) {
            let (dx, glyph) = [(-COL, '/'), (0.0, '|'), (COL, '\\')][way as usize];
            out.push(Drop {
                cycles: 2,
                phase: strike,
                ..drop(cx + x / aspect, y, glyph_of(glyph), 6)
            });
            x += dx;
            y += ROW;
        }
    }
    out
}

fn glyph_of(c: char) -> u8 {
    match c {
        '/' => id('/'),
        '\\' => id('\\'),
        _ => id('|'),
    }
}

/// The bands of the rainbow, outside in: glyph, level, and whether it is
/// drawn in ink (the others glow in the ember colour).
const BANDS: [(u8, u32, bool); 5] = [
    (id('o'), 5, false),
    (id('*'), 6, false),
    (id(':'), 4, false),
    (id(':'), 4, true),
    (id('.'), 3, true),
];

/// A rainbow standing on the land on the far side from the group. `wraps`
/// is 2 for its ink bands, `phase` how far round the arc a mark is.
fn rainbow(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "rainbow");
    let cx = rng.range_f64(0.6, 0.72);
    let cy = HORIZON + rng.range_f64(0.0, 0.05);
    let radius = rng.range_f64(0.36, 0.44).min(0.44 * aspect);
    let mut out = Vec::new();
    for (b, &(glyph, level, ink)) in BANDS.iter().enumerate() {
        let r = radius - 0.0125 * b as f64;
        let n = (TAU * 0.5 * r / (1.9 * COL)) as i32;
        for i in 0..=n {
            // (Every other band's marks fall between the last one's.)
            let along = (f64::from(i) + 0.5 * (b % 2) as f64) / f64::from(n);
            let a = TAU * 0.5 * along;
            out.push(Drop {
                wraps: if ink { 2 } else { 1 },
                phase: along,
                ..drop(cx - r * cos(a) / aspect, cy - r * sin(a), glyph, level)
            });
        }
    }
    out
}

/// Curtains of light: rays standing on a folding lower edge, brightness
/// running along them. `fall` is how far up its ray a mark is (0..1), `sway`
/// the ray's place along the curtain.
fn aurora(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "aurora");
    let mut out = Vec::new();
    for curtain in 0..2u32 {
        let noise = rng.next_u64();
        let (x0, x1) = if curtain == 0 {
            (rng.range_f64(0.3, 0.42), 1.04)
        } else {
            (-0.04, rng.range_f64(0.4, 0.6))
        };
        let y = [0.27, 0.17][curtain as usize] + rng.range_f64(-0.03, 0.03);
        let rays = ((x1 - x0) * aspect / (2.0 * COL)) as i32;
        for i in 0..rays {
            let along = f64::from(i) / f64::from(rays);
            let fold = fbm1(noise, along * 4.0, 3) - 0.5;
            let bright = smoothstep(0.3, 0.6, fbm1(noise ^ 3, along * 5.0, 2));
            // Thin at both ends of the curtain.
            let ends = (along * 6.0).min((1.0 - along) * 6.0).min(1.0);
            let tall = (0.05 + 0.13 * fbm1(noise ^ 5, along * 26.0, 2)) * (0.5 + 0.5 * bright);
            let marks = (tall / ROW / 1.5) as i32;
            for m in 0..marks {
                let up = f64::from(m) / f64::from(marks.max(1));
                let level = (6.0 * bright * ends * (1.0 - 0.75 * up)).round() as u32;
                if level == 0 {
                    continue;
                }
                let glyph = match up {
                    u if u < 0.12 => id('!'),
                    u if u < 0.5 => id('|'),
                    u if u < 0.8 => id(':'),
                    _ => id('\''),
                };
                out.push(Drop {
                    cycles: 1 + curtain,
                    phase: along,
                    fall: up,
                    ..drop(
                        x0 + (x1 - x0) * along,
                        y + 0.16 * fold - tall * up,
                        glyph,
                        level,
                    )
                });
            }
        }
    }
    out
}

/// Dust devils: a tall one and, where there's room, a small one further off.
/// Each mark goes round its funnel: `sway` is the funnel's width there,
/// `fall` how far up it is (0..1), `cycles` how many turns a loop.
fn dust_devils(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "dust_devil");
    let mut out = Vec::new();
    let all = [
        // (Beside where a desert's sun stands, not across it.)
        (
            rng.range_f64(0.54, 0.62),
            rng.range_f64(0.27, 0.34),
            320,
            0.06,
        ),
        (
            rng.range_f64(0.86, 0.94),
            rng.range_f64(0.08, 0.12),
            70,
            0.0,
        ),
    ];
    let count = if aspect < 1.0 { 1 } else { 2 };
    for &(cx, tall, marks, down) in &all[..count] {
        for i in 0..marks {
            let up = (f64::from(i) + rng.unit()) / f64::from(marks);
            // Thicker at the foot, where it throws up a skirt of dust.
            let skirt = rng.chance(1, 5);
            let up = if skirt { up * 0.08 } else { up };
            let half = if skirt {
                tall * rng.range_f64(0.08, 0.2)
            } else {
                tall * (0.03 + 0.17 * up * up + 0.05 * up)
            };
            out.push(Drop {
                wraps: if tall > 0.15 { 1 } else { 2 },
                sway: half / aspect,
                cycles: rng.range_u32(3, 5) + u32::from(up < 0.4),
                phase: rng.unit(),
                fall: up,
                ..drop(
                    cx,
                    HORIZON + down - tall * up,
                    // Thick at the foot, thin toward the top.
                    if up < 0.45 {
                        *rng.choose(&[id('~'), id('='), id('%'), id(':'), id('o')])
                    } else {
                        *rng.choose(&[id('~'), id('-'), id('.'), id(':'), id('\'')])
                    },
                    rng.range_u32(4, 6),
                )
            });
        }
    }
    out
}

/// A balloon near by, one farther off and one a long way off.
const BALLOONS: [&[&str]; 3] = [
    &[
        "    _.-._    ",
        "  .' | | '.  ",
        " /  |   |  \\ ",
        "|===|===|===|",
        "|===|===|===|",
        " \\  |   |  / ",
        "  '. | | .'  ",
        "    \\_|_/    ",
        "     \\ /     ",
        "     |#|     ",
    ],
    &[
        "  .-.  ", " / | \\ ", "|==|==|", " \\ | / ", "  \\_/  ", "  |#|  ",
    ],
    &[" _ ", "/=\\", "\\_/", " ' "],
];

/// Hot-air balloons hanging in the sky, each bobbing slowly. `wraps` is 2
/// for the basket and the ropes (drawn in ink), `cycles` 1 for the flame.
fn balloons(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "balloons");
    // (Away from the group, the big one highest.)
    let all = [
        (rng.range_f64(0.64, 0.74), rng.range_f64(0.15, 0.2), 0usize),
        (rng.range_f64(0.84, 0.92), rng.range_f64(0.26, 0.34), 1),
        (rng.range_f64(0.48, 0.55), rng.range_f64(0.1, 0.16), 1),
        (rng.range_f64(0.1, 0.24), rng.range_f64(0.18, 0.26), 2),
        (rng.range_f64(0.76, 0.81), rng.range_f64(0.36, 0.4), 2),
    ];
    let count = if aspect < 1.0 { 2 } else { all.len() };
    let mut out = Vec::new();
    for &(cx, cy, size) in &all[..count] {
        let shape = BALLOONS[size];
        let phase = rng.unit();
        let (w, h) = (shape[0].len(), shape.len());
        for (r, line) in shape.iter().enumerate() {
            for (c, ch) in line.chars().enumerate().filter(|c| c.1 != ' ') {
                let x = (c as f64 - (w / 2) as f64) * COL_WIDE;
                let y = (r as f64 - (h / 2) as f64) * ROW;
                let basket = ch == '#' || (r + 2 >= h && size < 2) || ch == '\'' && r + 1 == h;
                out.push(Drop {
                    wraps: if basket { 2 } else { 1 },
                    phase,
                    sway: 0.014 / aspect,
                    ..drop(cx + x / aspect, cy + y, id(ch), [5, 4, 3][size])
                });
            }
        }
        if size == 0 {
            out.push(Drop {
                cycles: 1,
                phase,
                sway: 0.014 / aspect,
                ..drop(cx, cy + 3.0 * ROW, id('*'), 6)
            });
        }
    }
    out
}

/// A column of the usual grid a little wide, so that no two columns of a
/// small picture fall on the same one.
const COL_WIDE: f64 = 0.0056;

/// Shafts of sunlight slanting down from high on the far side. `sway` is the
/// slant (how far across a shaft goes in one screen height), `fall` how far
/// down a mark is, `phase` which shaft it is in; motes (`cycles` 1) drift
/// down theirs.
fn sunbeams(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "sunbeams");
    let count = if aspect < 1.0 { 3 } else { 5u32 };
    let mut out = Vec::new();
    let from = rng.range_f64(0.72, 0.86);
    for i in 0..count {
        let phase = f64::from(i) / f64::from(count);
        let slant = -0.28 - 0.5 * f64::from(i) / f64::from(count) - 0.05 * rng.unit();
        let top = from * aspect - 0.1 * f64::from(i);
        let wide = rng.range_f64(0.016, 0.032);
        let mut r = 0.0;
        while r < HORIZON + 0.06 {
            let half = wide * (0.7 + 2.0 * r);
            for side in [-1.0, 1.0] {
                if rng.chance(5, 6) {
                    let x = top + slant * r + side * half;
                    out.push(Drop {
                        sway: slant / aspect,
                        phase,
                        fall: r,
                        ..drop(x / aspect, r, id('/'), 5)
                    });
                }
            }
            if rng.chance(2, 3) {
                let x = top + slant * r + half * rng.range_f64(-0.8, 0.8);
                out.push(Drop {
                    sway: slant / aspect,
                    cycles: 1,
                    phase,
                    fall: r,
                    ..drop(
                        x / aspect,
                        r,
                        *rng.choose(&[id('.'), id('\''), id('.'), id('*')]),
                        rng.range_u32(3, 5),
                    )
                });
            }
            r += ROW * 1.35;
        }
    }
    out
}

/// Searchlights on the skyline, each sweeping to and fro. `cycles` tells
/// them apart, `glyph` which part of the beam a mark is in (0 and 2 its
/// edges, 1 between them), `fall` how far up the beam it is and `sway` the
/// same in screen widths.
fn searchlights(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "searchlights");
    let count = if aspect < 1.0 { 2 } else { 3u32 };
    let phase = rng.unit();
    let mut out = Vec::new();
    for i in 0..count {
        let x0 = [0.6, 0.9, 0.16][i as usize] + rng.range_f64(-0.03, 0.03);
        let reach = rng.range_f64(0.5, 0.58);
        let mut up = ROW;
        while up < reach {
            for part in 0..3u8 {
                if part == 1 && rng.chance(1, 3) {
                    continue;
                }
                let along = up / reach;
                out.push(Drop {
                    cycles: i,
                    phase,
                    fall: up,
                    sway: up / aspect,
                    ..drop(
                        x0,
                        HORIZON,
                        part,
                        if along < 0.45 { 5 } else { 4 } - u32::from(part == 1),
                    )
                });
            }
            up += ROW * 1.3;
        }
    }
    out
}

/// Fits the drops to a scene: its `horizon`, whether the focal group is on
/// the left, and where the sky ends at a place across it (the land, or a
/// tower in front of it), all normalised.
pub(crate) fn settle(
    kind: WeatherKind,
    drops: &mut Vec<Drop>,
    horizon: f64,
    group_left: bool,
    sky_end: impl Fn(f64) -> f64,
) {
    use WeatherKind as K;
    if !matches!(
        kind,
        K::Clouds
            | K::DistantStorm
            | K::Rainbow
            | K::Aurora
            | K::DustDevil
            | K::Balloons
            | K::Sunbeams
            | K::Searchlights
            | K::Starlings
    ) {
        return;
    }
    let down = match kind {
        K::DistantStorm | K::Rainbow | K::DustDevil => horizon - HORIZON,
        _ => 0.0,
    };
    for d in drops.iter_mut() {
        d.y0 += down;
        if !group_left && !matches!(kind, K::Clouds) {
            d.x0 = 1.0 - d.x0;
            if matches!(kind, K::DistantStorm | K::Sunbeams) {
                d.sway = -d.sway;
                d.glyph = match d.glyph {
                    g if g == id('/') => id('\\'),
                    g if g == id('\\') => id('/'),
                    g => g,
                };
            }
        }
    }
    match kind {
        // (On the land, in front of it.)
        K::DustDevil | K::Starlings => return,
        // (Each on whatever stands highest where it is.)
        K::Searchlights => {
            for d in drops.iter_mut() {
                d.y0 = sky_end(d.x0).min(horizon + 0.05) - 0.5 * ROW;
            }
            return;
        }
        _ => {}
    }
    drops.retain(|d| {
        // Rain is cut as it falls, where the land is under it.
        let y = if kind == K::DistantStorm && d.cycles == 1 {
            d.y0
        } else {
            d.y0 + 0.5 * ROW
        };
        // (Clouds drift on, so what is beside them counts as well.)
        let on = match kind {
            K::Sunbeams => 0.0,
            _ => d.fall.min(0.05) * 0.5,
        };
        y < sky_end(d.x0) && y < sky_end(d.x0 + on)
    });
    if kind == K::DistantStorm {
        for d in drops.iter_mut().filter(|d| d.cycles == 1) {
            let end = sky_end(d.x0 + d.sway).min(sky_end(d.x0));
            d.fall = d.fall.min(end - ROW - d.y0).max(0.0);
        }
    }
}

/// Whether a mark is drawn in ink (the rest glow in the ember colour).
pub(crate) fn ink(kind: WeatherKind, d: &Drop) -> Option<bool> {
    match kind {
        WeatherKind::Rainbow => Some(d.wraps == 2),
        WeatherKind::DistantStorm => Some(d.cycles != 2),
        WeatherKind::Balloons => Some(d.wraps == 2),
        _ => None,
    }
}

/// Where a mark is at `t`: `None` for other kinds, `Some(None)` while it
/// isn't showing.
#[allow(clippy::option_option)]
pub(crate) fn state(kind: WeatherKind, d: &Drop, t_ms: u64) -> Option<Option<(f64, f64, u8, u8)>> {
    let u = (t_ms % LOOP_MS) as f64 / LOOP_MS as f64;
    let (x, y, glyph, level) = match kind {
        WeatherKind::Clouds => {
            let p = frac(u + d.phase);
            let fade = (p / 0.35).min((1.0 - p) / 0.35).min(1.0);
            let level = f64::from(d.level) * fade;
            (d.x0 + d.fall * (p - 0.5), d.y0, d.glyph, level)
        }
        WeatherKind::DistantStorm => {
            let since = frac(u + d.phase);
            match d.cycles {
                // Cloud, lit from inside as the lightning goes.
                0 => {
                    let lit = if since < 0.08 {
                        2.0 * (1.0 - since / 0.08)
                    } else {
                        0.0
                    };
                    let x = d.x0 + d.sway * sin(TAU * u);
                    (x, d.y0, d.glyph, f64::from(d.level) + lit)
                }
                1 => {
                    let p = frac(3.0 * u + d.phase);
                    let fade = ((1.0 - p) / 0.3).min(1.0);
                    let level = f64::from(d.level) * fade;
                    (d.x0 + d.sway * p, d.y0 + d.fall * p, d.glyph, level)
                }
                _ => {
                    let glow = if since < 0.08 {
                        1.0 - 0.7 * since / 0.08
                    } else {
                        0.0
                    };
                    (d.x0, d.y0, d.glyph, f64::from(d.level) * glow)
                }
            }
        }
        WeatherKind::Rainbow => {
            // Gone at its feet, and a shimmer running slowly round it.
            let feet = smoothstep(0.02, 0.2, d.phase.min(1.0 - d.phase));
            let shimmer = 0.78 + 0.22 * sin(TAU * (3.0 * d.phase - u));
            (d.x0, d.y0, d.glyph, f64::from(d.level) * feet * shimmer)
        }
        WeatherKind::Aurora => {
            let way = if d.cycles == 1 { 1.0 } else { -1.0 };
            // The folds sway, the lower edge with them, and light runs along.
            let fold = sin(TAU * (2.0 * d.phase + way * u));
            let run = 0.68 + 0.32 * sin(TAU * (3.0 * d.phase - way * u + 0.2 * d.fall));
            let x = d.x0 + 0.005 * sin(TAU * (1.5 * d.phase + u));
            (x, d.y0 + 0.012 * fold, d.glyph, f64::from(d.level) * run)
        }
        WeatherKind::DustDevil => {
            let turn = TAU * (f64::from(d.cycles) * u + d.phase);
            // The whole of it wanders, its top trailing behind its foot.
            let wander = 0.012 * sin(TAU * (u - 0.18 * d.fall))
                + 0.006 * sin(TAU * (2.0 * u - 0.5 * d.fall));
            let front = 0.72 + 0.28 * cos(turn);
            let thin = if d.wraps == 2 { 0.75 } else { 1.0 };
            let level = f64::from(d.level) * front * thin * (1.0 - 0.45 * d.fall);
            (d.x0 + wander + d.sway * sin(turn), d.y0, d.glyph, level)
        }
        WeatherKind::Balloons => {
            let x = d.x0 + d.sway * sin(TAU * (u + d.phase));
            let y = d.y0 + 0.007 * sin(TAU * (u + d.phase + 0.3));
            // A burst of flame now and then.
            let burn = sin(TAU * (2.0 * u + d.phase)) > 0.3;
            let level = if d.cycles == 0 || burn {
                f64::from(d.level)
            } else {
                0.0
            };
            (x, y, d.glyph, level)
        }
        WeatherKind::Sunbeams => {
            // Each shaft brightens and fades as clouds go by above.
            let glow = 0.62 + 0.38 * sin(TAU * (u + 2.0 * d.phase));
            if d.cycles == 1 {
                let sink = 0.05 * u;
                let fade = (u / 0.2).min((1.0 - u) / 0.2).min(1.0);
                let x = d.x0 + d.sway * sink;
                (x, d.y0 + sink, d.glyph, f64::from(d.level) * glow * fade)
            } else {
                let glyph = if d.sway > 0.0 { id('\\') } else { d.glyph };
                let thin = 1.0 - 0.6 * d.fall;
                (d.x0, d.y0, glyph, f64::from(d.level) * glow * thin)
            }
        }
        WeatherKind::Searchlights => {
            const SWEEPS: [(f64, f64, f64); 3] =
                [(0.25, 0.4, 0.0), (-0.35, 0.34, 0.4), (0.3, 0.3, 0.7)];
            let (middle, wide, lag) = SWEEPS[(d.cycles % 3) as usize];
            let part = f64::from(d.glyph) - 1.0;
            let a = middle + wide * sin(TAU * (u + d.phase + lag)) + 0.045 * part;
            let glyph = match a {
                _ if d.glyph == 1 => id('.'),
                a if a > 0.24 => id('/'),
                a if a < -0.24 => id('\\'),
                _ => id('|'),
            };
            let thin = 1.0 - 0.9 * d.fall;
            (
                d.x0 + d.sway * sin(a),
                d.y0 - d.fall * cos(a),
                glyph,
                f64::from(d.level) * thin,
            )
        }
        _ => return None,
    };
    let level = level.round();
    let shown = level >= 1.0 && (0.0..1.0).contains(&x) && y >= 0.0;
    Some(shown.then_some((x, y, glyph, level.min(6.0) as u8)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPED: [WeatherKind; 8] = [
        WeatherKind::Clouds,
        WeatherKind::DistantStorm,
        WeatherKind::Rainbow,
        WeatherKind::Aurora,
        WeatherKind::DustDevil,
        WeatherKind::Balloons,
        WeatherKind::Sunbeams,
        WeatherKind::Searchlights,
    ];

    #[test]
    fn they_always_show_and_never_flood_the_screen() {
        for kind in SHAPED {
            for (seed, aspect) in [(1, 16.0 / 9.0), (2, 9.0 / 16.0), (3, 32.0 / 9.0)] {
                let drops = set(kind, seed, aspect).expect("a shaped kind");
                let cap = (620.0 * aspect.max(1.0)) as usize;
                assert!(drops.len() < cap, "{kind:?} {aspect:.2}: {}", drops.len());
                for t in (0..LOOP_MS).step_by(500) {
                    let shown = drops
                        .iter()
                        .filter(|d| state(kind, d, t).unwrap().is_some());
                    let n = shown.count();
                    assert!(n > 10, "{kind:?} {aspect:.2} at {t}: {n} marks");
                }
            }
        }
    }

    #[test]
    fn they_settle_into_the_sky_on_the_far_side() {
        for kind in SHAPED {
            for left in [true, false] {
                let mut drops = set(kind, 5, 16.0 / 9.0).unwrap();
                // Land from half way down, and a tower up to the top.
                let tower = |x: f64| (0.7..0.72).contains(&x);
                settle(kind, &mut drops, 0.55, left, |x| {
                    if tower(x) { 0.0 } else { 0.5 }
                });
                assert!(!drops.is_empty(), "{kind:?}");
                if kind == WeatherKind::DustDevil {
                    assert!(drops.iter().all(|d| (d.x0 > 0.45) == left));
                    continue;
                }
                for d in &drops {
                    assert!(!tower(d.x0) && d.y0 < 0.5, "{kind:?} {d:?}");
                }
                if kind == WeatherKind::DistantStorm {
                    let mid = drops.iter().map(|d| d.x0).sum::<f64>() / drops.len() as f64;
                    assert_eq!(mid > 0.5, left);
                    for t in (0..LOOP_MS).step_by(200) {
                        for d in &drops {
                            if let Some((_, y, _, _)) = state(kind, d, t).unwrap() {
                                assert!(y < 0.5, "rain behind the land: {y}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_storm_flashes_once_a_loop() {
        let drops = set(WeatherKind::DistantStorm, 4, 16.0 / 9.0).unwrap();
        let bolt: Vec<_> = drops.iter().filter(|d| d.cycles == 2).collect();
        assert!(bolt.len() > 8);
        let lit = |t| {
            state(WeatherKind::DistantStorm, bolt[0], t)
                .unwrap()
                .is_some()
        };
        let frames: Vec<bool> = (0..LOOP_MS).step_by(50).map(lit).collect();
        let starts = (0..frames.len())
            .filter(|&i| frames[i] && !frames[(i + frames.len() - 1) % frames.len()])
            .count();
        assert_eq!(starts, 1, "one flash a loop");
        assert!(
            frames.iter().filter(|l| **l).count() < 15,
            "and a short one"
        );
    }
}
