//! Weather on wings: geese in a V, a murmuration of starlings, bees about
//! the flowers with their paths dotted behind them, and moths out after
//! dark. `local_weather` hands these kinds over.
//!
//! Every motion is periodic in [`LOOP_MS`].

use crate::glyphs::id;
use crate::math::{TAU, sin};
use crate::particles::{Drop, LOOP_MS, WeatherKind};
use crate::rng::Rng;

/// A row and a column of the usual grid, in screen heights.
const ROW: f64 = 1.0 / 108.0;
const COL: f64 = 0.0056;

fn frac(x: f64) -> f64 {
    x - x.floor()
}

fn cos(x: f64) -> f64 {
    sin(x + TAU / 4.0)
}

pub(crate) fn set(kind: WeatherKind, seed: u64, aspect: f64) -> Option<Vec<Drop>> {
    Some(match kind {
        WeatherKind::Geese => geese(seed, aspect),
        WeatherKind::Starlings => starlings(seed, aspect),
        WeatherKind::Bees => bees(seed, aspect),
        WeatherKind::Moths => moths(seed, aspect),
        _ => return None,
    })
}

/// Two flocks half a loop apart, each a V flying point first. A goose is
/// three marks (`cycles`: a wing, its body, the other wing); `sway` is its
/// place down the V, so the wingbeats run along it.
fn geese(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "geese");
    let mut out = Vec::new();
    let phase = rng.unit();
    let right = rng.chance(1, 2);
    let way = if right { 1.0 } else { -1.0 };
    for half in [0.0, 0.5] {
        let x = if right {
            rng.range_f64(0.25, 0.5)
        } else {
            rng.range_f64(0.5, 0.75)
        };
        let y = rng.range_f64(0.14, 0.24);
        let arms = (rng.range_u32(3, 5), rng.range_u32(3, 5));
        let mut goose = |k: u32, side: f64| {
            let back = f64::from(k);
            let (gx, gy) = (
                x - way * back * 5.0 * COL / aspect,
                y + side * back * 1.5 * ROW,
            );
            for part in 0..3u32 {
                out.push(Drop {
                    x0: gx + (f64::from(part) - 1.0) * COL / aspect,
                    y0: gy,
                    wraps: 1,
                    sway: back * 0.09,
                    cycles: part,
                    phase: phase + half,
                    glyph: id('v'),
                    level: 5,
                    fall: way * 0.24,
                });
            }
        };
        goose(0, 0.0);
        for k in 1..=arms.0 {
            goose(k, -1.0);
        }
        for k in 1..=arms.1 {
            goose(k, 1.0);
        }
    }
    out
}

/// One great flock turning in on itself. `sway` is how far out in it a bird
/// flies, `phase` where round it, `fall` a screen height in screen widths.
fn starlings(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "starlings");
    let count = (230.0 * aspect.clamp(0.7, 1.4)) as u32;
    let (x0, y0) = (rng.range_f64(0.6, 0.7), rng.range_f64(0.22, 0.28));
    (0..count)
        .map(|_| Drop {
            x0,
            y0,
            wraps: 1,
            sway: rng.unit().sqrt() * rng.range_f64(0.75, 1.0),
            cycles: rng.range_u32(0, 99),
            phase: rng.unit(),
            glyph: *rng.choose(&[id('.'), id('\''), id(','), id('v'), id('.')]),
            level: rng.range_u32(4, 6) as u8,
            fall: 1.0 / aspect,
        })
        .collect()
}

/// Bees low over the flowers. Each is a body, a flicker of wings and the
/// dots of the way it came (`cycles` 2 and up).
fn bees(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "bees");
    let count = (6.0 * aspect).round().max(3.0) as u32;
    let mut out = Vec::new();
    for _ in 0..count {
        let (x0, y0) = (rng.range_f64(0.04, 0.96), rng.range_f64(0.56, 0.9));
        let phase = rng.unit();
        let reach = rng.range_f64(0.05, 0.09);
        for part in 0..8u32 {
            out.push(Drop {
                x0,
                y0,
                wraps: 1,
                sway: reach / aspect,
                cycles: part,
                phase,
                glyph: id('.'),
                level: if part < 2 { 6 } else { 4 },
                fall: reach,
            });
        }
    }
    out
}

/// Moths fluttering about after dark, two wings each (`cycles`).
fn moths(seed: u64, aspect: f64) -> Vec<Drop> {
    let mut rng = Rng::stream(seed, "moths");
    let count = (9.0 * aspect).round().max(5.0) as u32;
    let mut out = Vec::new();
    for _ in 0..count {
        let (x0, y0) = (rng.range_f64(0.03, 0.97), rng.range_f64(0.3, 0.84));
        let phase = rng.unit();
        let reach = rng.range_f64(0.02, 0.05);
        let level = rng.range_u32(4, 6) as u8;
        for part in 0..2u32 {
            out.push(Drop {
                x0: x0 + f64::from(part) * COL / aspect,
                y0,
                wraps: 1,
                sway: reach / aspect,
                cycles: part,
                phase,
                glyph: id('x'),
                level,
                fall: reach,
            });
        }
    }
    out
}

/// Where a mark is at `t`: `None` for other kinds, `Some(None)` while it
/// isn't showing.
#[allow(clippy::option_option)]
pub(crate) fn state(kind: WeatherKind, d: &Drop, t_ms: u64) -> Option<Option<(f64, f64, u8, u8)>> {
    let u = (t_ms % LOOP_MS) as f64 / LOOP_MS as f64;
    let (x, y, glyph, level) = match kind {
        WeatherKind::Geese => {
            let p = frac(u + d.phase);
            let fade = (p / 0.2).min((1.0 - p) / 0.2).min(1.0);
            let beat = sin(TAU * (5.0 * u + d.phase - d.sway));
            const WINGS: [[char; 3]; 3] = [['\\', 'v', '/'], ['-', 'v', '-'], ['/', '^', '\\']];
            let pose = WINGS[if beat > 0.35 {
                0
            } else if beat > -0.5 {
                1
            } else {
                2
            }];
            let glyph = match pose[d.cycles.min(2) as usize] {
                '\\' => id('\\'),
                '/' => id('/'),
                '^' => id('^'),
                'v' => id('v'),
                _ => id('-'),
            };
            let y = d.y0 + 0.006 * sin(TAU * (u + d.phase + 0.5 * d.sway));
            (
                d.x0 + d.fall * (p - 0.5),
                y,
                glyph,
                f64::from(d.level) * fade,
            )
        }
        WeatherKind::Starlings => {
            // The flock turns once a loop, draws out long and bunches up
            // again, and a wave runs through it.
            let turn = TAU * (d.phase + u);
            let (ox, oy) = (d.sway * cos(turn), d.sway * sin(turn));
            let long = 0.24 + 0.07 * sin(TAU * (u + 0.15));
            let high = 0.075 + 0.03 * sin(TAU * (2.0 * u + 0.4));
            let (px, py) = (
                ox * long,
                oy * high + 0.055 * sin(TAU * (0.45 * ox + u)) * (0.4 + 0.6 * ox.abs()),
            );
            let lean = 0.35 * sin(TAU * u);
            let (c, s) = (cos(lean), sin(lean));
            let own = f64::from(d.cycles) / 100.0;
            let jitter = 0.006 * sin(TAU * (3.0 * u + own));
            let x = d.x0 + (px * c - py * s + 0.1 * sin(TAU * u) + jitter) * d.fall;
            let y = d.y0 + px * s + py + 0.03 * sin(TAU * (2.0 * u)) + 0.5 * jitter;
            // (Darker where they turn their wings together.)
            let flash = 0.7 + 0.3 * sin(TAU * (0.6 * ox - 2.0 * u));
            (x, y, d.glyph, f64::from(d.level) * flash)
        }
        WeatherKind::Bees => {
            // Where it was a moment ago, for the dots behind it.
            let lag = f64::from(d.cycles.saturating_sub(1)) * 0.026;
            let t = TAU * (u - lag + d.phase);
            let x = d.x0 + d.sway * (sin(t) + 0.25 * sin(3.0 * t));
            let y = d.y0 + 0.5 * d.fall * sin(2.0 * t) + 0.12 * d.fall * sin(5.0 * t);
            let flick = ((u * 90.0 + d.phase * 7.0) as u32).is_multiple_of(2);
            let (glyph, dy, level) = match d.cycles {
                0 => (id('%'), 0.0, 6.0),
                1 => (if flick { id('^') } else { id('-') }, -ROW, 5.0),
                k => (id('.'), 0.0, 6.0 - 0.5 * f64::from(k)),
            };
            (x, y + dy, glyph, level)
        }
        WeatherKind::Moths => {
            let t = TAU * (u + d.phase);
            let x = d.x0 + d.sway * (sin(t) + 0.5 * sin(4.0 * t) + 0.2 * sin(11.0 * t));
            let y = d.y0 + d.fall * (0.7 * sin(2.0 * t) + 0.4 * sin(7.0 * t));
            let open = ((u * 54.0 + d.phase * 9.0) as u32).is_multiple_of(2);
            let glyph = match (open, d.cycles) {
                (true, 0) => id('\\'),
                (true, _) => id('/'),
                (false, 0) => id('|'),
                (false, _) => return Some(None),
            };
            let glow = 0.75 + 0.25 * sin(3.0 * t);
            (x, y, glyph, f64::from(d.level) * glow)
        }
        _ => return None,
    };
    let level = level.round();
    let shown = level >= 1.0 && (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y);
    Some(shown.then_some((x, y, glyph, level.min(6.0) as u8)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINGED: [WeatherKind; 4] = [
        WeatherKind::Geese,
        WeatherKind::Starlings,
        WeatherKind::Bees,
        WeatherKind::Moths,
    ];

    #[test]
    fn they_are_always_about_and_loop() {
        for kind in WINGED {
            for (seed, aspect) in [(1, 16.0 / 9.0), (2, 9.0 / 16.0), (3, 32.0 / 9.0)] {
                let drops = set(kind, seed, aspect).expect("a winged kind");
                assert!(drops.len() < 420, "{kind:?} {aspect:.2}: {}", drops.len());
                for t in (0..LOOP_MS).step_by(250) {
                    let at = |t| {
                        drops
                            .iter()
                            .filter_map(|d| state(kind, d, t).unwrap())
                            .collect::<Vec<_>>()
                    };
                    let now = at(t);
                    assert!(now.len() >= 5, "{kind:?} {aspect:.2} at {t}: {}", now.len());
                    assert_eq!(now, at(t + LOOP_MS), "{kind:?} doesn't loop at {t}");
                }
            }
        }
    }

    #[test]
    fn nothing_jumps_from_one_frame_to_the_next() {
        for kind in WINGED {
            let drops = set(kind, 9, 16.0 / 9.0).unwrap();
            for d in &drops {
                for t in (0..LOOP_MS).step_by(50) {
                    let (a, b) = (state(kind, d, t).unwrap(), state(kind, d, t + 50).unwrap());
                    if let (Some(a), Some(b)) = (a, b) {
                        // (Two rows or so at most: the bees' wings are a row
                        // over them.)
                        let far = (a.0 - b.0).abs().max((a.1 - b.1).abs());
                        assert!(far < 0.022, "{kind:?} at {t}: {far}");
                    }
                }
            }
        }
    }
}
