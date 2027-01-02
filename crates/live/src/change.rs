//! One wallpaper leaving and the next one coming, as the letters they are:
//! the old scene's letters fall, scatter or blow away, and the new ones type
//! themselves in, row by row. Clawd and his things stay whole: they hang in
//! the air a moment longer than the land, and the next ones drop in when
//! theirs is there.
//!
//! [`Change`] makes the frames between two pictures. Both hold still
//! meanwhile: it starts as the old one exactly and ends as the new one, so a
//! player shows it in place of its scene, and the scene then plays on from
//! there. The two pictures may have different palettes (light and dark), so
//! a change has one of its own, with the colours of both that are in use.

use crate::dirty::DirtyGrid;
use clairlune_render::palette::{EMBER_BASE, INK_BASE, LEVELS, SPRITE_BASE, TRANSPARENT_INDEX};
use clairlune_render::{IndexedImage, IndexedPalette, PixelRect};

/// How the old letters go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// Down, as if the ground had let go of them.
    Fall,
    /// Away from the middle of things.
    Scatter,
    /// Off to one side, on a gust.
    Blow,
    /// Not at all: the new ones are typed over them. For the same scene in
    /// another theme, say.
    Stay,
}

impl Leaving {
    /// The one a scene with this seed arrives after.
    pub fn of(seed: u64) -> Leaving {
        match mix(seed, 1) % 3 {
            0 => Leaving::Fall,
            1 => Leaving::Scatter,
            _ => Leaving::Blow,
        }
    }
}

/// The last letters let go by then, and the first ones are typed.
const LEAVE_MS: f32 = 900.0;
/// From the first row's start to the last row's latest, how long a row takes
/// at most, and how much earlier either may be.
const ROWS_MS: f32 = 550.0;
const ROW_MS: f32 = 850.0;
const UNEVEN_MS: f32 = 250.0;
/// Typing is over (from its start).
const TYPED_MS: f32 = ROWS_MS + UNEVEN_MS + ROW_MS;
/// Clawd and his things drop in, land and give a little.
const DROP_MS: f32 = 450.0;
const GIVE_MS: f32 = 160.0;
const DROPS_MS: f32 = 100.0;
/// The last of them has landed (from the start of typing).
const LANDED_MS: f32 = TYPED_MS - 200.0 + DROPS_MS + DROP_MS + GIVE_MS;

/// More rectangles than this, and the whole frame is the quicker copy.
const MANY_RECTS: usize = 256;

/// What an index stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// The background.
    Paper,
    /// A letter's ink, or a particle's, over this background, if the index
    /// tells.
    Ink(Option<u8>),
    /// A sprite: Clawd, or a thing of his.
    Sprite,
}

/// What each index of a scene's palette stands for. Pictures made into text
/// (`photo`) have their own inks where scenes have sprites.
pub(crate) fn parts(photo: bool) -> [Part; 256] {
    std::array::from_fn(|i| {
        let i = i as u8;
        if i < INK_BASE {
            Part::Paper
        } else if i < EMBER_BASE {
            Part::Ink(Some((i - INK_BASE) / LEVELS))
        } else if i < SPRITE_BASE {
            Part::Ink(Some((i - EMBER_BASE) / LEVELS))
        } else if photo {
            Part::Ink(None)
        } else {
            Part::Sprite
        }
    })
}

/// The cells a picture's letters sit in, over all of it: what the grid
/// leaves at the edges is made up with cells that stick out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cells {
    /// The first cell's corner (zero or less).
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cols: i32,
    rows: i32,
}

impl Cells {
    /// Cells of `w x h` with a corner at `x, y`, over a `width x height`
    /// picture.
    pub(crate) fn over(width: u32, height: u32, x: i32, y: i32, w: u32, h: u32) -> Cells {
        let (w, h) = (w.max(1) as i32, h.max(1) as i32);
        let first = |at: i32, size: i32| -((size - at.rem_euclid(size)) % size);
        let (x, y) = (first(x, w), first(y, h));
        Cells {
            x,
            y,
            w,
            h,
            cols: (width as i32 - x + w - 1) / w,
            rows: (height as i32 - y + h - 1) / h,
        }
    }

    /// The part of a run of cells in one row that's in the picture.
    fn run(&self, row: i32, cols: std::ops::Range<i32>, img: &IndexedImage) -> Option<PixelRect> {
        clip(
            self.x + cols.start * self.w,
            self.y + row * self.h,
            (cols.end - cols.start) * self.w,
            self.h,
            img,
        )
    }
}

/// A frame to change from or to.
pub(crate) struct Picture {
    pub image: IndexedImage,
    pub colors: [u32; 256],
    pub parts: [Part; 256],
    pub cells: Cells,
}

/// Something that moves: a letter that leaves, or a whole thing. Its pixels
/// are in [`Change::pixels`], [`TRANSPARENT_INDEX`] where there are none.
struct Mover {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    at: usize,
    /// When it goes (or comes).
    when: f32,
    /// Its own way of going.
    a: f32,
    b: f32,
    /// What's under it, where the index doesn't tell.
    paper: u8,
}

/// The frames from one picture to the next.
pub(crate) struct Change {
    leaving: Leaving,
    /// Against the wind, or to the other side.
    mirrored: bool,
    /// The frame, and what it is without what moves.
    out: IndexedImage,
    base: IndexedImage,
    /// The new picture, without what drops in.
    fresh: IndexedImage,
    colors: [u32; 256],
    parts: [Part; 256],
    /// What's under the old picture's inks.
    unders: [u8; 256],
    /// The new picture's cells, and how far each row is typed.
    cells: Cells,
    typed: Vec<i32>,
    cursor: u8,
    /// Letters by when they go; the first `gone` have.
    letters: Vec<Mover>,
    gone: usize,
    /// Those on their way (by index) and not out of sight yet.
    flying: Vec<usize>,
    things: Vec<Mover>,
    drops: Vec<Mover>,
    pixels: Vec<u8>,
    /// What moves covered last time.
    over: Vec<PixelRect>,
    dirty: DirtyGrid,
    seed: u64,
}

impl Change {
    /// From `old` to `new`; `bare` is the new picture's background, by pixel,
    /// for what's under the things that drop in last.
    pub(crate) fn new(
        old: &Picture,
        new: &Picture,
        bare: impl Fn(u32, u32) -> u8,
        leaving: Leaving,
        seed: u64,
    ) -> Change {
        let (w, h) = (new.image.width, new.image.height);
        debug_assert_eq!((old.image.width, old.image.height), (w, h));
        let Shared {
            colors,
            parts,
            slots,
            unders,
            cursor,
        } = colours_of_both(old, new);
        let mut change = Change {
            leaving,
            mirrored: mix(seed, 2) & 1 == 1,
            out: IndexedImage {
                width: w,
                height: h,
                pixels: old
                    .image
                    .pixels
                    .iter()
                    .map(|&i| slots[usize::from(i)])
                    .collect(),
            },
            base: IndexedImage::new(0, 0),
            fresh: new.image.clone(),
            colors,
            parts,
            unders,
            cells: new.cells,
            typed: vec![0; new.cells.rows.max(0) as usize],
            cursor,
            letters: Vec::new(),
            gone: 0,
            flying: Vec::new(),
            things: Vec::new(),
            drops: Vec::new(),
            pixels: Vec::new(),
            over: Vec::new(),
            dirty: DirtyGrid::new_full(w, h),
            seed,
        };
        change.base = change.out.clone();
        if leaving != Leaving::Stay {
            change.let_go(old, &slots);
            change.hold_back(new, bare);
        }
        change
    }

    /// How long it takes.
    pub(crate) fn ms(leaving: Leaving) -> u64 {
        match leaving {
            Leaving::Stay => TYPED_MS as u64,
            _ => (LEAVE_MS + LANDED_MS) as u64,
        }
    }

    pub(crate) fn image(&self) -> &IndexedImage {
        &self.out
    }

    pub(crate) fn colors(&self) -> &[u32; 256] {
        &self.colors
    }

    /// The frame as it is, for another change to start from.
    pub(crate) fn picture(&self) -> Picture {
        Picture {
            image: self.out.clone(),
            colors: self.colors,
            parts: self.parts,
            cells: self.cells,
        }
    }

    /// Takes the old picture apart: every cell with ink is a letter to go,
    /// and its sprites are things that leave after them.
    fn let_go(&mut self, old: &Picture, slots: &[u8; 256]) {
        let (w, h) = (self.out.width as f32, self.out.height as f32);
        let things = things_in(&old.image, &old.parts, &old.cells);
        // The middle of things: where Clawd is, if he's there.
        let (cx, cy) = things
            .iter()
            .max_by_key(|r| r.w * r.h)
            .map_or((w * 0.5, h * 0.6), |r| {
                (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0)
            });
        let c = old.cells;
        let (mut n, mut paper) = (16, 0);
        for row in 0..c.rows {
            for col in 0..c.cols {
                let Some(r) = c.run(row, col..col + 1, &old.image) else {
                    continue;
                };
                let (ink, under) = self.cut(old, r, slots, |p| matches!(p, Part::Ink(_)));
                paper = under.unwrap_or(paper);
                let Some(at) = ink else { continue };
                n += 1;
                let (r1, r2, r3) = (self.chance(n, 0), self.chance(n, 1), self.chance(n, 2));
                let (x, y) = (r.x as f32, r.y as f32);
                let (when, a, b) = match self.leaving {
                    // What's low goes first, and the rest comes after it.
                    Leaving::Fall => (
                        (1.0 - y / h) * 0.5 + r1 * 0.5,
                        0.85 + 0.3 * r2,
                        (r3 - 0.5) * 0.12,
                    ),
                    Leaving::Scatter => {
                        let (dx, dy) = (x - cx, y - cy);
                        let far = dx.hypot(dy);
                        let turn = dy.atan2(dx) + (r2 - 0.5) * 0.9;
                        let speed = 0.8 + 0.5 * r3;
                        (
                            (far / w.hypot(h)).min(1.0) * 0.65 + r1 * 0.35,
                            turn.cos() * speed,
                            turn.sin() * speed,
                        )
                    }
                    Leaving::Blow | Leaving::Stay => {
                        let along = if self.mirrored { 1.0 - x / w } else { x / w };
                        (along * 0.6 + r1 * 0.4, 0.8 + 0.5 * r2, r3)
                    }
                };
                self.letters.push(Mover {
                    x: r.x as i32,
                    y: r.y as i32,
                    w: r.w as i32,
                    h: r.h as i32,
                    at,
                    when: when * (LEAVE_MS - 20.0),
                    a,
                    b,
                    paper: slots[usize::from(paper)],
                });
            }
        }
        self.letters.sort_by(|a, b| a.when.total_cmp(&b.when));
        for (i, r) in things.into_iter().enumerate() {
            let (sprite, under) = self.cut(old, r, slots, |p| p == Part::Sprite);
            let Some(at) = sprite else { continue };
            let i = i as u64;
            let (r1, r2) = (self.chance(i, 3), self.chance(i, 4));
            let mover = Mover {
                x: r.x as i32,
                y: r.y as i32,
                w: r.w as i32,
                h: r.h as i32,
                at,
                when: LEAVE_MS + 150.0 * r1,
                a: if self.leaving == Leaving::Scatter {
                    // Up and away, to one side.
                    (r2 - 0.5) * 1.2
                } else {
                    1.0
                },
                b: if self.leaving == Leaving::Scatter {
                    -1.0
                } else {
                    0.0
                },
                paper: slots[usize::from(under.unwrap_or(paper))],
            };
            // It's drawn over the base from the start.
            lift(&mut self.base, &self.pixels, &self.unders, &mover);
            self.things.push(mover);
        }
    }

    /// Keeps the new picture's things out of it until they drop in.
    fn hold_back(&mut self, new: &Picture, bare: impl Fn(u32, u32) -> u8) {
        let itself: [u8; 256] = std::array::from_fn(|i| i as u8);
        for (i, r) in things_in(&new.image, &new.parts, &new.cells)
            .into_iter()
            .enumerate()
        {
            let (sprite, _) = self.cut(new, r, &itself, |p| p == Part::Sprite);
            let Some(at) = sprite else { continue };
            let late = self.chance(i as u64, 5) * DROPS_MS;
            self.drops.push(Mover {
                x: r.x as i32,
                y: r.y as i32,
                w: r.w as i32,
                h: r.h as i32,
                at,
                when: LEAVE_MS + TYPED_MS - 200.0 + late,
                a: 0.0,
                b: 0.0,
                paper: 0,
            });
            for y in r.y..r.y + r.h {
                for x in r.x..r.x + r.w {
                    let p = &mut self.fresh.pixels[(y * self.fresh.width + x) as usize];
                    if new.parts[usize::from(*p)] == Part::Sprite {
                        *p = bare(x, y);
                    }
                }
            }
        }
    }

    /// Copies the pixels of a kind from a rectangle; where they start, if
    /// there are any, and the background seen most in it, if one is.
    fn cut(
        &mut self,
        from: &Picture,
        r: PixelRect,
        slots: &[u8; 256],
        wanted: impl Fn(Part) -> bool,
    ) -> (Option<usize>, Option<u8>) {
        let at = self.pixels.len();
        let (mut any, mut seen) = (false, [0u32; INK_BASE as usize]);
        for y in r.y..r.y + r.h {
            let a = (y * from.image.width + r.x) as usize;
            for &i in &from.image.pixels[a..a + r.w as usize] {
                let part = from.parts[usize::from(i)];
                let under = match part {
                    Part::Paper => Some(i),
                    Part::Ink(under) => under,
                    Part::Sprite => None,
                };
                if let Some(n) = under.and_then(|u| seen.get_mut(usize::from(u))) {
                    *n += 1;
                }
                let take = wanted(part);
                any |= take;
                self.pixels.push(if take {
                    slots[usize::from(i)]
                } else {
                    TRANSPARENT_INDEX
                });
            }
        }
        if !any {
            self.pixels.truncate(at);
        }
        let most = (0..INK_BASE).max_by_key(|&b| seen[usize::from(b)]);
        (
            any.then_some(at),
            most.filter(|&b| seen[usize::from(b)] > 0),
        )
    }

    /// 0 to 1, always the same for this change, `n` and `k`.
    fn chance(&self, n: u64, k: u64) -> f32 {
        (mix(self.seed, n * 8 + k) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Where a letter or thing that left `s` seconds ago is, from its place.
    fn way(&self, m: &Mover, s: f32) -> (f32, f32) {
        let (w, h) = (self.out.width as f32, self.out.height as f32);
        match self.leaving {
            Leaving::Fall => (w * m.b * s, h * 2.6 * m.a * s * s),
            Leaving::Scatter => {
                let d = w.max(h) * (0.3 * s + 1.9 * s * s);
                (m.a * d, m.b * d)
            }
            Leaving::Blow | Leaving::Stay => {
                let d = w * m.a * (0.15 * s + 1.7 * s * s);
                let sway = (s * 7.0 + m.b * 6.3).sin() - (m.b * 6.3).sin();
                let up = h * (0.05 * sway * (s * 3.0).min(1.0) - 0.16 * s * s);
                (if self.mirrored { -d } else { d }, up)
            }
        }
    }

    /// Moves on to `ms` after the start; the rectangles that changed.
    pub(crate) fn step(&mut self, ms: u64) -> Vec<PixelRect> {
        let ms = ms as f32;
        self.dirty.clear();
        for r in std::mem::take(&mut self.over) {
            copy(&self.base, &mut self.out, r);
            self.dirty.mark(r);
        }
        self.leave(ms);
        let typing = if self.leaving == Leaving::Stay {
            0.0
        } else {
            LEAVE_MS
        };
        let cursors = self.type_rows(ms - typing);
        let flying = std::mem::take(&mut self.flying);
        self.flying = flying
            .into_iter()
            .filter(|&i| {
                let m = &self.letters[i];
                let (dx, dy) = self.way(m, (ms - m.when) / 1000.0);
                let on = put(&mut self.out, &self.pixels, m, dx, dy);
                self.over.extend(on);
                on.is_some()
            })
            .collect();
        for m in &self.things {
            let s = ((ms - m.when) / 1000.0).max(0.0);
            let (dx, dy) = self.way(m, s);
            self.over
                .extend(put(&mut self.out, &self.pixels, m, dx, dy));
        }
        for r in cursors {
            fill(&mut self.out, r, self.cursor);
            self.over.push(r);
        }
        for m in &self.drops {
            let t = ms - m.when;
            if t < 0.0 {
                continue;
            }
            let dy = if t < DROP_MS {
                let u = t / DROP_MS;
                -((m.y + m.h) as f32) * (1.0 - u * u)
            } else {
                let u = ((t - DROP_MS) / GIVE_MS).min(1.0);
                -(self.cells.h as f32) * 0.5 * 4.0 * u * (1.0 - u)
            };
            self.over
                .extend(put(&mut self.out, &self.pixels, m, 0.0, dy));
        }
        self.dirty.mark_slice(&self.over);
        let mut changed = Vec::new();
        self.dirty.for_each_rect(|r| changed.push(r));
        if changed.len() > MANY_RECTS {
            changed = vec![whole(&self.out)];
        }
        changed
    }

    /// Lets go of the letters whose time it is.
    fn leave(&mut self, ms: f32) {
        while let Some(m) = self.letters.get(self.gone).filter(|m| m.when <= ms) {
            lift(&mut self.base, &self.pixels, &self.unders, m);
            if let Some(r) = clip(m.x, m.y, m.w, m.h, &self.base) {
                copy(&self.base, &mut self.out, r);
                self.dirty.mark(r);
            }
            self.flying.push(self.gone);
            self.gone += 1;
        }
    }

    /// Types every row as far as it is `ms` after typing began; where the
    /// cursors are.
    fn type_rows(&mut self, ms: f32) -> Vec<PixelRect> {
        let mut cursors = Vec::new();
        for row in 0..self.cells.rows {
            let n = row as u64;
            let start =
                row as f32 / self.cells.rows as f32 * ROWS_MS + self.chance(n, 6) * UNEVEN_MS;
            let takes = ROW_MS - self.chance(n, 7) * UNEVEN_MS;
            let far = ((ms - start) / takes).clamp(0.0, 1.0);
            let to = (far * self.cells.cols as f32) as i32;
            let from = self.typed[row as usize];
            if to > from {
                if let Some(r) = self.cells.run(row, from..to, &self.fresh) {
                    copy(&self.fresh, &mut self.base, r);
                    copy(&self.fresh, &mut self.out, r);
                    self.dirty.mark(r);
                }
                self.typed[row as usize] = to;
            }
            if far > 0.0 && to < self.cells.cols {
                cursors.extend(self.cells.run(row, to..to + 1, &self.out));
            }
        }
        cursors
    }
}

/// Both pictures' colours in one palette.
struct Shared {
    colors: [u32; 256],
    parts: [Part; 256],
    /// Where the old picture's indices went.
    slots: [u8; 256],
    /// What's under the old picture's inks, by where they went
    /// ([`TRANSPARENT_INDEX`]: no telling).
    unders: [u8; 256],
    cursor: u8,
}

/// The colours both pictures use in one palette: the new one's keep their
/// places, and the old one's get what the new picture leaves free.
fn colours_of_both(old: &Picture, new: &Picture) -> Shared {
    let used = |p: &Picture| {
        let mut used = [false; 256];
        for &i in &p.image.pixels {
            used[usize::from(i)] = true;
        }
        // And what's under its letters.
        for i in 0..256 {
            if let (true, Part::Ink(Some(under))) = (used[i], p.parts[i]) {
                used[usize::from(under)] = true;
            }
        }
        used
    };
    let cursor = IndexedPalette::ember(0, LEVELS);
    let mut taken = used(new);
    // Any background may show where something drops in.
    taken[..usize::from(INK_BASE)].fill(true);
    taken[usize::from(cursor)] = true;
    // Never used: what moves has it where it has no pixels.
    taken[usize::from(TRANSPARENT_INDEX)] = true;
    let usable = |taken: &[bool; 256], s: usize| taken[s] && s != usize::from(TRANSPARENT_INDEX);
    let mut out = Shared {
        colors: new.colors,
        parts: new.parts,
        slots: [0; 256],
        unders: [TRANSPARENT_INDEX; 256],
        cursor,
    };
    let from = used(old);
    // Backgrounds first: the inks over them say where those went.
    let paper = |i: &usize| old.parts[*i] == Part::Paper;
    let order = (0..256).filter(paper).chain((0..256).filter(|i| !paper(i)));
    for i in order.filter(|&i| from[i]) {
        let c = old.colors[i];
        let under = match old.parts[i] {
            Part::Ink(Some(under)) => Some(out.slots[usize::from(under)]),
            _ => None,
        };
        let same = (0..256).find(|&s| usable(&taken, s) && out.colors[s] == c);
        let slot = match (same, taken.iter().position(|t| !t)) {
            (Some(same), _) => same,
            (None, Some(free)) => {
                taken[free] = true;
                out.colors[free] = c;
                out.parts[free] = under.map_or(old.parts[i], |u| Part::Ink(Some(u)));
                free
            }
            // No room left: the closest there is.
            (None, None) => (0..256)
                .filter(|&s| usable(&taken, s))
                .min_by_key(|&s| apart(out.colors[s], c))
                .unwrap_or(0),
        };
        out.slots[i] = slot as u8;
        if let Some(under) = under {
            out.unders[slot] = under;
        }
    }
    out
}

/// How far apart two 0RGB colours are.
fn apart(a: u32, b: u32) -> u32 {
    [16, 8, 0]
        .map(|s| ((a >> s) & 0xFF).abs_diff((b >> s) & 0xFF).pow(2))
        .iter()
        .sum()
}

/// Where a picture's sprites are: one rectangle around each group of them.
fn things_in(img: &IndexedImage, parts: &[Part; 256], cells: &Cells) -> Vec<PixelRect> {
    let mut found: Vec<PixelRect> = Vec::new();
    for row in 0..cells.rows {
        let mut run: Option<std::ops::Range<i32>> = None;
        for col in 0..=cells.cols {
            let here = cells.run(row, col..col + 1, img).is_some_and(|r| {
                (r.y..r.y + r.h).any(|y| {
                    let a = (y * img.width + r.x) as usize;
                    img.pixels[a..a + r.w as usize]
                        .iter()
                        .any(|&i| parts[usize::from(i)] == Part::Sprite)
                })
            });
            match (&mut run, here) {
                (Some(r), true) => r.end = col + 1,
                (None, true) => run = Some(col..col + 1),
                (Some(r), false) => {
                    found.extend(cells.run(row, r.clone(), img));
                    run = None;
                }
                (None, false) => {}
            }
        }
    }
    // Those a cell apart or less go together.
    let near = |a: &PixelRect, b: &PixelRect| {
        let (gx, gy) = (cells.w as u32, cells.h as u32);
        a.x <= b.x + b.w + gx
            && b.x <= a.x + a.w + gx
            && a.y <= b.y + b.h + gy
            && b.y <= a.y + a.h + gy
    };
    let mut groups: Vec<PixelRect> = Vec::new();
    for mut r in found {
        while let Some(i) = groups.iter().position(|g| near(g, &r)) {
            let g = groups.swap_remove(i);
            let (x, y) = (r.x.min(g.x), r.y.min(g.y));
            r = PixelRect {
                x,
                y,
                w: (r.x + r.w).max(g.x + g.w) - x,
                h: (r.y + r.h).max(g.y + g.h) - y,
            };
        }
        groups.push(r);
    }
    groups
}

fn whole(img: &IndexedImage) -> PixelRect {
    PixelRect {
        x: 0,
        y: 0,
        w: img.width,
        h: img.height,
    }
}

fn clip(x: i32, y: i32, w: i32, h: i32, img: &IndexedImage) -> Option<PixelRect> {
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = (
        (x + w).min(img.width as i32),
        (y + h).min(img.height as i32),
    );
    (x1 > x0 && y1 > y0).then(|| PixelRect {
        x: x0 as u32,
        y: y0 as u32,
        w: (x1 - x0) as u32,
        h: (y1 - y0) as u32,
    })
}

fn copy(from: &IndexedImage, to: &mut IndexedImage, r: PixelRect) {
    let w = to.width as usize;
    for y in r.y..r.y + r.h {
        let a = y as usize * w + r.x as usize;
        let b = a + r.w as usize;
        to.pixels[a..b].copy_from_slice(&from.pixels[a..b]);
    }
}

fn fill(img: &mut IndexedImage, r: PixelRect, with: u8) {
    let w = img.width as usize;
    for y in r.y..r.y + r.h {
        let a = y as usize * w + r.x as usize;
        img.pixels[a..a + r.w as usize].fill(with);
    }
}

/// Draws something that moves, `dx, dy` from its place; where it is now,
/// unless that's out of the picture.
fn put(img: &mut IndexedImage, pixels: &[u8], m: &Mover, dx: f32, dy: f32) -> Option<PixelRect> {
    // (Far out, and never past what fits an i32.)
    let to = |at: i32, d: f32| at + d.round().clamp(-1e6, 1e6) as i32;
    let (x, y) = (to(m.x, dx), to(m.y, dy));
    let r = clip(x, y, m.w, m.h, img)?;
    let (skip_x, skip_y) = ((r.x as i32 - x) as usize, (r.y as i32 - y) as usize);
    for row in 0..r.h as usize {
        let a = m.at + (skip_y + row) * m.w as usize + skip_x;
        let b = (r.y as usize + row) * img.width as usize + r.x as usize;
        let (src, dst) = (
            &pixels[a..a + r.w as usize],
            &mut img.pixels[b..b + r.w as usize],
        );
        for (d, &s) in dst.iter_mut().zip(src) {
            if s != TRANSPARENT_INDEX {
                *d = s;
            }
        }
    }
    Some(r)
}

/// Takes something that moves off the background it's on.
fn lift(base: &mut IndexedImage, pixels: &[u8], unders: &[u8; 256], m: &Mover) {
    for y in 0..m.h as usize {
        let a = m.at + y * m.w as usize;
        let b = (m.y as usize + y) * base.width as usize + m.x as usize;
        let (src, dst) = (
            &pixels[a..a + m.w as usize],
            &mut base.pixels[b..b + m.w as usize],
        );
        for (d, &s) in dst.iter_mut().zip(src) {
            if s != TRANSPARENT_INDEX {
                *d = match unders[usize::from(s)] {
                    TRANSPARENT_INDEX => m.paper,
                    under => under,
                };
            }
        }
    }
}

/// SplitMix64 of two numbers.
fn mix(seed: u64, n: u64) -> u64 {
    let mut z = seed.wrapping_add(n.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
