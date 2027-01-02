//! Random scenes, played hard, to find what breaks: for each one, at a
//! random size,
//!
//! - nothing panics, and the recipe comes back the same from its file;
//! - every frame made from the last one equals the full frame, and the
//!   rectangles it reports cover what changed, whole and in views;
//! - loops have no seam;
//! - the group stands on the ground, on screen, and keeps its place in the
//!   other theme, as the land does;
//! - without Clawd the land is the same;
//! - the next scene comes after it without a jump, however it leaves, and
//!   also when another one comes in the middle of that;
//! - saved and loaded, it plays the same.
//!
//! Draws nothing on screen. Everything follows from the number, so a failure
//! names the one to call back:
//! `cargo run -p clairlune-live --example soak --release -- SECONDS [NUMBER]`
//! (with SECONDS 0 only that scene, after its recipe).

use clairlune_live::{Leaving, Player};
use clairlune_render::clock::Clock;
use clairlune_render::{IndexedImage, PixelRect, ScenePackage};
use clairlune_scene::archetype::{ARCHETYPE_INFO, WEATHERS};
use clairlune_scene::moments::MOMENTS;
use clairlune_scene::recipe::{LOOKS, ZOOMS};
use clairlune_scene::{
    Aspect, BuildOptions, ContentContext, SceneGraph, SceneRecipe, SpriteKind, Theme, build,
    compose,
};
use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// SplitMix64.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, one_in: u64) -> bool {
        self.below(one_in) == 0
    }
    fn between(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.below(u64::from(hi - lo) + 1) as u32
    }
    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len() as u64) as usize]
    }
}

const SIZES: [(u32, u32); 14] = [
    (160, 90),
    (320, 180),
    (480, 270),
    (640, 360),
    (1280, 720),
    (840, 360),
    (1280, 360),
    (1720, 480),
    (270, 480),
    (200, 900),
    (400, 300),
    (512, 512),
    (1999, 97),
    (161, 1001),
];

fn scene(d: &mut Dice) -> (SceneRecipe, u32, u32) {
    let (w, h) = if d.chance(3) {
        (d.between(160, 1100), d.between(90, 800))
    } else {
        *d.pick(&SIZES)
    };
    let some = |d: &mut Dice, all: &[&str]| -> Vec<String> {
        if d.chance(4) {
            return all.iter().map(|s| s.to_string()).collect();
        }
        vec![d.pick(all).to_string()]
    };
    let mut ctx = ContentContext {
        enabled_looks: some(d, &LOOKS),
        enabled_zooms: some(d, &ZOOMS),
        enabled_palettes: some(d, &clairlune_scene::palette::PALETTES),
        enabled_letters: some(d, &clairlune_scene::glyphs::LETTERS),
        contrast: "vary".into(),
        ..ContentContext::default()
    };
    // Every landscape as often as the others, whatever it may host.
    ctx.enabled_archetypes = vec![d.pick(&ARCHETYPE_INFO).id.to_string()];
    if d.chance(3) {
        ctx.enabled_weather = vec![d.pick(&WEATHERS).to_string()];
    }
    if d.chance(3) {
        ctx.theme = Some(*d.pick(&[Theme::Light, Theme::Dark]));
    }
    let mut r = compose(d.next(), Aspect::from_size(w, h), &ctx);
    if d.chance(4) {
        let m = d.pick(&MOMENTS);
        if [r.light_tod, r.dark_tod]
            .into_iter()
            .flatten()
            .all(|t| m.suits(&r, t))
        {
            r.moment = m.id.into();
        }
    }
    (r, w, h)
}

fn crop(img: &IndexedImage, v: PixelRect) -> Vec<u8> {
    let w = img.width as usize;
    (v.y as usize..(v.y + v.h) as usize)
        .flat_map(|y| {
            let a = y * w + v.x as usize;
            img.pixels[a..a + v.w as usize].iter().copied()
        })
        .collect()
}

/// Every pixel that differs lies in one of the rects.
fn covered(w: u32, before: &[u8], after: &[u8], rects: &[PixelRect]) -> Result<(), String> {
    for (i, (a, b)) in before.iter().zip(after).enumerate() {
        if a != b {
            let (x, y) = (i as u32 % w, i as u32 / w);
            if !rects.iter().any(|r| r.contains(x, y)) {
                return Err(format!("pixel ({x}, {y}) changed outside the rects"));
            }
        }
    }
    Ok(())
}

/// The next moment to show: mostly a frame later, now and then a pause, a
/// jump, or a step back (the clock was set).
fn later(d: &mut Dice, t: u64, fps: u64) -> u64 {
    match d.below(40) {
        0 => t + d.below(3_600_000),
        1 => t.saturating_sub(d.below(20_000)),
        2 => t,
        3 => t + d.below(5_000),
        _ => t + 1000 / fps,
    }
}

fn standing(g: &SceneGraph, w: u32, h: u32) -> Result<(), String> {
    let flies = g.character.is_some_and(|t| t.flies());
    for s in &g.sprites_at(g.t_hero_ms) {
        let (r, b) = (s.x + s.width() as i32, s.y + s.height() as i32);
        if s.x < 0 || s.y < 0 || r > w as i32 || b > h as i32 {
            return Err(format!("{:?} off screen", s.kind));
        }
        if flies && s.kind == SpriteKind::Character {
            continue;
        }
        let ground = g
            .journey
            .as_ref()
            .and_then(|j| j.ground_at(g.grid.cell_w, g.grid.origin_x, g.t_hero_ms))
            .unwrap_or(g.ground_y);
        if b != ground {
            return Err(format!("{:?} not on the ground", s.kind));
        }
    }
    Ok(())
}

fn one(number: u64) -> Result<(), (String, String)> {
    let mut d = Dice(number);
    let (r, w, h) = scene(&mut d);
    let here = format!(
        "{} {} {} {} {} {:?} {:?} moment {:?} {w}x{h} seed {}",
        r.archetype,
        r.activity.as_deref().unwrap_or("-"),
        r.weather,
        r.look,
        r.zoom,
        r.palette,
        r.letters,
        r.moment,
        r.seed
    );
    let fail = |kind: &str, more: String| Err((kind.to_string(), format!("{here}: {more}")));

    if SceneRecipe::from_json(&r.to_json()).ok().as_ref() != Some(&r) {
        return fail("the recipe changes in its file", String::new());
    }
    let pkg = match ScenePackage::capture(&r, w, h) {
        Ok(p) => Arc::new(p),
        Err(e) => return fail("no scene", e.to_string()),
    };
    let opts = |theme, buddy| BuildOptions {
        width: w,
        height: h,
        theme,
        buddy,
    };
    let themes = pkg.themes();
    let graphs: Vec<SceneGraph> = themes
        .iter()
        .map(|&t| build(&r, &opts(t, true)).expect("builds"))
        .collect();
    for (g, t) in graphs.iter().zip(&themes) {
        if let Err(e) = standing(g, w, h) {
            return fail("the group is out of place", format!("{t:?}: {e}"));
        }
        let off = build(&r, &opts(*t, false)).expect("builds");
        if off.cells != g.cells || off.journey != g.journey {
            return fail("the land changes without Clawd", format!("{t:?}"));
        }
    }
    if let [a, b] = &graphs[..] {
        if a.grid != b.grid || a.ground_y != b.ground_y || a.sprites_at(0) != b.sprites_at(0) {
            return fail("the other theme moves the group", String::new());
        }
        if r.look == "line" {
            let cols = a.grid.cols as usize;
            let row = ((a.ground_y as u32 - a.grid.origin_y) / a.grid.cell_h) as usize;
            let n = (row * cols..a.cells.len())
                .filter(|&i| (a.cells[i].glyph != 0) != (b.cells[i].glyph != 0))
                .count();
            // (A lighthouse's beam may reach the ground, and water has the
            // night sky in it: a few cells.)
            if n * 100 > a.cells.len() - row * cols {
                return fail("the other theme changes the land", format!("{n} cells"));
            }
        }
    }

    let theme = *d.pick(&themes);
    let buddy = !d.chance(4);
    let hero = pkg.hero_ms(theme).expect("theme");
    let graph = pkg.graph(theme).expect("theme");
    let loop_ms = graph.journey.as_ref().map_or(graph.loop_ms, |j| j.loop_ms);

    // The whole frame, step by step.
    let clock = *d.pick(&[Clock::Live, Clock::Smooth, Clock::Loop(loop_ms)]);
    let fps = *d.pick(&[1, 8, 12, 24, 60]);
    let mut live = pkg.incremental(theme).expect("theme");
    let mut last = live.image().clone();
    let mut t = if d.chance(3) {
        d.below(90_000_000)
    } else {
        hero
    };
    for _ in 0..30 {
        let rects = pkg
            .advance(&mut live, theme, buddy, t, clock)
            .expect("theme");
        let (full, _) = pkg.frame(theme, buddy, t, clock).expect("theme");
        let at = format!("{theme:?} buddy {buddy} {clock:?} t {t}");
        if *live.image() != full {
            return fail("a live frame isn't the full one", at);
        }
        if let Err(e) = covered(w, &last.pixels, &full.pixels, &rects) {
            return fail("a change isn't reported", format!("{at}: {e}"));
        }
        last = full;
        t = later(&mut d, t, fps);
    }

    // The loop.
    let t = d.below(loop_ms);
    for (clock, buddy, what) in [
        (Clock::Loop(loop_ms), true, "with Clawd"),
        (Clock::Live, false, "the land"),
    ] {
        let a = pkg.frame(theme, buddy, t, clock).expect("theme");
        let b = pkg.frame(theme, buddy, t + loop_ms, clock).expect("theme");
        if a.0 != b.0 {
            return fail("the loop has a seam", format!("{what}, {theme:?} t {t}"));
        }
    }

    // One scene over several screens.
    if d.chance(2) {
        let n = d.between(2, 3);
        let views: Vec<PixelRect> = (0..n)
            .map(|_| {
                let (vw, vh) = (d.between(1, w), d.between(1, h));
                PixelRect {
                    x: d.between(0, w - vw),
                    y: d.between(0, h - vh),
                    w: vw,
                    h: vh,
                }
            })
            .collect();
        let first = Player::new_view(pkg.clone(), theme, buddy, views[0]).expect("inside");
        let mut players = vec![first];
        for v in &views[1..] {
            players.push(players[0].with_view(*v).expect("inside"));
        }
        let smooth = d.chance(2);
        let clock = if smooth { Clock::Smooth } else { Clock::Live };
        for p in &mut players {
            p.set_smooth(smooth);
        }
        let mut shown: Vec<Vec<u8>> = players.iter().map(|p| p.image().pixels.clone()).collect();
        let mut t = hero;
        for _ in 0..14 {
            let (full, _) = pkg.frame(theme, buddy, t, clock).expect("theme");
            for (k, p) in players.iter_mut().enumerate() {
                // A covered screen sits a frame out.
                if d.chance(6) {
                    continue;
                }
                let rects = p.advance(t);
                let want = crop(&full, views[k]);
                let at = format!("view {k} {:?} {theme:?} {clock:?} t {t}", views[k]);
                if p.image().pixels != want {
                    return fail("a screen's part isn't the scene's", at);
                }
                if let Err(e) = covered(views[k].w, &shown[k], &want, &rects) {
                    return fail("a change isn't reported to a screen", format!("{at}: {e}"));
                }
                shown[k] = want;
            }
            t = later(&mut d, t, fps);
        }
    }

    // Other scenes come after it, the last one to the end.
    if d.chance(2) {
        let mut shown = Player::new(pkg.clone(), theme, buddy).expect("theme");
        shown.set_smooth(d.chance(2));
        shown.advance(later(&mut d, hero, fps));
        let screen = |p: &Player| -> Vec<u32> {
            let colors = p.colors();
            let all = p.image().pixels.iter();
            all.map(|&i| colors[usize::from(i)]).collect()
        };
        let comes = d.between(1, 3);
        for n in 1..=comes {
            let leaving = *d.pick(&[
                Leaving::Fall,
                Leaving::Scatter,
                Leaving::Blow,
                Leaving::Stay,
            ]);
            let (mut other, _, _) = scene(&mut d);
            other.aspect = r.aspect;
            let other = match ScenePackage::capture(&other, w, h) {
                Ok(p) => Arc::new(p),
                Err(e) => return fail("no scene", e.to_string()),
            };
            let theme = *d.pick(&other.themes());
            let mut new = Player::new(other.clone(), theme, buddy).expect("theme");
            new.set_smooth(d.chance(2));
            new.advance(other.hero_ms(theme).expect("theme"));
            let (before, still) = (screen(&shown), screen(&new));
            new.come_after(&shown, leaving, d.next());
            let at = format!(
                "{leaving:?} to {} {theme:?}, {n} of {comes}",
                other.recipe.seed
            );
            if screen(&new) != before {
                return fail("a change begins with a jump", at);
            }
            let (mut last, mut ms) = (before, 0);
            let end = Player::change_ms(leaving);
            let until = if n == comes { end } else { d.below(end) };
            loop {
                let rects = new.step_change(ms).expect("changing");
                let now = screen(&new);
                let differs = last.iter().zip(&now).enumerate().find(|(i, (a, b))| {
                    let (x, y) = (*i as u32 % w, *i as u32 / w);
                    a != b && !rects.iter().any(|r| r.contains(x, y))
                });
                if let Some((i, _)) = differs {
                    return fail(
                        "a change leaves a spot",
                        format!("{at}: pixel {i} at {ms} ms"),
                    );
                }
                last = now;
                if ms >= until {
                    break;
                }
                ms = (ms + 1 + d.below(400)).min(until);
            }
            if n == comes && last != still {
                return fail("a change doesn't end as the next scene", at);
            }
            shown = new;
        }
    }

    // Saved and loaded.
    if d.chance(4) {
        let dir =
            std::env::temp_dir().join(format!("clairlune-soak-{}-{number}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let back = pkg
            .save(&dir)
            .map_err(|e| e.to_string())
            .and_then(|_| ScenePackage::load(&dir).map_err(|e| e.to_string()));
        let _ = std::fs::remove_dir_all(&dir);
        let back = match back {
            Ok(b) => b,
            Err(e) => return fail("it doesn't come back from its file", e),
        };
        for t in [0, hero, d.below(10_000_000)] {
            for clock in [Clock::Live, Clock::Loop(loop_ms)] {
                let a = pkg.frame(theme, buddy, t, clock).expect("theme");
                let b = back.frame(theme, buddy, t, clock);
                if b.is_none_or(|b| a.0 != b.0 || a.1 != b.1) {
                    return fail("saved, it plays another way", format!("{theme:?} t {t}"));
                }
            }
        }
    }
    Ok(())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(60);
    let first: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(1);
    let threads = match std::thread::available_parallelism() {
        Ok(n) if seconds > 0 => (n.get() / 2).max(1),
        _ => 1,
    };
    if seconds == 0 {
        println!("{}", scene(&mut Dice(first)).0.to_json());
    }
    let until = Instant::now() + Duration::from_secs(seconds);
    let next = AtomicU64::new(first);
    let wrong: Mutex<BTreeMap<String, (u64, u64, String)>> = Mutex::default();
    let place: &'static Mutex<HashMap<std::thread::ThreadId, String>> = Box::leak(Box::default());
    std::panic::set_hook(Box::new(move |p| {
        let at = p.location().map(|l| format!("{}:{}", l.file(), l.line()));
        let id = std::thread::current().id();
        let mut place = place.lock().unwrap_or_else(|e| e.into_inner());
        place.insert(id, format!("{} ({p})", at.unwrap_or_default()));
    }));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    let found = catch_unwind(AssertUnwindSafe(|| one(number)));
                    let (kind, more) = match found {
                        Ok(Ok(())) => (String::new(), String::new()),
                        Ok(Err(e)) => e,
                        Err(_) => {
                            let place = place.lock().unwrap_or_else(|e| e.into_inner());
                            let p = place.get(&std::thread::current().id());
                            let p = p.cloned().unwrap_or_default();
                            let (at, all) = p.split_once(' ').unwrap_or((&p, ""));
                            (format!("crashed at {at}"), all.to_string())
                        }
                    };
                    if !kind.is_empty() {
                        let mut wrong = wrong.lock().unwrap_or_else(|e| e.into_inner());
                        let w = wrong.entry(kind).or_insert((0, number, more.clone()));
                        w.0 += 1;
                        if number < w.1 {
                            (w.1, w.2) = (number, more);
                        }
                    }
                    if Instant::now() >= until {
                        break;
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap_or_else(|e| e.into_inner());
    println!(
        "{} scenes from {first}, {} kinds of trouble",
        next.into_inner() - first,
        wrong.len()
    );
    for (kind, (times, number, more)) in &wrong {
        println!("- {kind}: {times} times, first {number}: {more}");
    }
    if !wrong.is_empty() {
        std::process::exit(1);
    }
}
