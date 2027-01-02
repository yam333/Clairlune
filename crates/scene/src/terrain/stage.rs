//! A stage to put a landscape together on: land and water, and parts to
//! build what stands there from (towers, domes, trees, houses, ropes).
//! Columns and rows are the grid's. Sizes are given in rows of the usual
//! grid and follow the screen. Everything is placed from the seed, clear of
//! the focal group.

use super::layers::{self, Layer};
use super::{Ctx, details, lamps_lit};
use crate::glyphs::{self, EMPTY, GLYPHS, id};
use crate::graph::Cell;
use crate::hash::{hash_label, hash3, unit_from_hash};
use crate::math::{clamp01, smoothstep};
use crate::noise::{fbm1, fbm2};

/// Hills far off.
pub(crate) const HILLS: Layer = Layer {
    family: &glyphs::DISTANT,
    hatch: None,
    base: -0.07,
    amp: 0.05,
    freq: 1.5,
    ridged: false,
    plateau: None,
    fill: (22.0, 30.0),
    threshold: 0.52,
    shade: 0.28,
    outline: Some(0.44),
    snow: None,
    label: "set_hills",
};
/// Peaks far off.
pub(crate) const PEAKS: Layer = Layer {
    hatch: Some((&glyphs::FAR_LEFT, &glyphs::FAR_RIGHT)),
    base: -0.16,
    amp: 0.11,
    freq: 1.7,
    ridged: true,
    fill: (26.0, 20.0),
    label: "set_peaks",
    ..HILLS
};
/// The same under snow.
pub(crate) const WHITE_PEAKS: Layer = Layer {
    snow: Some(layers::Snow {
        line: 0.1,
        rows: 9.0,
        glyphs: &[EMPTY, id('.'), EMPTY, EMPTY, id('\''), EMPTY],
        shade: 0.4,
    }),
    label: "set_white_peaks",
    ..PEAKS
};
/// Woods far off.
pub(crate) const WOODS: Layer = Layer {
    family: &glyphs::FOLIAGE,
    base: -0.045,
    amp: 0.03,
    freq: 3.4,
    fill: (40.0, 44.0),
    threshold: 0.4,
    shade: 0.34,
    label: "set_woods",
    ..HILLS
};
/// The ground everything stands on, from just over the horizon down.
pub(crate) const GRASS: Layer = Layer {
    family: &glyphs::EARTH,
    base: -0.005,
    amp: 0.012,
    freq: 1.2,
    fill: (30.0, 40.0),
    threshold: 0.66,
    shade: 0.44,
    outline: Some(0.5),
    label: "set_ground",
    ..HILLS
};
pub(crate) const SAND: Layer = Layer {
    family: &glyphs::SAND,
    fill: (9.0, 46.0),
    threshold: 0.6,
    ..GRASS
};
pub(crate) const SNOW: Layer = Layer {
    family: &glyphs::SNOW,
    fill: (14.0, 30.0),
    threshold: 0.64,
    ..GRASS
};
pub(crate) const ROCK: Layer = Layer {
    family: &glyphs::RIDGE,
    fill: (16.0, 34.0),
    threshold: 0.62,
    ..GRASS
};

/// A cell of a part: a glyph (a space is dark) and its shade.
pub(crate) type Mark = (char, f64);
pub(crate) const DARK: Mark = (' ', 0.0);

pub(crate) struct Stage<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
    pub cells: &'a mut [Cell],
    sky: Vec<f64>,
    air: Option<Vec<f64>>,
    pub seed: u64,
    /// 1 when the open side (away from the group) is the right one, else -1.
    pub side: f64,
    pub cols: i64,
    pub rows: i64,
    /// The row the group stands on.
    pub ground: i64,
    /// Columns as wide as a row is tall.
    pub wide: f64,
    /// A tall screen, and a grid big enough for the finer parts.
    pub tall: bool,
    pub big: bool,
    /// Lamps and windows are on.
    pub lit: bool,
    /// While this is set, all that is drawn hangs lit in the sky.
    pub aloft: bool,
    /// What sizes are drawn at: less while a thing is fitted beside the group.
    pub zoom: f64,
    /// What stands on the ground: nothing is strewn over it.
    kept: Vec<[i64; 4]>,
}

impl<'a, 'b> Stage<'a, 'b> {
    pub fn new(ctx: &'a Ctx<'b>, cells: &'a mut [Cell], label: &str) -> Self {
        let g = &ctx.co.g;
        Stage {
            sky: vec![f64::INFINITY; ctx.cols as usize],
            air: None,
            seed: hash_label(ctx.terrain, label),
            side: if ctx.group_cx < ctx.co.w * 0.5 {
                1.0
            } else {
                -1.0
            },
            cols: i64::from(ctx.cols),
            rows: i64::from(ctx.rows),
            ground: i64::from(ctx.platform_row),
            wide: f64::from(g.cell_h) / f64::from(g.cell_w),
            tall: ctx.aspect < 1.0,
            big: ctx.row_scale() > 0.6,
            lit: lamps_lit(ctx.tod),
            aloft: false,
            zoom: 1.0,
            kept: Vec::new(),
            ctx,
            cells,
        }
    }

    /// The sky limit, once all is painted.
    pub fn done(self) -> Vec<f64> {
        match self.air {
            Some(air) => details::aloft(self.ctx, self.sky, &air),
            None => self.sky,
        }
    }

    /// The number of this landscape for a thing at two numbers, in 0..1.
    pub fn h(&self, a: i64, b: i64) -> f64 {
        unit_from_hash(hash3(self.seed, a, b))
    }
    pub fn noise(&self, k: u64, x: f64, y: f64) -> f64 {
        fbm2(self.seed ^ k, x, y, 3)
    }
    pub fn wave(&self, k: u64, x: f64) -> f64 {
        fbm1(self.seed ^ k, x, 3)
    }

    /// The column at `off` of the screen's width from its middle, positive
    /// away from the group.
    pub fn at(&self, off: f64) -> i64 {
        let co = &self.ctx.co;
        co.col_of(co.w * (0.5 + self.side * off))
    }
    /// The row a share `t` of the way from the horizon down to the foot of
    /// the screen, or (negative) up to its top.
    pub fn row(&self, t: f64) -> i64 {
        let g = self.ground as f64;
        let room = if t < 0.0 { g } else { self.rows as f64 - g };
        (g + t * room).round() as i64
    }
    /// A height in rows, and a width of the same length in columns.
    pub fn size(&self, rows: f64) -> i64 {
        self.ctx.sized(rows * self.zoom).max(1)
    }
    pub fn span(&self, rows: f64) -> i64 {
        ((self.ctx.sized(rows * self.zoom) as f64 * self.wide).round() as i64).max(1)
    }
    /// Whether a thing `half` columns either side of `c` is clear of the
    /// group.
    pub fn free(&self, c: i64, half: i64) -> bool {
        details::clear_of_group(self.ctx, c, half)
    }
    /// The column nearest to `off`, or farther out, where a thing `half`
    /// columns either side is clear of the group and most of it is on the
    /// screen.
    fn beyond(&self, off: f64, half: i64) -> Option<i64> {
        let c = self.at(off);
        if self.free(c, half) {
            return Some(c);
        }
        let inner = half * 7 / 10;
        (1..25)
            .map(|i| self.at(off + 0.02 * f64::from(i) * off.signum()))
            .take_while(|&c| c >= inner && c < self.cols - inner)
            .find(|&c| self.free(c, half))
    }
    /// That column, or the one at `off` when there is no such place.
    pub fn beside(&self, off: f64, half: i64) -> i64 {
        self.beyond(off, half).unwrap_or_else(|| self.at(off))
    }
    /// Fits a thing `rows` rows wide to either side beside the group, near
    /// `off`: as it is, farther out, or smaller. `draw` gets its column, all
    /// sizes in it are scaled. Whether there was room.
    pub fn fit(&mut self, off: f64, rows: f64, draw: impl FnOnce(&mut Self, i64)) -> bool {
        for k in 0..7 {
            self.zoom = 1.0 - 0.08 * f64::from(k);
            if let Some(c) = self.beyond(off, self.span(rows)) {
                draw(self, c);
                self.zoom = 1.0;
                return true;
            }
        }
        self.zoom = 1.0;
        false
    }

    // ---- Sky, land, water -------------------------------------------------

    /// A big low sun or moon behind it all.
    pub fn sun(&mut self) {
        self.air = Some(details::low_sun(self.ctx, self.cells));
    }
    pub fn land(&mut self, layers: &[Layer]) {
        let land = layers::paint(self.ctx, self.cells, layers);
        details::lay(self.ctx, &mut self.sky, &land);
    }
    /// The land or water starts at this row in every column.
    fn lay(&mut self, first: i64) {
        let g = &self.ctx.co.g;
        let y = (f64::from(g.origin_y) + first as f64 * f64::from(g.cell_h)) / self.ctx.co.h;
        let land = vec![y; self.cols as usize];
        details::lay(self.ctx, &mut self.sky, &land);
    }
    /// Open sea from a row down.
    pub fn sea(&mut self, first: i64) {
        details::swells(self.ctx, self.cells, self.seed ^ 0x5EA, first.max(0));
        self.lay(first);
    }
    /// Still water from a row down, a few ripples on it.
    pub fn pond(&mut self, first: i64) {
        for r in first.max(0)..self.rows {
            let near = (r - first) as f64 / (self.rows - first).max(1) as f64;
            for c in 0..self.cols {
                let n = self.noise(
                    0x90D,
                    c as f64 * (0.07 - 0.04 * near),
                    r as f64 * (0.9 - 0.4 * near),
                );
                let m = match n {
                    _ if r == first => ('_', 0.4),
                    n if n > 0.66 => ('-', 0.2 + 0.16 * near),
                    n if n > 0.61 => ('.', 0.2 + 0.1 * near),
                    _ => DARK,
                };
                self.dot(c, r, m);
            }
        }
        self.lay(first);
    }
    /// What stands over the water at `line`, upside down in it, fading.
    pub fn mirror(&mut self, line: i64, deep: i64, strength: f64) {
        for d in 1..=deep {
            let (from, to) = (line - d, line + d);
            if from < 0 || to >= self.rows {
                break;
            }
            let fade = strength * (1.0 - d as f64 / (deep + 1) as f64);
            for c in 0..self.cols {
                let cell = self.cells[self.ctx.idx(c as u32, from as u32)];
                // Broken up by the ripples, more the farther down.
                let calm = self.noise(0x3187, c as f64 * 0.12, to as f64 * 1.1);
                if cell.glyph == EMPTY || calm > 0.36 + 0.4 * fade {
                    continue;
                }
                let g = match GLYPHS[cell.glyph as usize] {
                    '/' => '\\',
                    '\\' => '/',
                    '_' => '-',
                    '^' => 'v',
                    '\'' => '.',
                    '.' => '\'',
                    g => g,
                };
                self.dot(c, to, (g, f64::from(cell.shade) / 255.0 * fade));
            }
        }
    }

    // ---- Drawing ----------------------------------------------------------

    pub fn dot(&mut self, c: i64, r: i64, (g, s): Mark) {
        if self.aloft {
            return self.float(c, r, (g, s));
        }
        let g = if g == ' ' { EMPTY } else { id(g) };
        let s = if g == EMPTY { 0.0 } else { s };
        details::put_bright(self.ctx, self.cells, c, r, g, s);
    }
    /// Only where there is nothing yet.
    pub fn faint(&mut self, c: i64, r: i64, m: Mark) {
        if details::empty(self.ctx, self.cells, c, r) {
            self.dot(c, r, m);
        }
    }
    /// Something in the sky, lit there.
    pub fn float(&mut self, c: i64, r: i64, (g, s): Mark) {
        let g = if g == ' ' { EMPTY } else { id(g) };
        details::float(self.ctx, self.cells, c, r, g, s);
        let cols = self.cols as usize;
        let air = self.air.get_or_insert_with(|| vec![f64::INFINITY; cols]);
        details::hang(self.ctx, air, (c, c), r);
    }
    /// Keeps the stars off columns from a row down.
    pub fn hide(&mut self, c0: i64, c1: i64, top: i64) {
        details::shelter(self.ctx, &mut self.sky, c0, c1, top);
    }
    /// A drawing with its foot's middle at a place, unless the group is
    /// there. Its `#`, `O` and `*` light up after dark where `lamps` has
    /// them.
    pub fn put(&mut self, shape: &[&str], c: i64, r: i64, s: f64, lamps: &str) -> bool {
        let clear = self.free(c, details::width(shape) / 2);
        if clear {
            self.stamp(shape, c, r, s, lamps);
        }
        clear
    }
    /// The same wherever the group is.
    pub fn stamp(&mut self, shape: &[&str], c: i64, r: i64, s: f64, lamps: &str) {
        let half = details::width(shape) / 2;
        details::stamp_solid(self.ctx, self.cells, shape, c, r, s);
        if self.lit && !lamps.is_empty() {
            details::light_up(self.ctx, self.cells, shape, (c, r), lamps, 1.0);
        }
        self.hide(c - half, c + half, r - shape.len() as i64 + 1);
    }
    /// A drawing that faces left, turned to face away from the group or
    /// (`back`) toward it.
    pub fn facing(&self, shape: &[&str], back: bool) -> Vec<String> {
        let wide = details::width(shape) as usize;
        let turn = (self.side > 0.0) != back;
        let flip = |g: char| match g {
            '/' => '\\',
            '\\' => '/',
            '<' => '>',
            '>' => '<',
            g => g,
        };
        shape
            .iter()
            .map(|l| {
                let l = format!("{l:wide$}");
                if turn {
                    l.chars().rev().map(flip).collect()
                } else {
                    l
                }
            })
            .collect()
    }
    /// A straight line between two points.
    pub fn line(&mut self, (c0, r0): (i64, i64), (c1, r1): (i64, i64), s: f64) {
        let (dc, dr) = ((c1 - c0) as f64, (r1 - r0) as f64);
        let n = dc.abs().max(dr.abs()).max(1.0) as i64;
        let steep = dr.abs() * self.wide;
        let g = if steep < dc.abs() * 0.35 {
            '-'
        } else if dc.abs() < steep * 0.25 {
            '|'
        } else if (dc > 0.0) == (dr > 0.0) {
            '\\'
        } else {
            '/'
        };
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let c = c0 as f64 + dc * t;
            let r = r0 as f64 + dr * t;
            self.dot(c.round() as i64, r.round() as i64, (g, s));
        }
    }
    /// A rope or cable between two points, hanging `sag` rows in the middle:
    /// calls `f` with each of its cells.
    pub fn rope(
        &mut self,
        (c0, r0): (i64, i64),
        (c1, r1): (i64, i64),
        sag: f64,
        s: f64,
        mut f: impl FnMut(&mut Self, i64, i64),
    ) {
        let n = (c1 - c0).abs().max(1);
        let way = (c1 - c0).signum();
        let y = |i: i64| {
            let t = i as f64 / n as f64;
            r0 as f64 + (r1 - r0) as f64 * t + sag * 4.0 * t * (1.0 - t)
        };
        for i in 0..=n {
            let (here, slope) = (y(i), (y(i + 1) - y(i - 1)) * way as f64);
            let r = here.floor();
            let g = match here - r {
                _ if slope > 1.1 => '\\',
                _ if slope < -1.1 => '/',
                p if p < 0.33 => '\'',
                p if p < 0.66 => '-',
                _ => '.',
            };
            let (c, r) = (c0 + way * i, r as i64);
            self.dot(c, r, (g, s));
            f(self, c, r);
        }
    }
    /// A curve through the places (columns, rows) `at` gives for 0..1, its
    /// strokes along it.
    pub fn curve(&mut self, s: f64, at: impl Fn(f64) -> (f64, f64)) {
        let mut long = 0.0;
        for i in 0..24 {
            let (a, b) = (at(f64::from(i) / 24.0), at(f64::from(i + 1) / 24.0));
            long += (b.0 - a.0).abs().max((b.1 - a.1).abs());
        }
        let n = (long * 1.3).ceil().max(1.0) as i64;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let (x, y) = at(t);
            let (a, b) = (at((t - 0.03).max(0.0)), at((t + 0.03).min(1.0)));
            let (dx, dy) = (b.0 - a.0, (b.1 - a.1) * self.wide);
            let r = y.floor();
            let g = if dy.abs() < dx.abs() * 0.5 {
                ['\'', '-', '.'][((y - r) * 3.0) as usize % 3]
            } else if dx.abs() < dy.abs() * 0.4 {
                '|'
            } else if (dx > 0.0) == (dy > 0.0) {
                '\\'
            } else {
                '/'
            };
            self.dot(x.round() as i64, r as i64, (g, s));
        }
    }
    /// A way over the ground from a far place to a near one, each a column,
    /// a row and half a width: `f` says what is on it, how far across
    /// (-1..1) and how near (0..1). `bend` columns to the side halfway.
    pub fn way(
        &mut self,
        (c0, r0, h0): (i64, i64, f64),
        (c1, r1, h1): (i64, i64, f64),
        bend: f64,
        edge: f64,
        f: impl Fn(&Self, f64, f64, i64, i64) -> Mark,
    ) {
        let n = (r1 - r0).max(1) as f64;
        let at = |r: i64| {
            let t = (r - r0) as f64 / n;
            let mid = c0 as f64 + (c1 - c0) as f64 * t + bend * 4.0 * t * (1.0 - t);
            (mid, h0 + (h1 - h0) * t)
        };
        for r in r0.max(0)..=r1.min(self.rows - 1) {
            let (mid, half) = at(r);
            let (next, wider) = at(r + 1);
            let t = (r - r0) as f64 / n;
            let (a, b) = ((mid - half).round() as i64, (mid + half).round() as i64);
            for c in a..=b {
                self.dot(c, r, f(self, (c as f64 - mid) / half.max(0.5), t, c, r));
            }
            if edge > 0.0 {
                for (c, d) in [
                    (a, next - wider - mid + half),
                    (b, next + wider - mid - half),
                ] {
                    let g = match d {
                        d if d > 2.4 || d < -2.4 => '-',
                        d if d > 0.5 => '\\',
                        d if d < -0.5 => '/',
                        _ => '|',
                    };
                    for x in 0..=(d.abs() * 0.6) as i64 {
                        self.dot(c + x * d.signum() as i64, r, (g, edge));
                    }
                }
            }
        }
    }
    /// A solid mass: `f` says what is in each cell of the box, if anything.
    pub fn mass(
        &mut self,
        (c0, c1): (i64, i64),
        (r0, r1): (i64, i64),
        f: impl Fn(&Self, i64, i64) -> Option<Mark>,
    ) {
        for c in c0.max(0)..=c1.min(self.cols - 1) {
            let mut first = None;
            for r in r0.max(0)..=r1.min(self.rows - 1) {
                if let Some(m) = f(self, c, r) {
                    self.dot(c, r, m);
                    first.get_or_insert(r);
                }
            }
            if let Some(r) = first {
                self.hide(c, c, r);
            }
        }
    }
    /// A mass the same on both sides of an upright: `half` gives its half
    /// width in columns a share of the way down (0 top, 1 foot), `fill` what
    /// is in it at `u` across (-1..1) and `v` down. Its edges are drawn.
    pub fn form(
        &mut self,
        c: i64,
        (top, foot): (i64, i64),
        s: f64,
        half: impl Fn(f64) -> f64,
        fill: impl Fn(&Self, f64, f64, i64, i64) -> Mark,
    ) {
        let n = (foot - top).max(1) as f64;
        let w = |r: i64| -> i64 {
            if r < top {
                -1
            } else {
                half((r.min(foot) - top) as f64 / n).round().max(0.0) as i64
            }
        };
        for r in top.max(0)..=foot.min(self.rows - 1) {
            let (up, here, down) = (w(r - 1), w(r), w(r + 1));
            let v = (r - top) as f64 / n;
            for x in -here..=here {
                let edge = x.abs() == here;
                // Steps out from the row above are drawn as its top.
                let step = x.abs() > up && here - up > 1;
                let m = if edge {
                    let g = match down - up.max(0) {
                        _ if here == 0 => '|',
                        // A long step out is the shoulder of something round.
                        _ if here - up.max(0) > 2 => '.',
                        d if d > 1 || (d == 1 && here > up) => '/',
                        d if d < -1 || (d == -1 && here < up) => '\\',
                        _ => '|',
                    };
                    let g = match (g, x > 0) {
                        ('/', true) => '\\',
                        ('\\', true) => '/',
                        (g, _) => g,
                    };
                    (if r == top && here == 0 { '^' } else { g }, s)
                } else if step {
                    (if r == top { '_' } else { '-' }, s)
                } else {
                    fill(self, x as f64 / here.max(1) as f64, v, c + x, r)
                };
                self.dot(c + x, r, m);
            }
        }
        let widest = (top..=foot).map(w).max().unwrap_or(0);
        for x in -widest..=widest {
            if let Some(r) = (top..=foot).find(|&r| w(r) >= x.abs()) {
                self.hide(c + x, c + x, r);
            }
        }
    }

    // ---- Textures ---------------------------------------------------------

    /// Rock: bare where the light falls, darker with `dark` (0..1).
    pub fn rock(&self, c: i64, r: i64, dark: f64, s: f64) -> Mark {
        const R: [char; 6] = [':', ';', '=', 'x', '%', '#'];
        let g = self.noise(0x40C, c as f64 * 0.09, r as f64 * 0.34);
        let d = clamp01((g - 0.5) * 1.9 + dark);
        if d >= 0.34 {
            let d = (d - 0.34) / 0.66;
            (R[((d * 6.0) as usize).min(5)], s * (0.8 + 0.2 * d))
        } else if r.rem_euclid(4) == 0 && g > 0.44 {
            ('_', s * 0.75)
        } else if self.h(c, r) < 0.05 {
            ('\'', s * 0.75)
        } else {
            DARK
        }
    }
    /// Leaves: gaps in them where `thin` (0..1) is high.
    pub fn leaves(&self, c: i64, r: i64, thin: f64, s: f64) -> Mark {
        const R: [char; 5] = ['.', 'o', '&', '%', '@'];
        let g = self.noise(0x1EAF, c as f64 * 0.22, r as f64 * 0.42);
        let d = clamp01((g - 0.5) * 2.0 + 0.5) - thin;
        if d < 0.3 {
            DARK
        } else {
            let k = (((d - 0.3) / 0.6) * 5.0) as usize;
            (R[k.min(4)], s * (0.72 + 0.4 * (d - 0.3)))
        }
    }
    /// How dark the far side of something round is, lit from the left.
    pub fn round(u: f64) -> f64 {
        0.62 * smoothstep(0.1, 1.0, u)
    }
    /// Courses of brick or stone, `w` columns long and two rows high.
    pub fn brick(c: i64, r: i64, w: i64, s: f64) -> Mark {
        if r.rem_euclid(2) == 0 {
            ('_', s)
        } else if (c + r.div_euclid(2).rem_euclid(2) * (w / 2)).rem_euclid(w) == 0 {
            ('|', s)
        } else {
            DARK
        }
    }

    // ---- Parts ------------------------------------------------------------

    /// A wall with windows in it, flat on top: columns `c0..=c1`, rows
    /// `top..=foot`. `pane` is how many columns and rows a window takes with
    /// its wall, `on` the share of them lit after dark.
    pub fn block(
        &mut self,
        (c0, c1): (i64, i64),
        (top, foot): (i64, i64),
        s: f64,
        pane: (i64, i64),
        on: f64,
    ) {
        let lit = self.lit;
        self.mass((c0, c1), (top, foot), |st, c, r| {
            let (x, y) = (c - c0, r - top);
            Some(if y == 0 {
                ('_', s)
            } else if c == c0 || c == c1 {
                ('|', s)
            } else if pane.0 == 0 || y < 2 || r >= foot - 1 {
                DARK
            } else {
                let (px, py) = ((x - 2).rem_euclid(pane.0), (y - 2).rem_euclid(pane.1));
                let w = (pane.0 / 2).max(1);
                let room = c1 - c0 - 2;
                let whole = (x - 2).div_euclid(pane.0) * pane.0 + w <= room;
                if x < 2 || !whole || px >= w || py >= (pane.1 - 1).clamp(1, 2) {
                    DARK
                } else if lit
                    && st.h(
                        c0 + (x - 2).div_euclid(pane.0) * 7,
                        y.div_euclid(pane.1) + top * 31,
                    ) < on
                {
                    ('#', 0.96)
                } else {
                    (if px == 0 { ':' } else { '.' }, s * 0.6)
                }
            })
        });
    }
    /// A pitched roof over columns `c0..=c1`, its eaves on row `eave`.
    pub fn roof(&mut self, (c0, c1): (i64, i64), eave: i64, high: i64, s: f64, tiles: char) {
        let half = (c1 - c0) as f64 / 2.0 + 1.0;
        let c = (c0 + c1).div_euclid(2);
        self.form(
            c,
            (eave - high.max(1), eave),
            s,
            |v| half * v,
            |st, _, _, c, r| {
                if r == eave {
                    ('_', s)
                } else if (c + 2 * r).rem_euclid(4) == 0 || st.h(c, r) < 0.06 {
                    (tiles, s * 0.6)
                } else {
                    DARK
                }
            },
        );
    }
    /// A dome, round or (`onion`) swelling and pointed, its foot `half`
    /// columns either side.
    pub fn dome(&mut self, c: i64, foot: i64, (half, high): (i64, i64), onion: bool, s: f64) {
        let wide = half as f64;
        self.form(
            c,
            (foot - high, foot),
            s,
            |v| {
                if onion {
                    let w = (v - 0.7) / 0.6;
                    wide * 1.1 * (1.0 - w * w).max(0.0).sqrt() * smoothstep(0.0, 0.5, v)
                } else {
                    wide * Self::bow(v, high)
                }
            },
            |st, u, v, c, r| {
                let rib = ((u / (0.34 + 0.66 * v) * 3.0 + 9.0).fract() - 0.5).abs() < 0.05;
                if v > 0.94 {
                    ('=', s * 0.9)
                } else if u > 0.3 && st.h(c, r) < Self::round(u) {
                    (':', s * 0.7)
                } else if rib && high > 7 {
                    ('\'', s * 0.6)
                } else {
                    DARK
                }
            },
        );
        for (d, g) in [(1, '|'), (2, 'o'), (3, '\'')] {
            self.dot(c, foot - high - d, (g, s));
        }
        self.hide(c, c, foot - high - 3);
    }
    /// An opening with a round or (`sharp`) pointed head, `inside` it all
    /// one mark.
    pub fn arch(
        &mut self,
        c: i64,
        foot: i64,
        (half, high): (i64, i64),
        sharp: bool,
        s: f64,
        inside: Mark,
    ) {
        let head = (half as f64 / self.wide * if sharp { 1.5 } else { 1.0 }).max(1.0);
        self.form(
            c,
            (foot - high, foot),
            s,
            |v| {
                let t = (v * high as f64 / head).min(1.0);
                let k = if sharp {
                    t * (1.6 - 0.6 * t)
                } else {
                    (1.0 - (1.0 - t) * (1.0 - t)).sqrt()
                };
                half as f64 * k
            },
            |_, _, _, _, _| inside,
        );
    }
    /// Half the width of something round, a share `v` of its `high` rows down
    /// from its top, in halves of its foot's width.
    pub fn bow(v: f64, high: i64) -> f64 {
        let y = 1.0 - (v * high as f64 + 0.6) / (high as f64 + 0.6);
        (1.0 - y * y).max(0.0).sqrt()
    }
    /// A fir with its boughs in tiers, heavy with snow or not.
    pub fn fir(&mut self, c: i64, foot: i64, tall: i64, s: f64, snowy: bool) {
        let tall = tall.max(4);
        let tiers = (tall as f64 / 4.0).clamp(2.0, 7.0).round();
        let most = tall as f64 * 0.24 * self.wide;
        self.dot(c, foot, ('|', s * 0.8));
        self.form(
            c,
            (foot - tall, foot - 1),
            s,
            |v| {
                let t = (v * tiers).fract();
                most * (0.04 + 0.96 * v) * (0.5 + 0.5 * t)
            },
            |st, u, v, c, r| {
                let t = (v * tiers).fract();
                if snowy && t < 0.42 {
                    return if st.h(c, r) < 0.08 {
                        ('.', s * 0.6)
                    } else {
                        DARK
                    };
                }
                match st.h(c, r) {
                    k if k < 0.34 => ('^', s * (0.66 + 0.2 * u.abs())),
                    k if k < 0.52 => ('\'', s * 0.6),
                    k if k < 0.52 + 0.3 * Self::round(u) => ('%', s * 0.7),
                    _ => DARK,
                }
            },
        );
    }
    /// A broad tree: a trunk, and a crown of leaves with a ragged edge.
    /// `thin` opens gaps in it (0 none, 0.4 many).
    pub fn tree(&mut self, c: i64, foot: i64, tall: i64, s: f64, thin: f64) {
        let tall = tall.max(5);
        let high = (tall as f64 * 0.68).round() as i64;
        let half = (high as f64 * 0.62 * self.wide).round() as i64;
        let (mid, k) = (foot - tall + high / 2, hash3(self.seed, c, foot));
        let trunk = (tall / 12).max(0);
        for r in mid..=foot {
            let flare = i64::from(r == foot && tall > 9);
            for x in -trunk - flare..=trunk + flare {
                let edge = x.abs() == trunk + flare;
                let g = if flare == 1 && edge {
                    if x < 0 { '/' } else { '\\' }
                } else {
                    '|'
                };
                self.dot(c + x, r, if edge { (g, s) } else { (':', s * 0.5) });
            }
        }
        self.mass(
            (c - half - 2, c + half + 2),
            (foot - tall - 1, foot - tall + high + 1),
            |st, col, r| {
                let u = (col - c) as f64 / half.max(1) as f64;
                let v = (r - mid) as f64 / (high as f64 / 2.0);
                let n = fbm2(k, u * 2.2 + 4.0, v * 2.2, 3) - 0.5;
                let d = u * u + v * v + n * 1.3;
                if d > 1.0 {
                    return None;
                }
                let m = st.leaves(col, r, thin + 0.24 * clamp01(-u * 0.7 - v * 0.5), s);
                (m != DARK || thin < 0.2).then_some(m)
            },
        );
    }
    /// A palm: a bent trunk and fronds that arch over.
    pub fn palm(&mut self, c: i64, foot: i64, tall: i64, lean: f64, s: f64) {
        let tall = tall.max(5);
        let (wide, thick) = (self.wide, i64::from(tall > 16));
        let bend = |up: f64| lean * up * up * tall as f64 * 0.5 * wide;
        let mut spots = Vec::new();
        for i in 0..=tall {
            let x = bend(i as f64 / tall as f64).round() as i64;
            for t in 0..=thick {
                let g = if i % 2 == 0 {
                    '|'
                } else {
                    ['/', '|', '\\'][(1.0 - lean.signum()) as usize]
                };
                spots.push((c + x + t, foot - i, g));
            }
        }
        for (c, r, g) in spots {
            self.dot(c, r, (g, s * 0.85));
            self.hide(c, c, r);
        }
        let (hx, hy) = (c + bend(1.0).round() as i64, foot - tall);
        let long = tall as f64 * 0.5;
        for f in 0..7 {
            // From one side over the top to the other.
            let way = (f as f64 - 3.0) / 3.0;
            let reach = long * (0.72 + 0.28 * self.h(c + f, foot)) * wide;
            let n = reach.abs() as i64;
            for i in 1..=n {
                let t = i as f64 / n as f64;
                let x = way * i as f64;
                let y =
                    -(1.5 - way.abs()) * long * 0.55 * t + long * (0.5 + 0.35 * way.abs()) * t * t;
                let (px, py) = (hx + x.round() as i64, hy + y.round() as i64);
                let g = if t > 0.8 {
                    '\''
                } else if way.abs() < 0.2 {
                    '|'
                } else if (way > 0.0) == (t > 0.45) {
                    '\\'
                } else {
                    '/'
                };
                self.dot(px, py, (g, s));
                if tall > 12 && way.abs() > 0.2 && i % 2 == 0 {
                    self.faint(px, py + 1, ('\'', s * 0.7));
                }
                self.hide(px, px, py);
            }
        }
        self.dot(hx - 1, hy, ('o', s));
        self.dot(hx + 1, hy, ('o', s));
    }
    /// A lamp post, lit after dark.
    pub fn lamp(&mut self, c: i64, foot: i64, tall: i64, s: f64) {
        if !self.free(c, 2) {
            return;
        }
        let top = foot - tall.max(3);
        for r in top + 1..=foot {
            self.dot(c, r, ('|', s));
        }
        let on = self.lit;
        self.dot(c, top, ('O', if on { 1.0 } else { s }));
        self.dot(c, top - 1, ('^', s));
        for x in [-1, 1] {
            self.dot(c + x, foot, ('_', s * 0.8));
            self.dot(c + x, top, ('-', if on { 0.7 } else { 0.3 }));
        }
        self.hide(c - 1, c + 1, top - 1);
    }
    /// Clouds from above or below: a billowed top along row `line(c)`, its
    /// puffs thinning out `deep` rows down.
    pub fn clouds(&mut self, k: u64, line: impl Fn(&Self, i64) -> f64, deep: i64, s: f64) {
        let tops: Vec<i64> = (-1..=self.cols)
            .map(|c| {
                // Round puffs side by side, bigger ones over smaller.
                let x = c as f64 * 0.05;
                let puff = |x: f64, k: u64| {
                    let f = (x + self.wave(k, x * 0.4)).fract() * 2.0 - 1.0;
                    (1.0 - f * f).max(0.0).sqrt()
                };
                let up = 3.4 * puff(x, k) + 1.5 * puff(x * 2.3 + 0.4, k ^ 1);
                (line(self, c) - up * self.ctx.row_scale()).round() as i64
            })
            .collect();
        for c in 0..self.cols {
            let (l, t, n) = (tops[c as usize], tops[c as usize + 1], tops[c as usize + 2]);
            for r in t..=(t + deep).min(self.rows - 1) {
                let d = (r - t) as f64 / deep.max(1) as f64;
                let m = if r == t {
                    let g = match (l - t, n - t) {
                        (a, b) if a > 0 && b > 0 => '-',
                        (a, _) if a > 1 => '/',
                        (a, _) if a > 0 => '.',
                        (_, b) if b > 1 => '\\',
                        (_, b) if b > 0 => '.',
                        _ => '-',
                    };
                    (g, s)
                } else if r < n.max(l) && r - t < 4 {
                    (if l > n { '/' } else { '\\' }, s)
                } else {
                    let g = self.noise(k ^ 9, c as f64 * 0.06, r as f64 * 0.3);
                    match g - 0.24 * d {
                        g if g > 0.6 => ('~', s * 0.5),
                        g if g > 0.55 => ('.', s * 0.5),
                        _ => DARK,
                    }
                };
                self.dot(c, r, m);
            }
            self.hide(c, c, t);
        }
    }
    /// Keeps what is strewn off columns `c0..=c1`, rows `r0..=r1`.
    pub fn keep(&mut self, (c0, c1): (i64, i64), (r0, r1): (i64, i64)) {
        self.kept.push([c0, c1, r0, r1]);
    }
    /// Whether nothing kept stands in the box `half` either side of a foot.
    pub fn open(&self, c: i64, r: i64, half: i64, high: i64) -> bool {
        self.free(c, half)
            && self.kept.iter().all(|&[c0, c1, r0, r1]| {
                c + half < c0 || c - half > c1 || r < r0 || r - high + 1 > r1
            })
    }
    /// Drawings strewn over the ground wherever there is room.
    pub fn scatter(&mut self, n: i64, salt: i64, ts: (f64, f64), shapes: &[&[&str]], s: f64) {
        self.strew(n, salt, ts, |st, c, r, near, key| {
            let shape = shapes[(st.h(key, 1) * shapes.len() as f64) as usize];
            let (half, high) = (details::width(shape) / 2, shape.len() as i64);
            if (st.big || high < 3) && st.open(c, r, half, high) {
                st.put(shape, c, r, s * (0.72 + 0.28 * near), "");
                st.keep((c - half, c + half), (r - high + 1, r));
            }
        });
    }
    /// Leaves overhead, from the top of the screen down to a ragged edge
    /// around row `low`.
    pub fn canopy(&mut self, k: u64, low: f64, thin: f64, s: f64) {
        let deep = low * 1.5 + 4.0;
        self.mass((0, self.cols - 1), (0, deep as i64), |st, c, r| {
            let edge = low * (0.4 + 1.2 * st.wave(k, c as f64 * 0.03))
                + (st.wave(k ^ 1, c as f64 * 0.24) - 0.5) * 7.0;
            let t = r as f64 / edge.max(1.0);
            if t > 1.0 {
                return None;
            }
            let m = st.leaves(c, r, thin + 0.3 * t * t, s);
            (m != DARK || t < 0.6 - 2.0 * thin).then_some(m)
        });
    }
    /// Leaves, petals or flakes in the air.
    pub fn drift(&mut self, n: i64, salt: i64, (t0, t1): (f64, f64), marks: &[char], s: f64) {
        for i in 0..n {
            let c = (self.h(i, salt) * self.cols as f64) as i64;
            let r = self.row(t0 + (t1 - t0) * self.h(i, salt + 1));
            let g = marks[(self.h(i, salt + 2) * marks.len() as f64) as usize];
            self.faint(c, r, (g, s * (0.6 + 0.4 * self.h(i, salt + 3))));
        }
    }
    /// `n` places on the ground between two shares of the way down, the
    /// farther first: calls `f` with the place, how near it is (0..1), and a
    /// number of its own.
    pub fn strew(
        &mut self,
        n: i64,
        salt: i64,
        (t0, t1): (f64, f64),
        mut f: impl FnMut(&mut Self, i64, i64, f64, i64),
    ) {
        let n = if self.tall { n * 2 / 3 } else { n };
        for i in 0..n {
            let near = (i as f64 + 0.5 * self.h(i, salt)) / n as f64;
            // Farther things are closer together.
            let r = self.row(t0 + (t1 - t0) * near * (0.4 + 0.6 * near));
            let c = (self.h(i, salt + 1) * self.cols as f64) as i64;
            f(self, c, r, near, salt * 1000 + i);
        }
    }
}
