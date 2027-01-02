//! `compose(seed, aspect, ctx) -> SceneRecipe`: sequential, seeded, weighted picks.
//!
//! The activity is picked first and constrains
//! every later pick: archetype, time of day per theme, weather and props. Each
//! subsystem draws from its own RNG stream, so adding a pick in one place never
//! shifts the draws of another. When no activity is eligible, the scene falls back
//! to an archetype-first composition with no character.

use crate::activity::{Activity, Catalog, MotionKind, builtin_catalog, int_weight};
use crate::archetype::{ARCHETYPE_INFO, ArchetypeInfo};
use crate::palette::{PALETTES, Theme, families_for, families_in};
use crate::recipe::{
    Aspect, CONTRASTS, Composition, ContentContext, GENERATOR_VERSION, LOOKS, PalettePick,
    SceneRecipe, TimeOfDay, ZOOMS,
};
use crate::rng::Rng;
use std::collections::BTreeMap;

/// Builds a recipe from the built-in activity catalog.
pub fn compose(seed: u64, aspect: Aspect, ctx: &ContentContext) -> SceneRecipe {
    compose_with(builtin_catalog(), seed, aspect, ctx)
}

/// Builds a recipe. Pure: same inputs, same recipe, on every platform.
pub fn compose_with(
    catalog: &Catalog,
    seed: u64,
    aspect: Aspect,
    ctx: &ContentContext,
) -> SceneRecipe {
    let archetypes: Vec<&'static ArchetypeInfo> = ARCHETYPE_INFO
        .iter()
        .filter(|a| a.implemented && ctx.enabled_archetypes.iter().any(|e| e == a.id))
        .collect();

    // Step 0: activity, among those with at least one archetype that fits.
    let eligible: Vec<(&Activity, Vec<&'static ArchetypeInfo>)> = catalog
        .activities
        .iter()
        .filter(|a| ctx.enabled_activities.contains(&a.id))
        // Shown in a known theme: only activities that happen in it.
        .filter(|a| match ctx.theme {
            Some(Theme::Light) => !a.times_in(&TimeOfDay::LIGHT).is_empty(),
            Some(Theme::Dark) => !a.times_in(&TimeOfDay::DARK).is_empty(),
            None => true,
        })
        .filter_map(|a| {
            let fits: Vec<_> = archetypes
                .iter()
                .copied()
                .filter(|ar| a.fits(ar, &ctx.enabled_weather))
                .collect();
            (!fits.is_empty()).then_some((a, fits))
        })
        .collect();
    tracing::debug!(
        target: "clairlune_scene::compose",
        seed,
        candidates = ?eligible.iter().map(|(a, f)| (a.id.as_str(), f.len())).collect::<Vec<_>>(),
        "activity candidates (id, fitting archetypes)"
    );
    let spread = Spread::of(&eligible);
    let picked = pick_activity(seed, &eligible, &spread, ctx);
    if picked.is_none() {
        tracing::warn!(
            target: "clairlune_scene::compose",
            seed,
            "no eligible activity; archetype-first fallback without a character"
        );
    }

    // Step 1: archetype.
    let fallback = [&ARCHETYPE_INFO[0]];
    let candidates: &[&ArchetypeInfo] = match picked {
        Some((_, fits)) => fits,
        None if !archetypes.is_empty() => &archetypes,
        None => &fallback,
    };
    let archetype = pick_archetype(seed, candidates, &spread, ctx);

    // Step 2: one time of day per theme, from what the activity allows.
    let mut tod = Rng::stream(seed, "time_of_day");
    let (light_tod, dark_tod) = match picked {
        Some((a, _)) => (
            pick_opt(&mut tod, &a.times_in(&TimeOfDay::LIGHT)),
            pick_opt(&mut tod, &a.times_in(&TimeOfDay::DARK)),
        ),
        None => (
            Some(*tod.choose(&TimeOfDay::LIGHT)),
            Some(*tod.choose(&TimeOfDay::DARK)),
        ),
    };

    // Step 3: weather the activity, archetype and user all allow.
    let mut wx = Rng::stream(seed, "weather");
    let weather = match picked {
        Some((a, _)) => {
            pick_opt(&mut wx, &a.weathers_in(archetype, &ctx.enabled_weather)).unwrap_or("none")
        }
        None => "none",
    };

    let mut platform_rng = Rng::stream(seed, "platform");
    let platform = *platform_rng.choose(archetype.platforms);

    // Composition variables.
    let mut comp = Rng::stream(seed, "composition");
    let portrait = aspect.w < aspect.h;
    let horizon_pm = comp.range_u32(560, 700);
    // Rule-of-thirds lines are favoured over the centre. Portrait stays nearer the middle.
    let lines: [u32; 3] = if portrait {
        [420, 500, 580]
    } else {
        [333, 500, 667]
    };
    let focus_base = lines[comp.weighted_index(&[2, 1, 2])];
    let focus_x_pm = (focus_base as i32 + comp.range_i32(-30, 30)) as u32;
    let gap_pm = comp.range_u32(200, 340);
    // Below 1 the wall profile is convex: steep cliff faces, then a plateau.
    let shape_pow_pm = comp.range_u32(450, 850);
    let platform_margin_pm = comp.range_u32(12, 40);

    // Props and motion, from the activity.
    let mut props_rng = Rng::stream(seed, "props");
    let prop_left = props_rng.chance(1, 2);
    let mut motion = Rng::stream(seed, "motion");
    let (motion_speed_cc, pace_half_pm, fly_lift_pm) =
        match picked.map(|(a, _)| (&a.motion.kind, a.motion.speed_cells_per_s)) {
            Some((MotionKind::Pace, Some([lo, hi]))) => {
                let (lo, hi) = ((lo * 100.0).round() as u32, (hi * 100.0).round() as u32);
                (
                    motion.range_u32(lo, hi.max(lo)),
                    motion.range_u32(60, 140),
                    0,
                )
            }
            Some((MotionKind::Bob, Some([lo, hi]))) => {
                let (lo, hi) = ((lo * 100.0).round() as u32, (hi * 100.0).round() as u32);
                (motion.range_u32(lo, hi.max(lo)), 0, 0)
            }
            Some((MotionKind::Fly, Some([lo, hi]))) => {
                let (lo, hi) = ((lo * 100.0).round() as u32, (hi * 100.0).round() as u32);
                (
                    motion.range_u32(lo, hi.max(lo)),
                    0,
                    motion.range_u32(170, 270),
                )
            }
            _ => (0, 0, 0),
        };
    // A journey's pace: the ground underfoot goes by at about the walk's
    // own speed; the loop length follows from it at build time.
    let journey_pace_c = match picked.map(|(a, _)| (&a.motion.kind, a.motion.speed_cells_per_s)) {
        Some((MotionKind::Journey, Some([lo, hi]))) => {
            let (lo, hi) = ((lo * 100.0).round() as u32, (hi * 100.0).round() as u32);
            motion.range_u32(lo, hi.max(lo))
        }
        _ => 0,
    };
    // A journey's landmark, far behind the land going by (most have one).
    let landmark = if journey_pace_c > 0 {
        let options = crate::terrain::landmark::options(archetype.id);
        let mut lm = Rng::stream(seed, "landmark");
        if !options.is_empty() && lm.chance(5, 6) {
            lm.choose(options).to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // How it is drawn, from the looks allowed; the contrast, fixed or varied.
    let mut look_rng = Rng::stream(seed, "look");
    let looks: Vec<&str> = LOOKS
        .iter()
        .copied()
        .filter(|l| ctx.enabled_looks.iter().any(|e| e == l))
        .collect();
    let look = if looks.is_empty() {
        "line"
    } else {
        *look_rng.choose(&looks)
    };
    // How far back the camera stands, from the zooms allowed (its own
    // stream: nothing else about the scene changes with it).
    let zooms: Vec<&str> = ZOOMS
        .iter()
        .copied()
        .filter(|z| ctx.enabled_zooms.iter().any(|e| e == z))
        .collect();
    let zoom = match zooms.as_slice() {
        [] => "close",
        [only] => only,
        _ => *Rng::stream(seed, "zoom").choose(&zooms),
    };
    let contrast = match ctx.contrast.as_str() {
        "vary" => *look_rng.choose(&CONTRASTS),
        c if CONTRASTS.contains(&c) => c,
        _ => "normal",
    };

    // The palette, from those allowed (its own stream: the classic one picks
    // its families as it always has).
    let palettes: Vec<&str> = PALETTES
        .iter()
        .copied()
        .filter(|p| ctx.enabled_palettes.iter().any(|e| e == p))
        .collect();
    let palette = match palettes.as_slice() {
        [] => "classic",
        [only] => only,
        _ => *Rng::stream(seed, "palette_set").choose(&palettes),
    };
    let (light_family, dark_family) = if palette == "classic" {
        let mut pal = Rng::stream(seed, "palette");
        let light: Vec<_> = families_for(Theme::Light).collect();
        let dark: Vec<_> = families_for(Theme::Dark).collect();
        (
            pal.choose(&light).id.to_string(),
            pal.choose(&dark).id.to_string(),
        )
    } else {
        let first = |theme| {
            families_in(palette, theme)
                .next()
                .expect("every palette has a family per theme")
                .id
                .to_string()
        };
        (first(Theme::Light), first(Theme::Dark))
    };

    // The letter set, from those allowed (its own stream).
    let sets: Vec<&str> = crate::glyphs::LETTERS
        .iter()
        .copied()
        .filter(|l| ctx.enabled_letters.iter().any(|e| e == l))
        .collect();
    let letters = match sets.as_slice() {
        [] => "text",
        [only] => only,
        _ => *Rng::stream(seed, "letters").choose(&sets),
    };

    let mut recipe = SceneRecipe {
        generator_version: GENERATOR_VERSION,
        seed,
        aspect,
        content_ctx_hash: format!("{:016x}", ctx.hash()),
        activity: picked.map(|(a, _)| a.id.clone()),
        archetype: archetype.id.to_string(),
        light_tod,
        dark_tod,
        platform: platform.to_string(),
        props: picked
            .map(|(a, _)| a.props.keys().cloned().collect())
            .unwrap_or_default(),
        weather: weather.to_string(),
        composition: Composition {
            horizon_pm,
            focus_x_pm,
            gap_pm,
            shape_pow_pm,
            platform_margin_pm,
            cliff_layers: 3,
            prop_left,
            motion_speed_cc,
            pace_half_pm,
            fly_lift_pm,
            journey_ms: 0,
            journey_pace_c,
            landmark,
        },
        palette: PalettePick {
            light: light_family,
            dark: dark_family,
        },
        look: look.to_string(),
        contrast: contrast.to_string(),
        zoom: zoom.to_string(),
        letters: letters.to_string(),
        moment: String::new(),
    };
    // Once in a long while, something rare (its own stream, drawn last:
    // nothing else about the scene changes with it).
    let times: Vec<TimeOfDay> = match ctx.theme {
        Some(theme) => recipe.tod_for(theme).into_iter().collect(),
        None => light_tod.into_iter().chain(dark_tod).collect(),
    };
    if let Some(m) = crate::moments::pick(&recipe, &times) {
        recipe.moment = m.id.to_string();
    }
    log_composed(&recipe, eligible.len());
    recipe
}

/// One `info` line per composed scene, with everything needed to reproduce it.
fn log_composed(r: &SceneRecipe, eligible: usize) {
    if tracing::enabled!(target: "clairlune_scene::compose", tracing::Level::INFO) {
        tracing::info!(
            target: "clairlune_scene::compose",
            seed = r.seed,
            recipe_hash = %r.hash_hex(),
            generator_version = r.generator_version,
            activity = r.activity.as_deref().unwrap_or("-"),
            archetype = %r.archetype,
            light_tod = ?r.light_tod,
            dark_tod = ?r.dark_tod,
            moment = %r.moment,
            eligible,
            "scene composed"
        );
    }
}

fn pick_opt<T: Copy>(rng: &mut Rng, items: &[T]) -> Option<T> {
    (!items.is_empty()).then(|| *rng.choose(items))
}

/// Weighted pick. The most recent activity is excluded unless it is the only one,
/// and activities used often in the recent history are down-weighted.
fn pick_activity<'a, 'b>(
    seed: u64,
    eligible: &'b [(&'a Activity, Vec<&'static ArchetypeInfo>)],
    spread: &Spread,
    ctx: &ContentContext,
) -> Option<&'b (&'a Activity, Vec<&'static ArchetypeInfo>)> {
    if eligible.is_empty() {
        return None;
    }
    let last = ctx.recent.last().and_then(|h| h.activity.as_deref());
    let weights: Vec<u32> = eligible
        .iter()
        .zip(&spread.held)
        .map(|((a, _), &s)| {
            if eligible.len() > 1 && Some(a.id.as_str()) == last {
                return 0;
            }
            let uses = ctx
                .recent
                .iter()
                .filter(|h| h.activity.as_deref() == Some(a.id.as_str()))
                .count() as u32;
            let w = int_weight(a.weight).saturating_mul(4) / (4 + uses);
            ((f64::from(w) * s).round() as u32).max(1)
        })
        .collect();
    let mut rng = Rng::stream(seed, "activity");
    Some(&eligible[rng.weighted_index(&weights)])
}

/// How the scenes spread over the landscapes: activities that only fit one
/// or two of them (the journeys, the snow sports) would otherwise give those
/// far more than their share.
///
/// Each activity's scenes are split over its landscapes by what those host;
/// a landscape's load is what all activities send it. Plain f64 arithmetic
/// in a fixed order: the same on every machine.
struct Spread {
    /// For each eligible activity, how much to hold it back because its
    /// landscapes are crowded by others: the fair share over the load,
    /// averaged over where its scenes go, square rooted so activities stay
    /// near their own weights, and never below a half, so none is starved.
    /// 1 where nothing is crowded.
    held: Vec<f64>,
    /// How readily a landscape takes an activity that fits others too: less
    /// the more it hosts, so one that hosts few, like the interior, is not
    /// crowded out by those that host nearly everything, and less again when
    /// its load is over the fair share.
    lands: BTreeMap<&'static str, f64>,
}

impl Spread {
    fn of(eligible: &[(&Activity, Vec<&'static ArchetypeInfo>)]) -> Spread {
        // What each landscape hosts, by the activities' weights.
        let mut hosted: BTreeMap<&'static str, f64> = BTreeMap::new();
        for (a, fits) in eligible {
            for f in fits {
                *hosted.entry(f.id).or_default() += f64::from(int_weight(a.weight));
            }
        }
        // Where each activity's scenes go: (landscape id, share).
        let splits: Vec<Vec<(&'static str, f64)>> = eligible
            .iter()
            .map(|(_, fits)| {
                let inv: Vec<f64> = fits.iter().map(|f| 1.0 / hosted[f.id].max(1.0)).collect();
                let total: f64 = inv.iter().sum();
                fits.iter()
                    .zip(inv)
                    .map(|(f, i)| (f.id, i / total))
                    .collect()
            })
            .collect();
        let mut load: BTreeMap<&'static str, f64> = BTreeMap::new();
        for ((a, _), split) in eligible.iter().zip(&splits) {
            for &(id, share) in split {
                *load.entry(id).or_default() += f64::from(int_weight(a.weight)) * share;
            }
        }
        let fair = load.values().sum::<f64>() / load.len().max(1) as f64;
        // 1, or less for a crowded one.
        let room = |id: &str| (fair / load[id]).min(1.0);
        Spread {
            held: splits
                .iter()
                .map(|split| {
                    let f: f64 = split.iter().map(|&(id, share)| share * room(id)).sum();
                    f.sqrt().max(0.5)
                })
                .collect(),
            lands: hosted
                .iter()
                .map(|(&id, h)| (id, room(id) / h.max(1.0)))
                .collect(),
        }
    }
}

/// Weighted pick with the most recent archetype down-weighted, and each as
/// the [`Spread`] says.
fn pick_archetype(
    seed: u64,
    candidates: &[&'static ArchetypeInfo],
    spread: &Spread,
    ctx: &ContentContext,
) -> &'static ArchetypeInfo {
    let last = ctx.recent.last().map(|h| h.archetype.as_str());
    let weights: Vec<u32> = candidates
        .iter()
        .map(|a| {
            let base = if candidates.len() > 1 && Some(a.id) == last {
                1_000_000.0
            } else {
                4_000_000.0
            };
            let w = base * spread.lands.get(a.id).copied().unwrap_or(1.0);
            (w.round() as u32).max(1)
        })
        .collect();
    let mut rng = Rng::stream(seed, "archetype");
    candidates[rng.weighted_index(&weights)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::HistoryEntry;

    #[test]
    fn a_known_theme_only_gets_scenes_that_have_it() {
        for theme in [Theme::Light, Theme::Dark] {
            let ctx = ContentContext {
                theme: Some(theme),
                ..ContentContext::default()
            };
            for seed in 0..300 {
                let r = compose(seed, Aspect::from_size(1920, 1080), &ctx);
                assert!(
                    r.tod_for(theme).is_some(),
                    "seed {seed}: {:?} has no {theme:?} variant",
                    r.activity
                );
            }
        }
        // Without one, theme-locked activities still come up.
        let any = ContentContext::default();
        assert!(
            (0..300).any(|s| compose(s, Aspect::from_size(1920, 1080), &any).is_theme_locked())
        );
    }

    #[test]
    fn compose_is_deterministic() {
        let ctx = ContentContext::default();
        let a = compose(7, Aspect::from_size(3840, 2160), &ctx);
        let b = compose(7, Aspect::from_size(3840, 2160), &ctx);
        assert_eq!(a.to_json(), b.to_json());
        assert_eq!(a.aspect, Aspect { w: 16, h: 9 });
        assert!(a.activity.is_some());
    }

    #[test]
    fn recipe_round_trips_through_json() {
        let r = compose(
            123,
            Aspect::from_size(1920, 1080),
            &ContentContext::default(),
        );
        let back = SceneRecipe::from_json(&r.to_json()).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn different_seeds_differ() {
        let ctx = ContentContext::default();
        let a = compose(1, Aspect::from_size(16, 9), &ctx);
        let b = compose(2, Aspect::from_size(16, 9), &ctx);
        assert_ne!(a.composition, b.composition);
    }

    #[test]
    fn night_only_activities_are_theme_locked() {
        let ctx = ContentContext {
            enabled_activities: vec!["stargaze".into()],
            ..ContentContext::default()
        };
        let r = compose(5, Aspect::from_size(16, 9), &ctx);
        assert_eq!(r.activity.as_deref(), Some("stargaze"));
        assert!(r.light_tod.is_none() && r.dark_tod.is_some());
        assert!(r.is_theme_locked());
    }

    #[test]
    fn never_repeats_the_last_activity_when_there_is_a_choice() {
        for seed in 0..200 {
            let mut ctx = ContentContext::default();
            ctx.recent.push(HistoryEntry {
                activity: Some("warm_hands".into()),
                archetype: "canyon".into(),
                platform: "rock_ledge".into(),
                prop: None,
            });
            assert_ne!(
                compose(seed, Aspect::from_size(16, 9), &ctx)
                    .activity
                    .as_deref(),
                Some("warm_hands")
            );
        }
    }

    #[test]
    fn palettes_are_picked_from_those_allowed_and_classic_keeps_its_picks() {
        let aspect = Aspect::from_size(1920, 1080);
        let classic = ContentContext::default();
        let also = ContentContext {
            enabled_palettes: vec!["classic".into()],
            ..ContentContext::default()
        };
        for seed in 0..40 {
            // Asking for the classic palette by name changes nothing but the
            // context's hash.
            let (a, b) = (
                compose(seed, aspect, &classic),
                compose(seed, aspect, &also),
            );
            assert_eq!(a.palette, b.palette);
        }
        let nord = ContentContext {
            enabled_palettes: vec!["nord".into()],
            ..ContentContext::default()
        };
        let r = compose(3, aspect, &nord);
        assert_eq!(
            (r.palette.light.as_str(), r.palette.dark.as_str()),
            ("nord_day", "nord_night")
        );
        let two = ContentContext {
            enabled_palettes: vec!["amber".into(), "phosphor".into()],
            ..ContentContext::default()
        };
        let seen: std::collections::BTreeSet<String> = (0..40)
            .map(|s| compose(s, aspect, &two).palette.dark)
            .collect();
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            ["amber_night", "phosphor_night"]
        );
    }

    #[test]
    fn every_palette_has_a_family_for_each_theme() {
        for p in PALETTES {
            for theme in [Theme::Light, Theme::Dark] {
                assert!(families_in(p, theme).next().is_some(), "{p} {theme:?}");
            }
        }
        // Ids are unique.
        let ids: std::collections::BTreeSet<_> =
            crate::palette::FAMILIES.iter().map(|f| f.id).collect();
        assert_eq!(ids.len(), crate::palette::FAMILIES.len());
    }

    #[test]
    fn falls_back_when_nothing_is_eligible() {
        let ctx = ContentContext {
            enabled_activities: vec![],
            ..ContentContext::default()
        };
        let r = compose(9, Aspect::from_size(16, 9), &ctx);
        assert_eq!(r.activity, None);
        assert!(r.props.is_empty());
        assert!(crate::terrain::PAINTED.contains(&r.archetype.as_str()));
    }
}
