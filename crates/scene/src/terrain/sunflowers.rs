//! Sunflowers: a field of them in rows, tiny on the far rise and as tall as
//! you up close, low hills and a farmhouse behind. The focal group stands on
//! a grassy bank in a gap between the rows.

use super::layers::{self, Layer, put};
use super::{Ctx, details};
use crate::glyphs::{self, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};

const GRASS: [u8; 4] = [id('.'), id(','), id('\''), id('"')];

const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.12,
    amp: 0.045,
    freq: 1.2,
    ridged: false,
    plateau: None,
    fill: (24.0, 18.0),
    threshold: 0.5,
    shade: 0.26,
    outline: Some(0.42),
    snow: None,
    label: "sunflower_hills",
};
const FIELD: Layer = Layer {
    family: &GRASS,
    hatch: None,
    base: -0.035,
    amp: 0.018,
    freq: 1.0,
    ridged: false,
    plateau: None,
    fill: (20.0, 30.0),
    threshold: 0.56,
    shade: 0.34,
    outline: Some(0.45),
    snow: None,
    label: "sunflower_field",
};

const FARM: &[&str] = &["      _    ", " ____| |__ ", "/_______/_\\", "|# #_ #|# |"];
const TREE: &[&str] = &[" &&& ", "&%%%&", " &%& ", "  |  "];

/// The flowers, far to near.
const SMALL: &[&str] = &["'o'", " | "];
const MIDDLE: &[&str] = &[" ,*, ", "*-@-*", " '*' ", " \\|  ", "  |/ "];
const BIG: &[&str] = &[
    "  \\.|./  ",
    " \\.ooo./ ",
    "--o@@@o--",
    " /'ooo'\\ ",
    "  /'|'\\  ",
    "  _ |    ",
    "  \\\\| _  ",
    "    |//  ",
    "    |    ",
];

pub(crate) fn background(ctx: &Ctx, cells: &mut [Cell]) -> Vec<f64> {
    let co = &ctx.co;
    let rows = i64::from(ctx.rows);
    let seed = hash_label(ctx.terrain, "sunflowers");
    let pick = |i: i64, j: i64| unit_from_hash(hash3(seed, i, j));
    let mut sky = layers::paint(ctx, cells, &[HILLS, FIELD]);

    // The farm on the rise, on the far side from the group, a tree beside it.
    let side = if ctx.group_cx < co.w * 0.5 { 1.0 } else { -1.0 };
    let farm_nx = 0.5 + side * (0.2 + 0.18 * pick(1, 0));
    let farm = co.col_of(farm_nx * co.w);
    let ground = layers::row_at(ctx, FIELD.top(ctx, farm_nx));
    for (shape, c, shade) in [(FARM, farm, 0.56), (TREE, farm + 9, 0.46)] {
        layers::stamp(ctx, cells, shape, c, ground, shade);
        let half = details::width(shape) / 2;
        let top = ground - shape.len() as i64 + 1;
        details::shelter(ctx, &mut sky, c - half, c + half, top);
    }

    // The rows of flowers, back to front, each row further from the last and
    // its flowers bigger and wider apart.
    let scale = ctx.row_scale();
    let mut y = (ground + 2) as f64;
    let mut line = 0i64;
    while y < rows as f64 + 10.0 * scale.max(0.6) {
        line += 1;
        let near = (y - ground as f64) / (rows - ground) as f64;
        let (shape, apart, gap): (&[&str], i64, f64) = if near < 0.16 {
            (&["*"], 3, 1.0)
        } else if near < 0.45 {
            (SMALL, 5, 2.0)
        } else if near < 0.8 {
            (MIDDLE, 9, 4.0)
        } else {
            (BIG, 15, 8.0)
        };
        let half = details::width(shape) / 2;
        let mut c = -(pick(line, 1) * apart as f64) as i64;
        while c < i64::from(ctx.cols) + half {
            let k = hash3(seed, line * 977 + c, 7);
            let at = c + (k % 3) as i64 - 1;
            let row = y as i64 + ((k >> 8) % 2) as i64;
            c += apart;
            if !details::clear_of_group(ctx, at, half + 4) && near > 0.16 {
                continue;
            }
            if near < 0.16 {
                put(ctx, cells, at, row, id('*'), 0.5 + 0.2 * unit_from_hash(k));
            } else {
                let shade = (0.5 + 0.55 * near).min(0.95);
                details::stamp_solid(ctx, cells, shape, at, row, shade);
            }
        }
        y += gap.max(1.0);
    }
    sky
}
