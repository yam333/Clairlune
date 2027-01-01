//! Salt flats: a white plain cracked into polygons out to low, far hills, a
//! big sun or moon on the horizon and its light lying on the thin water. The
//! focal group stands on a bank of salt.

use super::layers::{self, Layer, put};
use super::{Ctx, details, shade_u8};
use crate::glyphs::{self, EMPTY, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.085,
    amp: 0.035,
    freq: 1.5,
    ridged: true,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.5,
    shade: 0.3,
    outline: Some(0.45),
    snow: None,
    label: "salt_hills",
};

/// Where the salt starts, above the horizon (the platform line).
pub(crate) const FLAT: f64 = 0.055;

/// The polygon a point of the plain belongs to: the nearest of a jittered
/// lattice of centres, by its lattice cell. Distances shrink toward the
/// horizon as they do on flat ground.
fn polygon(seed: u64, across: f64, below: f64) -> (i64, i64) {
    let (x, z) = (across * 1.5 / below, 1.15 / below);
    let (ix, iz) = (x.floor() as i64, z.floor() as i64);
    let mut best = (f64::INFINITY, (0, 0));
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (cx, cz) = (ix + dx, iz + dz);
            let k = hash3(seed, cx, cz);
            let px = cx as f64 + 0.15 + 0.7 * unit_from_hash(k);
            let pz = cz as f64 + 0.15 + 0.7 * unit_from_hash(hash3(k, 1, 2));
            let d = (px - x) * (px - x) + (pz - z) * (pz - z);
            if d < best.0 {
                best = (d, (cx, cz));
            }
        }
    }
    best.1
}

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let seed = hash_label(ctx.terrain, "salt_flats");
    let disc = details::desert_sky(ctx, cells);
    let mut sky = layers::paint(ctx, cells, &[HILLS]);
    if let Some(d) = disc {
        d.shelter(ctx, &mut sky);
    }
    let top = ctx.horizon - FLAT;
    let first = layers::row_at(ctx, top).max(1);
    // What the wet salt mirrors: the hills alone, which are the same at every
    // time of day, and the light's path under the sun or moon.
    let mut above = vec![Cell::default(); cells.len()];
    layers::paint(ctx, &mut above, &[HILLS]);
    let (sun, r) = details::desert_sun(ctx);
    let (sun, reach) = (co.col_of(sun) as f64, r / f64::from(co.g.cell_w));
    let below = |row: i64| co.ny(row.max(0) as u32) - top + 0.004;
    let path = |col: i64, depth: i64| {
        let t = depth as f64 / f64::from(ctx.rows);
        let edge = ((col as f64 - sun) / (reach * (0.55 + 1.4 * t))).abs();
        0.5 * (1.0 - edge * edge).max(0.0) * (1.0 - 1.6 * t).max(0.15)
    };
    for row in first..i64::from(ctx.rows) {
        let depth = row - first;
        let d = below(row);
        for col in 0..i64::from(ctx.cols) {
            let idx = ctx.idx(col as u32, row as u32);
            cells[idx] = Cell::default();
            if depth == 0 {
                put(ctx, cells, col, row, id('_'), 0.5);
                continue;
            }
            let across = (co.nx(col as u32) - 0.5) * ctx.aspect;
            let step = 1.0 / f64::from(ctx.cols) * ctx.aspect;
            // Cracks where one polygon meets the next, once they are big
            // enough to tell apart.
            if d > 0.05 {
                let here = polygon(seed, across, d);
                let right = polygon(seed, across + step, d);
                let under = polygon(seed, across, below(row + 1));
                let glyph = if here != right {
                    let corner = polygon(seed, across + step, below(row + 1));
                    if under == right {
                        id('/')
                    } else if corner == here {
                        id('\\')
                    } else {
                        id('|')
                    }
                } else if here != under {
                    id('_')
                } else {
                    EMPTY
                };
                if glyph != EMPTY {
                    let near = ((d - 0.05) / 0.3).min(1.0);
                    put(ctx, cells, col, row, glyph, 0.38 + 0.3 * near);
                    continue;
                }
            }
            // The sky lying on the wet salt, broken up, fading toward us.
            let k = hash3(seed ^ 0x3E7, col, row);
            let u = unit_from_hash(k);
            let fade = (1.0 - depth as f64 / (0.34 * f64::from(ctx.rows))).max(0.0);
            let src = first - 1 - depth;
            let mirrored = if src >= 0 {
                above[ctx.idx(col as u32, src as u32)]
            } else {
                Cell::default()
            };
            if mirrored.glyph != EMPTY && u < 0.25 + 0.55 * fade {
                cells[idx] = Cell {
                    glyph: if u < 0.3 { id('-') } else { mirrored.glyph },
                    shade: shade_u8(f64::from(mirrored.shade) / 255.0 * (0.25 + 0.5 * fade)),
                };
            } else if u < path(col, depth) {
                let glyph = if k & 1 == 0 { id('-') } else { id('=') };
                put(ctx, cells, col, row, glyph, 0.34 + 0.2 * fade);
            } else if u > 0.985 {
                put(ctx, cells, col, row, id('.'), 0.3);
            }
        }
    }
    sky
}
