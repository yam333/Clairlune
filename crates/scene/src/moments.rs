//! Rare moments: now and then (about one scene in two hundred) something is
//! there that usually isn't. A comet, a whale out at sea, a dragon on the
//! wind, a saucer with its lamps going, an eclipse, a fox that has come to
//! see what Clawd is doing.
//!
//! The recipe names the moment (`compose` picks it from those that suit the
//! landscape, the weather and the time of day), so a scene keeps it. The fox
//! is a sprite beside the group (`focal`); the others are particles that hold
//! a shape: their places are in cells from the emitter's origin, and every
//! motion is periodic in [`LOOP_MS`], in view the whole loop.

use crate::glyphs::{DITHER, EMPTY, GLYPHS, id};
use crate::graph::Cell;
use crate::hash::hash_label;
use crate::math::{TAU, clamp01, pow, sin};
use crate::particles::{Drop, Emitter, EmitterKind, LOOP_MS};
use crate::recipe::{SceneRecipe, TimeOfDay};
use crate::rng::Rng;
use crate::terrain::{Ctx, layers, shade_u8};

/// One kind of moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub id: &'static str,
    /// What to call it, as part of a scene's name.
    pub name: &'static str,
    landscapes: &'static [&'static str],
    when: When,
    /// In the sky: not along with weather that fills it.
    sky: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    Any,
    Day,
    AfterDark,
}

pub const MOMENTS: [Moment; 6] = [
    Moment {
        id: "comet",
        name: "Comet",
        landscapes: &[
            "canyon",
            "mountains",
            "desert",
            "snowfield",
            "forest",
            "shore",
            "meadow",
            "lake",
            "islands",
            "lunar",
            "countryside",
            "ruins",
            "savanna",
            "standing_stones",
            "windmills",
            "oasis",
            "observatory",
            "lighthouse",
            "viaduct",
            "shrine",
            "salt_flats",
            "sunflowers",
            "icebergs",
            "hot_springs",
            "castle",
            "saguaros",
            "stone_heads",
            "vineyard",
            "alpine_village",
            "suspension_bridge",
            "shipwreck",
            "cliff_monastery",
            "mine",
            "mountain_pass",
            "crater_lake",
            "forest_cabin",
            "campsite",
            "steam_train",
            "stilt_village",
            "tall_ships",
            "riverboat",
            "rock_arches",
            "hoodoos",
            "desert_camp",
            "ghost_town",
            "adobe_village",
            "buttes",
            "rock_temple",
            "fossils",
            "desert_road",
            "sand_palace",
            "igloos",
            "ice_palace",
            "ski_slopes",
            "glacier",
            "winter_cabin",
            "polar_station",
            "icebound_ship",
            "canal_town",
            "clock_tower",
            "tram_street",
            "cathedral",
            "pagoda_town",
            "mars_base",
            "radio_dishes",
            "cloud_city",
        ],
        when: When::AfterDark,
        sky: true,
    },
    Moment {
        id: "whale",
        name: "Whale",
        landscapes: &[
            "shore",
            "islands",
            "lighthouse",
            "fjord",
            "icebergs",
            "sea_stacks",
            "tall_ships",
            "beach_huts",
            "sunken_city",
            "penguins",
            "icebound_ship",
        ],
        when: When::Any,
        sky: false,
    },
    Moment {
        id: "dragon",
        name: "Dragon",
        landscapes: &[
            "mountains",
            "canyon",
            "ruins",
            "lake",
            "shrine",
            "zen_garden",
            "islands",
            "countryside",
            "meadow",
            "lantern_lake",
            "hot_springs",
            "rice_terraces",
            "sea_stacks",
            "stone_heads",
            "suspension_bridge",
            "alpine_village",
            "cliff_monastery",
            "rope_bridge",
            "mountain_pass",
            "crater_lake",
            "jungle_temple",
            "blossom_grove",
            "lily_pond",
            "ice_palace",
            "glacier",
            "cathedral",
            "pagoda_town",
            "cloud_city",
        ],
        when: When::Any,
        sky: true,
    },
    Moment {
        id: "saucer",
        name: "Flying saucer",
        landscapes: &[
            "desert",
            "canyon",
            "savanna",
            "countryside",
            "meadow",
            "lunar",
            "standing_stones",
            "windmills",
            "salt_flats",
            "sunflowers",
            "pyramids",
            "saguaros",
            "stone_heads",
            "vineyard",
            "shipwreck",
            "campsite",
            "pumpkins",
            "farm",
            "steam_train",
            "rock_arches",
            "hoodoos",
            "desert_camp",
            "ghost_town",
            "buttes",
            "fossils",
            "desert_road",
            "polar_station",
            "neon_city",
            "mars_base",
            "radio_dishes",
            "asteroids",
            "space_station",
            "galaxy",
            "alien_garden",
            "black_hole",
        ],
        when: When::AfterDark,
        sky: true,
    },
    Moment {
        id: "eclipse",
        name: "Eclipse",
        landscapes: &[
            "canyon",
            "mountains",
            "meadow",
            "lake",
            "countryside",
            "ruins",
            "savanna",
            "standing_stones",
            "windmills",
            "viaduct",
            "zen_garden",
            "sunflowers",
            "rice_terraces",
            "vineyard",
            "alpine_village",
            "suspension_bridge",
            "cliff_monastery",
            "rope_bridge",
            "mountain_pass",
            "farm",
            "tulips",
            "hedge_maze",
            "adobe_village",
            "sand_palace",
            "clock_tower",
        ],
        when: When::Day,
        sky: true,
    },
    Moment {
        id: "fox",
        name: "Fox",
        landscapes: &[
            "forest",
            "mountains",
            "snowfield",
            "meadow",
            "lake",
            "bamboo",
            "waterfall",
            "countryside",
            "ruins",
            "mushrooms",
            "great_tree",
            "standing_stones",
            "windmills",
            "zen_garden",
            "viaduct",
            "shrine",
            "sunflowers",
            "hot_springs",
            "rice_terraces",
            "castle",
            "treehouses",
            "vineyard",
            "alpine_village",
            "saguaros",
            "stone_heads",
            "mine",
            "birches",
            "redwoods",
            "forest_cabin",
            "blossom_grove",
            "autumn_road",
            "campsite",
            "pumpkins",
            "farm",
            "orchard",
            "hedge_maze",
            "beehives",
            "watermill",
            "igloos",
            "winter_cabin",
            "frozen_falls",
            "snowmen",
            "galaxy",
        ],
        when: When::Any,
        sky: false,
    },
];

/// Weather that fills the sky a moment would be in.
const SKY_WEATHER: [&str; 19] = [
    "rain",
    "blizzard",
    "sandstorm",
    "birds",
    "shooting_stars",
    "sky_lanterns",
    "fireworks",
    "clouds",
    "distant_storm",
    "rainbow",
    "aurora",
    "bats",
    "hail",
    "downpour",
    "geese",
    "starlings",
    "balloons",
    "sunbeams",
    "searchlights",
];

pub fn moment(id: &str) -> Option<&'static Moment> {
    MOMENTS.iter().find(|m| m.id == id)
}

impl Moment {
    /// Whether it happens in a landscape.
    pub fn in_landscape(&self, archetype: &str) -> bool {
        self.landscapes.contains(&archetype)
    }

    /// Whether it can be seen in this weather.
    pub fn in_weather(&self, weather: &str) -> bool {
        !(self.sky && SKY_WEATHER.contains(&weather))
    }

    fn at(&self, tod: TimeOfDay) -> bool {
        match self.when {
            When::Any => true,
            When::Day => TimeOfDay::LIGHT.contains(&tod),
            When::AfterDark => TimeOfDay::DARK.contains(&tod),
        }
    }

    /// Whether it can happen in this scene at this time of day.
    pub fn suits(&self, recipe: &SceneRecipe, tod: TimeOfDay) -> bool {
        let c = &recipe.composition;
        let stands = c.fly_lift_pm == 0 && (c.motion_speed_cc == 0 || c.pace_half_pm > 0);
        !recipe.is_journey()
            && self.in_landscape(&recipe.archetype)
            && self.at(tod)
            && self.in_weather(&recipe.weather)
            // The fox keeps company: someone has to be there, on the ground.
            && (self.id != "fox" || (recipe.activity.is_some() && stands))
    }
}

/// Picks the moment for a scene just composed, or none (nearly always).
/// `times` are the times of day it may be seen at.
pub(crate) fn pick(recipe: &SceneRecipe, times: &[TimeOfDay]) -> Option<&'static Moment> {
    let mut rng = Rng::stream(recipe.seed, "moment");
    // (Not every scene has one that suits it: this comes to about one scene
    // in two hundred overall.)
    if !rng.chance(1, 100) {
        return None;
    }
    let fits: Vec<&'static Moment> = MOMENTS
        .iter()
        .filter(|m| times.iter().any(|&t| m.suits(recipe, t)))
        .collect();
    (!fits.is_empty()).then(|| *rng.choose(&fits))
}

/// The moments drawn as particles.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentKind {
    Comet,
    Whale,
    Dragon,
    Saucer,
    Eclipse,
}

fn cos(x: f64) -> f64 {
    sin(x + TAU / 4.0)
}

fn frac(x: f64) -> f64 {
    x - x.floor()
}

/// The parts a shape is made of (kept in a drop's `wraps`).
const BODY: u32 = 0;
/// Flying off from its place: a comet's tail, a spout, a breath of fire.
const STREAM: u32 = 1;
/// Lamps, in the ember colour.
const LAMP: u32 = 2;
/// The same as a stream, in ink.
const PALE: u32 = 3;

fn mark(part: u32, x: f64, y: f64, glyph: u8, level: u8) -> Drop {
    Drop {
        x0: x,
        y0: y,
        wraps: part,
        sway: 0.0,
        cycles: 0,
        phase: 0.0,
        glyph,
        level,
        fall: 0.0,
    }
}

/// A shape written as text, one mark a cell, its top left at `(x, y)`; `.`
/// stands for itself and spaces are left out. With `flip`, mirrored.
fn figure(out: &mut Vec<Drop>, shape: &[&str], (x, y): (i64, i64), flip: bool, level: u8) {
    let wide = shape.iter().map(|l| l.len()).max().unwrap_or(0) as i64;
    for (r, line) in shape.iter().enumerate() {
        for (c, ch) in line.chars().enumerate().filter(|(_, ch)| *ch != ' ') {
            let c = c as i64;
            let (c, ch) = if flip {
                (wide - 1 - c, mirrored(ch))
            } else {
                (c, ch)
            };
            out.push(mark(
                BODY,
                (x + c) as f64,
                (y + r as i64) as f64,
                glyph(ch),
                level,
            ));
        }
    }
}

fn mirrored(c: char) -> char {
    match c {
        '/' => '\\',
        '\\' => '/',
        '<' => '>',
        '>' => '<',
        '`' => '\'',
        c => c,
    }
}

fn glyph(c: char) -> u8 {
    GLYPHS.iter().position(|&g| g == c).unwrap_or(0) as u8
}

/// Whether the focal group is on the left, so a moment goes to the right.
fn group_left(ctx: &Ctx) -> bool {
    ctx.group_cx < ctx.co.w * 0.5
}

/// The roomiest place in the sky for something `half` columns either side:
/// its middle column and how many rows are free above the land there, the
/// far side from the group first. `group_top` is the group's first row (0
/// keeps whatever it is off the group's columns altogether).
fn open_sky(ctx: &Ctx, sky: &[f64], half: i64, want: i64, group_top: i64) -> (i64, i64) {
    let cols = i64::from(ctx.cols);
    let g0 = ctx.co.col_of(f64::from(ctx.gx0)) - 3;
    let g1 = ctx.co.col_of(f64::from(ctx.gx1)) + 3;
    let free: Vec<i64> = (0..cols)
        .map(|c| {
            let land = sky[c as usize].min(ctx.horizon);
            let row = layers::row_at(ctx, land);
            if (g0..=g1).contains(&c) {
                row.min(group_top - 4)
            } else {
                row
            }
        })
        .collect();
    let mut best = (i64::MIN, cols / 2, 0);
    let (lo, hi) = (half + 2, cols - half - 3);
    let mut c = lo.min(cols / 2);
    while c <= hi.max(cols / 2) {
        let room = free[(c - half).max(0) as usize..=(c + half).min(cols - 1) as usize]
            .iter()
            .copied()
            .min()
            .unwrap_or(0);
        // A third of the way in from the far side, all else being equal.
        let third = if group_left(ctx) { 0.7 } else { 0.3 };
        let off = ((c as f64 / cols as f64 - third).abs() * 40.0) as i64;
        let score = room.min(want) * 100 - off;
        if score > best.0 {
            best = (score, c, room);
        }
        c += 2;
    }
    (best.1, best.2)
}

/// The emitter for the recipe's moment, if it is one made of particles and
/// shows at this time of day. `group_top` is the focal group's first row.
pub(crate) fn emitter(ctx: &Ctx, sky: &[f64], group_top: i64) -> Option<Emitter> {
    let m = moment(&ctx.recipe.moment)?;
    if !m.suits(ctx.recipe, ctx.tod) {
        return None;
    }
    let seed = hash_label(ctx.terrain, "moment");
    let (kind, at, drops) = match m.id {
        "comet" => comet(ctx, sky, group_top, seed),
        "whale" => whale(ctx, sky, seed),
        "dragon" => dragon(ctx, sky, group_top, seed),
        "saucer" => saucer(ctx, sky, seed),
        "eclipse" => eclipse(ctx, sky, group_top),
        _ => return None,
    };
    let g = &ctx.co.g;
    let middle =
        |at: i64, cell: u32, origin: u32| f64::from(origin) + (at as f64 + 0.5) * f64::from(cell);
    Some(Emitter {
        kind: EmitterKind::Moment(kind),
        origin_x: middle(at.0, g.cell_w, g.origin_x),
        origin_y: middle(at.1, g.cell_h, g.origin_y),
        unit: ctx.unit,
        intensity: 1.0,
        embers: Vec::new(),
        drops,
        // Places are in cells.
        size: (f64::from(g.cell_w), f64::from(g.cell_h)),
        pace: crate::particles::CALM_PACE,
    })
}

type Made = (MomentKind, (i64, i64), Vec<Drop>);

/// A comet: a bright head low in the clear sky and two tails streaming up
/// and away from it, a broad glowing one and a thin pale one.
fn comet(ctx: &Ctx, sky: &[f64], group_top: i64, seed: u64) -> Made {
    let mut rng = Rng::stream(seed, "comet");
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let long = ctx.sized(44.0).max(10) as f64;
    // (The tail leans back over the middle of the screen.)
    let way = if group_left(ctx) { -1.0 } else { 1.0 };
    let (col, room) = open_sky(ctx, sky, ctx.sized(8.0).max(3), ctx.sized(52.0), group_top);
    let row = (room - ctx.sized(10.0).max(3)).clamp(2, ctx.sized(34.0).max(6));
    let mut out = Vec::new();
    for (count, lean, spread, part) in [(190, 0.52, 0.13, STREAM), (70, 0.74, 0.03, PALE)] {
        for _ in 0..count {
            let reach = long * rng.range_f64(0.55, 1.0);
            let off = (rng.unit() - 0.5) + (rng.unit() - 0.5);
            let angle = lean + off * spread;
            out.push(Drop {
                phase: rng.unit(),
                sway: way * cos(angle) * reach * wide,
                fall: -sin(angle) * reach,
                cycles: rng.range_u32(1, 2),
                ..mark(
                    part,
                    off * 1.6,
                    off * 0.5,
                    id('*'),
                    rng.range_u32(4, 6) as u8,
                )
            });
        }
    }
    for (x, y, c, level) in [
        (-1, 0, 'O', 6),
        (0, 0, '@', 6),
        (1, 0, 'O', 6),
        (-2, 0, '-', 5),
        (2, 0, '-', 5),
        (0, -1, '*', 6),
        (0, 1, '*', 6),
        (-1, -1, '.', 5),
        (1, 1, '.', 5),
        (1, -1, '.', 5),
        (-1, 1, '.', 5),
    ] {
        out.push(mark(LAMP, f64::from(x), f64::from(y), glyph(c), level));
    }
    (MomentKind::Comet, (col, row), out)
}

/// The whale, looking right: its last line is under the water, the line
/// above it at the surface.
const WHALE: [&str; 9] = [
    " __      __                                ",
    " \\ '.__.' /                                ",
    "  '._  _.'          ___..------..___       ",
    "     \\ \\       _.--' . : . : . : .  '--._  ",
    "      \\ '-._.-' : . : . : . : . : . : .  '. ",
    "       \\: . : . : . : . : . : . : . :  o  :",
    "        '-. : . : . : . : . : . : . ______/",
    "           '-.=================-'-'-'      ",
    "              '-==========--'              ",
];
/// Its blowhole, in the figure.
const BLOWHOLE: (i64, i64) = (31, 1);

/// A whale at the surface some way out, rising and sinking a little, its
/// breath going up now and then.
fn whale(ctx: &Ctx, sky: &[f64], seed: u64) -> Made {
    let mut rng = Rng::stream(seed, "whale");
    let right = group_left(ctx);
    let wide = WHALE.iter().map(|l| l.len()).max().unwrap_or(0) as i64;
    let sea = crate::terrain::sea_line(&ctx.recipe.archetype, ctx).unwrap_or(ctx.horizon);
    let first = layers::row_at(ctx, sea);
    // Where the view out to sea is widest, a little in front of the sea line.
    let half = wide / 2;
    let (col, _) = open_sky(ctx, sky, half, first, 0);
    let row = first + ctx.scaled(7.0).max(2);
    let mut out = Vec::new();
    // Its head toward the group, and the surface at row 0.
    let (x0, y0) = (-half, -(WHALE.len() as i64 - 2));
    figure(&mut out, &WHALE, (x0, y0), right, 5);
    let hole = if right {
        wide - 1 - BLOWHOLE.0
    } else {
        BLOWHOLE.0
    };
    let (hx, hy) = ((x0 + hole) as f64, (y0 + BLOWHOLE.1) as f64);
    for _ in 0..44 {
        let side = rng.range_f64(-1.0, 1.0);
        out.push(Drop {
            sway: side * 7.0,
            fall: -rng.range_f64(4.0, 8.0),
            // Together, over the first part of the breath.
            phase: rng.range_f64(0.0, 0.28),
            ..mark(
                PALE,
                hx,
                hy,
                *rng.choose(&[id('\''), id('.'), id(':'), id('*')]),
                5,
            )
        });
    }
    // The water broken round it.
    for _ in 0..26 {
        let x = rng.range_f64(-1.15, 1.15) * half as f64;
        out.push(Drop {
            phase: rng.unit(),
            cycles: 1,
            ..mark(
                LAMP,
                x,
                rng.range_f64(0.0, 2.4),
                *rng.choose(&[id('~'), id('-')]),
                4,
            )
        });
    }
    (MomentKind::Whale, (col, row), out)
}

/// The dragon's head, looking right; the neck joins at the left.
const HEAD: [&str; 6] = [
    "  _\\\\_     ",
    "_/%%\\\\'-.  ",
    "%%%%%o%%%'-.",
    "%%%%%%%%%%%>",
    "%%%/'vvv--' ",
    " \\\\~~       ",
];

/// A long dragon swimming through the air, in waves from head to tail, a
/// little fire on its breath.
fn dragon(ctx: &Ctx, sky: &[f64], group_top: i64, seed: u64) -> Made {
    let mut rng = Rng::stream(seed, "dragon");
    let long = (ctx.sized(70.0)).clamp(18, 84);
    let half = (long + HEAD[2].len() as i64) / 2;
    let (col, room) = open_sky(ctx, sky, half, ctx.sized(44.0), group_top);
    let amp = ctx.sized(6.5).max(1) as f64;
    let row = (room / 2).clamp(amp as i64 + 5, (room - amp as i64 - 4).max(amp as i64 + 5));
    // It looks toward the group.
    let flip = group_left(ctx);
    let way = if flip { -1.0 } else { 1.0 };
    let mut out = Vec::new();
    let wave = |s: f64| amp * (0.3 + 0.7 * (1.0 - s)) * clamp01(s * 6.0 + 0.3);
    // (Head first, `s` from 0 at the neck to 1 at the tip of the tail.)
    for i in 0..long {
        let s = i as f64 / long as f64;
        let x = way * ((long / 2 - i) as f64);
        let thick = (3.4 * pow(1.0 - s, 0.55) + 0.4).round().max(1.0) as i64;
        let mut push = |dy: i64, glyph: u8, level: u8| {
            out.push(Drop {
                phase: s,
                sway: wave(s),
                fall: dy as f64,
                ..mark(BODY, x, 0.0, glyph, level)
            });
        };
        for v in 0..thick {
            let scales = [id('%'), id('#'), id('%'), id('x')];
            let g = match v {
                v if v == thick - 1 && thick > 1 => id('='),
                v => scales[(i + 2 * v).rem_euclid(4) as usize],
            };
            push(v, g, if v == thick - 1 { 4 } else { 5 });
        }
        // Spines down its back, legs in two places, a tuft at the end.
        if i % 3 == 0 && s < 0.86 {
            push(-1, id('^'), 4);
        }
        let leg = [0.2, 0.24, 0.58, 0.62]
            .iter()
            .any(|&l| i == (l * long as f64) as i64);
        if leg {
            push(thick, id(if flip { '/' } else { '\\' }), 5);
            push(thick + 1, id('v'), 4);
        }
    }
    for k in 1..=5i64 {
        for dy in [-k / 2, k / 3] {
            out.push(Drop {
                phase: 1.0,
                sway: wave(1.0),
                fall: dy as f64,
                ..mark(BODY, -way * (long / 2 + k) as f64, 0.0, id('~'), 4)
            });
        }
    }
    let from = out.len();
    figure(&mut out, &HEAD, (0, -2), flip, 6);
    let neck = way * (long / 2 + 1) as f64;
    let shift = if flip {
        neck - (HEAD[2].len() as f64 - 1.0)
    } else {
        neck
    };
    for d in &mut out[from..] {
        // The head goes up and down with the neck it is on.
        d.x0 += shift;
        d.fall = d.y0;
        d.y0 = 0.0;
        d.sway = wave(0.0);
    }
    let mouth = neck + way * HEAD[2].len() as f64;
    for _ in 0..34 {
        out.push(Drop {
            phase: rng.range_f64(0.0, 0.12),
            sway: way * rng.range_f64(5.0, 15.0),
            fall: rng.range_f64(-1.5, 3.0),
            ..mark(STREAM, mouth, 1.0, id('*'), rng.range_u32(4, 6) as u8)
        });
    }
    (MomentKind::Dragon, (col, row), out)
}

const SAUCER: [&str; 5] = [
    "       _.-'''-._       ",
    "     .'  .   :  '.     ",
    " _.-'=============='-._ ",
    "<=======================>",
    "  ''-._____________.-'' ",
];

/// A saucer hanging over the land, lamps chasing round its rim, a faint
/// beam down to the ground.
fn saucer(ctx: &Ctx, sky: &[f64], seed: u64) -> Made {
    let mut rng = Rng::stream(seed, "saucer");
    let wide = SAUCER[3].len() as i64;
    let (col, room) = open_sky(ctx, sky, wide / 2 + 2, ctx.sized(50.0), 0);
    let row = (room - ctx.sized(20.0).max(6)).clamp(4, ctx.sized(40.0).max(5));
    let mut out = Vec::new();
    figure(&mut out, &SAUCER, (-(wide / 2), -3), false, 5);
    for i in 0..6 {
        let x = -10 + 4 * i;
        out.push(Drop {
            cycles: i as u32,
            ..mark(LAMP, x as f64, 0.0, id('O'), 6)
        });
    }
    let ground = layers::row_at(ctx, sky[col as usize].min(ctx.horizon)) - row;
    for _ in 0..90 {
        let off = rng.range_f64(-1.0, 1.0);
        out.push(Drop {
            phase: rng.unit(),
            // Drawn in and up: from wide on the ground to the hatch.
            sway: off * -6.0,
            fall: -(ground as f64 - 2.0),
            cycles: 1,
            ..mark(
                STREAM,
                off * 9.0,
                ground as f64,
                *rng.choose(&[id(':'), id('\''), id('.'), id('|')]),
                3,
            )
        });
    }
    (MomentKind::Saucer, (col, row), out)
}

/// How big the eclipsed sun is, in rows (its radius).
fn sun_rows(ctx: &Ctx) -> f64 {
    ctx.sized(8.0).max(2) as f64
}

fn eclipse_at(ctx: &Ctx, sky: &[f64], group_top: i64) -> (i64, i64) {
    let r = sun_rows(ctx);
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let half = (r * 1.9 * wide) as i64;
    let (col, room) = open_sky(ctx, sky, half, ctx.sized(44.0), group_top);
    let least = (r * 1.8) as i64 + 1;
    (col, (room / 2).clamp(least, ctx.sized(30.0).max(least)))
}

/// The sun's corona round the moon: short rays all the way round, long ones
/// here and there, all shimmering.
fn eclipse(ctx: &Ctx, sky: &[f64], group_top: i64) -> Made {
    let at = eclipse_at(ctx, sky, group_top);
    let mut rng = Rng::stream(hash_label(ctx.terrain, "moment"), "eclipse");
    let r = sun_rows(ctx);
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let mut out = Vec::new();
    let rays = ((r * 7.0) as i64).clamp(16, 72);
    for i in 0..rays {
        let turn = i as f64 / rays as f64;
        let (dx, dy) = (cos(TAU * turn), sin(TAU * turn));
        let long = if i % 4 == 0 {
            rng.range_f64(0.5, 0.85)
        } else {
            rng.range_f64(0.14, 0.4)
        } * r;
        let steps = (long as i64).max(1);
        let phase = rng.unit();
        for k in 0..=steps {
            let d = r + 0.9 + k as f64;
            let out_by = k as f64 / (steps + 1) as f64;
            let glyph = match out_by {
                _ if k == 0 => id('*'),
                o if o < 0.5 => crate::terrain::strokes::slope_glyph(dx * wide, dy),
                o if o < 0.8 => id(':'),
                _ => id('.'),
            };
            out.push(Drop {
                phase,
                cycles: 1 + (i % 2) as u32,
                fall: out_by,
                ..mark(LAMP, dx * d * wide, dy * d, glyph, 6)
            });
        }
    }
    (MomentKind::Eclipse, at, out)
}

/// The eclipsed sun itself, painted once the scene's look is drawn: a dark
/// disc, whatever the sky behind it.
pub(crate) fn paint(ctx: &Ctx, cells: &mut [Cell], sky: &[f64], group_top: i64) {
    let Some(m) = moment(&ctx.recipe.moment) else {
        return;
    };
    if m.id != "eclipse" || !m.suits(ctx.recipe, ctx.tod) {
        return;
    }
    let (col, row) = eclipse_at(ctx, sky, group_top);
    let r = sun_rows(ctx);
    let wide = f64::from(ctx.co.g.cell_h) / f64::from(ctx.co.g.cell_w);
    let dark = if ctx.recipe.look == "dither" {
        DITHER[DITHER.len() - 1]
    } else {
        id('@')
    };
    let reach = (r * 1.9) as i64;
    for dy in -reach..=reach {
        for dx in -((reach as f64 * wide) as i64)..=(reach as f64 * wide) as i64 {
            let (c, y) = (col + dx, row + dy);
            if c < 0 || y < 0 || c >= i64::from(ctx.cols) || y >= i64::from(ctx.platform_row) {
                continue;
            }
            let (u, v) = (dx as f64 / (r * wide), dy as f64 / r);
            let d = (u * u + v * v).sqrt();
            let cell = &mut cells[ctx.idx(c as u32, y as u32)];
            if d <= 0.97 {
                *cell = Cell {
                    glyph: dark,
                    shade: shade_u8(0.9),
                };
            } else if d < 1.9 {
                // The sky pales round it, so the corona is seen.
                cell.shade = (f64::from(cell.shade) * (0.15 + 0.6 * (d - 1.0))).min(255.0) as u8;
                if cell.shade < 12 {
                    cell.glyph = EMPTY;
                }
            }
        }
    }
}

/// In the looks where the sky is all marks itself: clears it round
/// wherever a moment's shape goes over the loop, so the shape is seen.
pub(crate) fn clear_way(ctx: &Ctx, cells: &mut [Cell], e: &Emitter) {
    let EmitterKind::Moment(kind) = e.kind else {
        return;
    };
    if ctx.recipe.look == "line" || kind == MomentKind::Eclipse {
        return;
    }
    let g = &ctx.co.g;
    let (cols, rows) = (i64::from(ctx.cols), i64::from(ctx.rows));
    let mut near = vec![0u8; cells.len()];
    let solid = |d: &&Drop| match kind {
        MomentKind::Comet => d.phase < 0.5 || d.wraps == LAMP,
        _ => d.wraps == BODY,
    };
    for d in e.drops.iter().filter(solid) {
        for t in (0..LOOP_MS).step_by(500) {
            let Some((x, y, ..)) = state(kind, d, t) else {
                continue;
            };
            let col = ((e.origin_x + x * e.size.0 - f64::from(g.origin_x)) / e.size.0) as i64;
            let row = ((e.origin_y + y * e.size.1 - f64::from(g.origin_y)) / e.size.1) as i64;
            for dr in -2..=2i64 {
                for dc in -4..=4i64 {
                    let (c, r) = (col + dc, row + dr);
                    if (0..cols).contains(&c) && (0..rows).contains(&r) {
                        let close = 2 * u8::from(dr.abs() < 2 && dc.abs() < 3);
                        let n = &mut near[ctx.idx(c as u32, r as u32)];
                        *n = (*n).max(1 + close);
                    }
                }
            }
        }
    }
    for (i, (cell, n)) in cells.iter_mut().zip(near).enumerate() {
        // Gone beside it, thinned out at the rim.
        if n > 1 || (n == 1 && i % 2 == 0) {
            *cell = Cell::default();
        }
    }
}

/// Where a mark is at `t`, in cells from the origin, with its glyph, level
/// and whether it is drawn in ink; `None` while it isn't showing.
pub(crate) fn state(kind: MomentKind, d: &Drop, t_ms: u64) -> Option<(f64, f64, u8, u8, bool)> {
    let u = (t_ms % LOOP_MS) as f64 / LOOP_MS as f64;
    let wave = |cycles: f64, phase: f64| sin(TAU * (cycles * u + phase));
    // Flying off from `from`, `k` times a loop: its place and how far along.
    let stream = |k: f64| {
        let p = frac(k * u + d.phase);
        (d.x0 + d.sway * p, d.y0 + d.fall * p, p)
    };
    let fading = |p: f64| -> u8 { (f64::from(d.level) * pow(1.0 - p, 0.8)).round() as u8 };
    let (x, y, glyph, level, ink) = match (kind, d.wraps) {
        (MomentKind::Comet, LAMP) => {
            let level = if wave(3.0, d.x0 * 0.3) > 0.8 {
                d.level - 1
            } else {
                d.level
            };
            (d.x0, d.y0, d.glyph, level, false)
        }
        (MomentKind::Comet, part) => {
            let (x, y, p) = stream(f64::from(d.cycles));
            let glyph = match p {
                p if p < 0.22 => id('*'),
                p if p < 0.45 => id('+'),
                p if p < 0.7 => id(':'),
                _ => id('.'),
            };
            (x, y, glyph, fading(p), part == PALE)
        }
        (MomentKind::Whale, BODY) => {
            // Up and down with the swell; under the water it isn't seen.
            let y = d.y0 + 0.5 + 0.9 * wave(1.0, 0.0);
            if y >= 0.5 {
                return None;
            }
            (d.x0, y, d.glyph, d.level, true)
        }
        (MomentKind::Whale, LAMP) => {
            let level = (f64::from(d.level) * (0.6 + 0.4 * wave(2.0, d.phase))).round() as u8;
            (d.x0 + 0.8 * wave(1.0, d.phase), d.y0, d.glyph, level, true)
        }
        (MomentKind::Whale, _) => {
            // One long breath a loop: up, out and down again.
            let p = (u - d.phase) / 0.34;
            if !(0.0..1.0).contains(&p) {
                return None;
            }
            let y = d.y0 + 0.5 + 0.9 * wave(1.0, 0.0) + d.fall * 4.0 * p * (1.0 - 0.8 * p);
            (d.x0 + d.sway * p * p, y, d.glyph, fading(p * 0.8), true)
        }
        (MomentKind::Dragon, part) => {
            // The wave runs from its head to its tail; all of it drifts.
            let (along, high) = (3.0 * wave(1.0, 0.0), 1.2 * wave(1.0, 0.25));
            if part == STREAM {
                let p = (u - d.phase) / 0.16;
                if !(0.0..1.0).contains(&p) {
                    return None;
                }
                let g = [id('*'), id('+'), id('o'), id('.')][((p * 4.0) as usize).min(3)];
                let (x, y) = (d.x0 + d.sway * p, d.y0 + d.fall * p);
                return Some((x + along, y + high + neck_lift(u), g, fading(p), false));
            }
            let y = d.y0 + d.fall + d.sway * sin(TAU * (1.5 * d.phase - 2.0 * u)) + high;
            (d.x0 + along, y, d.glyph, d.level, true)
        }
        (MomentKind::Saucer, part) => {
            let (sx, sy) = (2.5 * wave(1.0, 0.0), 0.8 * wave(2.0, 0.1));
            match part {
                LAMP => {
                    let on = (u * 24.0) as u32 % 3 == d.cycles % 3;
                    (d.x0 + sx, d.y0 + sy, d.glyph, if on { 6 } else { 2 }, false)
                }
                STREAM => {
                    let (x, y, p) = stream(f64::from(d.cycles));
                    // Thin where it lands, gone into the hatch.
                    let fade = (p * 5.0).min((1.0 - p) * 5.0).min(1.0);
                    let level = (f64::from(d.level) * fade).round() as u8;
                    (x + sx, y + sy * p, d.glyph, level, false)
                }
                _ => (d.x0 + sx, d.y0 + sy, d.glyph, d.level, true),
            }
        }
        (MomentKind::Eclipse, _) => {
            let shimmer = 0.75 + 0.25 * wave(f64::from(d.cycles), d.phase + 0.3 * d.fall);
            let level = f64::from(d.level) * (1.0 - 0.55 * d.fall) * shimmer;
            (d.x0, d.y0, d.glyph, level.round() as u8, false)
        }
    };
    (level > 0).then_some((x, y, glyph, level.min(6), ink))
}

/// How far the dragon's neck is up or down (its breath starts there).
fn neck_lift(u: f64) -> f64 {
    -2.0 * sin(TAU * 2.0 * u)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archetype::archetype;
    use crate::build::{BuildOptions, build};
    use crate::compose::compose;
    use crate::palette::Theme;
    use crate::recipe::{Aspect, ContentContext};

    /// A scene with the moment in it, in a landscape it suits.
    fn scene(m: &Moment, land: &str, size: (u32, u32)) -> Option<(SceneRecipe, Theme)> {
        let ctx = ContentContext {
            enabled_archetypes: vec![land.to_string()],
            ..ContentContext::default()
        };
        (0..60).find_map(|seed| {
            let mut r = compose(seed, Aspect::from_size(size.0, size.1), &ctx);
            r.moment = m.id.to_string();
            [Theme::Dark, Theme::Light]
                .into_iter()
                .find(|&t| r.tod_for(t).is_some_and(|tod| m.suits(&r, tod)))
                .map(|t| (r, t))
        })
    }

    #[test]
    fn landscapes_exist() {
        for m in &MOMENTS {
            for l in m.landscapes {
                assert!(archetype(l).is_some(), "{}: {l}", m.id);
            }
        }
    }

    #[test]
    fn every_moment_shows_all_the_time_wherever_it_can_happen() {
        for m in &MOMENTS {
            for land in m.landscapes {
                for size in [(1920, 1080), (1080, 1920), (640, 360)] {
                    let Some((r, theme)) = scene(m, land, size) else {
                        panic!("no scene for a {} in {land}", m.id);
                    };
                    let opts = BuildOptions {
                        width: size.0,
                        height: size.1,
                        theme,
                        buddy: true,
                    };
                    let g = build(&r, &opts).unwrap();
                    if m.id == "fox" {
                        let fox = g
                            .props
                            .iter()
                            .filter(|p| p.kind == crate::graph::SpriteKind::Fox);
                        assert_eq!(fox.count(), 1, "{land}");
                        continue;
                    }
                    let e = g
                        .emitters
                        .iter()
                        .find(|e| matches!(e.kind, EmitterKind::Moment(_)))
                        .unwrap_or_else(|| panic!("no {} in {land}", m.id));
                    assert!(e.is_sound() && e.drops.len() < 700, "{}", e.drops.len());
                    for t in (0..LOOP_MS).step_by(500) {
                        let on = e.sample(t).into_iter().filter(|p| {
                            (0.0..f64::from(size.0)).contains(&p.x)
                                && (0.0..f64::from(size.1)).contains(&p.y)
                        });
                        let n = on.count();
                        assert!(n > 25, "{} in {land} {size:?} at {t}: {n} marks", m.id);
                    }
                    assert_eq!(e.sample(1234), e.sample(1234 + LOOP_MS), "{}", m.id);
                }
            }
        }
    }

    #[test]
    fn they_are_rare_and_every_kind_comes_up() {
        // Every seed of a run, split over threads: it's a lot of scenes.
        const PARTS: u64 = 12;
        let n = 12_000u64;
        let part = |k: u64| {
            let ctx = ContentContext::default();
            let mut found = Vec::new();
            for seed in (k..n).step_by(PARTS as usize) {
                let r = compose(seed, Aspect::from_size(1920, 1080), &ctx);
                if !r.moment.is_empty() {
                    let m = moment(&r.moment).expect("a known moment");
                    let times = [r.light_tod, r.dark_tod];
                    assert!(times.into_iter().flatten().any(|t| m.suits(&r, t)));
                    found.push(m.id);
                }
            }
            found
        };
        let mut seen = std::collections::BTreeMap::new();
        std::thread::scope(|s| {
            let parts: Vec<_> = (0..PARTS).map(|k| s.spawn(move || part(k))).collect();
            for id in parts.into_iter().flat_map(|p| p.join().expect("a part")) {
                *seen.entry(id).or_insert(0u64) += 1;
            }
        });
        let total: u64 = seen.values().sum();
        println!("{total} in {n}: {seen:?}");
        assert!(
            (n / 300..=n / 140).contains(&total),
            "one scene in {}",
            n / total.max(1)
        );
        assert_eq!(seen.len(), MOMENTS.len(), "{seen:?}");
    }

    #[test]
    fn a_scene_without_one_says_nothing_about_it() {
        let r = compose(1, Aspect::from_size(1920, 1080), &ContentContext::default());
        assert!(r.moment.is_empty());
        assert!(!r.to_json().contains("moment"));
    }
}
