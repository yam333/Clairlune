//! Applying wallpapers, on a worker thread: compose one scene per monitor (or
//! re-render saved recipes), render at each monitor's physical size, archive
//! the set, then set each still through the platform host. The static image is
//! always set first and kept current, so a crash never leaves a blank desktop.

use crate::archive::{Archive, Entry, EntryRecipes, MonitorScene, NewEntry};
use crate::settings::{Settings, ThemeMode, ThemeSettings};
use clairlune_platform::{Monitor, StillStore, WallpaperHost};
use clairlune_render::{IndexedImage, IndexedPalette, PixelRect, ScenePackage, encode_png};
use clairlune_scene::hash::hash_label;
use clairlune_scene::recipe::HistoryEntry;
use clairlune_scene::{Aspect, SceneRecipe, Theme, compose};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Instant;

/// User-supplied image and conversion settings for an Image-to-ASCII wallpaper.
#[derive(Clone, Debug)]
pub struct PhotoSource {
    pub name: String,
    pub image: clairlune_render::img2ascii::RgbaImage,
    pub config: clairlune_render::img2ascii::AsciiConfig,
}

/// Work for the worker thread.
pub enum Job {
    /// Build an Image-to-ASCII wallpaper across all monitors, or save it
    /// directly into the Library without replacing the desktop wallpaper.
    Photo {
        photo: Box<PhotoSource>,
        to_library: bool,
        library_dir: PathBuf,
        settings: Box<Settings>,
    },
    /// A new scene per monitor from a base seed.
    New {
        seed: u64,
        /// Exactly this seed (typed in Settings): it brings back the
        /// wallpaper it made. Otherwise seeds from it are tried until one
        /// makes a scene unlike the recent ones.
        exact: bool,
        settings: Box<Settings>,
        /// Made now, shown then (a timeline slot prepared ahead of its start).
        at: Option<Instant>,
        /// Scrolling scenes (journeys) look right at this frame rate.
        scrolling: bool,
    },
    /// Saved recipes again (previous wallpaper, theme change, resolution
    /// change): same scenes, rendered for the current monitors and theme.
    Recipes {
        recipes: Box<EntryRecipes>,
        /// The folder they came from (archive entry or library item): its
        /// frozen scenes are played as saved when the monitors still match.
        source: Option<PathBuf>,
        /// A library item's own theme and Clawd choices, over the settings.
        theme: Option<Theme>,
        buddy: Option<bool>,
        settings: Box<Settings>,
        /// Archive it as a new entry (previous wallpaper) or only re-render
        /// the current one (theme change).
        archive: bool,
        /// Made now, shown then (a timeline slot prepared ahead of its start).
        at: Option<Instant>,
        /// A new scene for this one monitor (its id), from this seed; the
        /// others keep theirs.
        renew: Option<(String, u64)>,
        /// Scrolling scenes (journeys) look right at this frame rate.
        scrolling: bool,
        /// Re-showing an automatic wallpaper in a new theme (or at a new
        /// frame rate): a scene with nothing for it gives way to a new one.
        /// Never for a wallpaper the user picked.
        refresh: bool,
    },
    /// Copy the current wallpaper's primary image to the export folder.
    /// From `source` (an archive entry or library item folder), or the newest
    /// archive entry.
    Export {
        dest: PathBuf,
        source: Option<PathBuf>,
        /// The image on the primary monitor right now, when it's the whole
        /// scene (a theme change re-renders it without a new archive entry).
        still: Option<PathBuf>,
        /// Requested theme/Clawd when re-rendering from `scene/0` (Library or
        /// Span mode after a theme switch).
        theme: Option<Theme>,
        buddy: Option<bool>,
        /// With the signature in a corner.
        sign: bool,
    },
    /// Export a saved scene as a looping GIF.
    ExportGif {
        dest: PathBuf,
        source: Option<PathBuf>,
        theme: Theme,
        buddy: bool,
        /// With the signature in a corner.
        sign: bool,
    },
    /// Put back the wallpaper the user had before Clairlune.
    Restore,
    /// The same, for Remove Clairlune: answered with `Done::ReadyToRemove`
    /// whatever happens (there may be no earlier wallpaper to put back).
    RestoreToRemove,
}

/// One monitor's scene as applied, for playing it live.
#[derive(Clone, Debug)]
pub struct LiveScene {
    pub monitor: Monitor,
    pub package: Arc<ScenePackage>,
    pub theme: Theme,
    pub buddy: bool,
    /// The still set as this monitor's wallpaper (the live frame at the hero
    /// time), set again when live playback stops (Windows) or the Space
    /// changes (macOS).
    pub still: Option<PathBuf>,
    /// Span mode: the part of the scene this monitor shows. `None`: all of it.
    pub view: Option<PixelRect>,
}

/// Span mode: one virtual monitor the size of the shared scene, each real
/// monitor with the part it shows, and where across the scene the main
/// monitor's middle is (thousandths of its width). See [`crate::span`].
pub fn span_of(
    monitors: &[Monitor],
    display: &crate::settings::DisplaySettings,
) -> (Monitor, Vec<(Monitor, PixelRect)>, u32) {
    let spread = crate::span::spread(&crate::span::arrange(monitors, display));
    let whole = Monitor {
        id: "span".into(),
        x: 0,
        y: 0,
        width: spread.width,
        height: spread.height,
        primary: true,
        scale: 1,
    };
    let views = monitors.iter().cloned().zip(spread.views).collect();
    (whole, views, spread.focus_pm)
}

/// Each pixel of `img` as a 2x2 block: a Retina screen's part of a scene
/// drawn at a 1x screen's density, crisp.
fn doubled(img: &IndexedImage) -> IndexedImage {
    let (w, h) = (img.width as usize, img.height as usize);
    let mut pixels = Vec::with_capacity(w * h * 4);
    for row in img.pixels.chunks_exact(w.max(1)) {
        let wide: Vec<u8> = row.iter().flat_map(|&p| [p, p]).collect();
        pixels.extend_from_slice(&wide);
        pixels.extend_from_slice(&wide);
    }
    IndexedImage {
        width: img.width * 2,
        height: img.height * 2,
        pixels,
    }
}

/// The part of an image inside `r`.
fn crop(img: &IndexedImage, r: PixelRect) -> IndexedImage {
    let mut pixels = Vec::with_capacity((r.w * r.h) as usize);
    for y in r.y..r.y + r.h {
        let a = (y * img.width + r.x) as usize;
        pixels.extend_from_slice(&img.pixels[a..a + r.w as usize]);
    }
    IndexedImage {
        width: r.w,
        height: r.h,
        pixels,
    }
}

/// What happened, for the tray tooltip and logs.
#[derive(Clone, Debug)]
pub enum Done {
    Applied {
        /// The folder of what's on screen (archive entry or library item).
        source: Option<PathBuf>,
        seed: u64,
        theme: Theme,
        /// The theme it was made for (a scene that only happens in the other
        /// one shows in that one instead).
        wanted: Theme,
        archetype: String,
        activity: Option<String>,
        is_photo: bool,
        monitors: usize,
        ms: u64,
        /// Each monitor's scene, to play live (empty without a host).
        live: Vec<LiveScene>,
    },
    Exported(PathBuf),
    /// Saved a custom wallpaper directly into the Library.
    SavedLibrary(String),
    /// This system has no wallpaper host yet: scenes are made and archived,
    /// but not set. The reason is for the user.
    NoHost(String),
    /// The user's own wallpaper is back.
    Restored,
    /// Remove Clairlune may go on: the old wallpaper is back, or why not.
    ReadyToRemove(Option<String>),
    /// The wallpaper couldn't be made or set.
    Failed(String),
    /// A PNG, GIF or library copy couldn't be saved; the wallpaper is fine.
    NotSaved(String),
}

impl Job {
    /// Whether it only writes a file, and leaves the desktop alone.
    pub fn only_saves(&self) -> bool {
        matches!(
            self,
            Job::Export { .. }
                | Job::ExportGif { .. }
                | Job::Photo {
                    to_library: true,
                    ..
                }
        )
    }
}

/// The theme the settings resolve to right now.
pub fn resolve_theme(t: &ThemeSettings) -> Theme {
    resolve_theme_at(t, &jiff::ZonedDateTime::now())
}

/// The theme the settings resolve to at `now` (local time).
pub fn resolve_theme_at(t: &ThemeSettings, now: &jiff::ZonedDateTime) -> Theme {
    match t.mode {
        ThemeMode::Light => Theme::Light,
        ThemeMode::Dark => Theme::Dark,
        ThemeMode::FollowSystem => match clairlune_platform::system_prefers_dark() {
            Some(false) => Theme::Light,
            _ => Theme::Dark,
        },
        ThemeMode::Schedule => {
            if t.follow_sun
                && let Some((lat, lon)) = crate::sun::parse_location(&t.location)
            {
                return if crate::sun::is_day(lat, lon, now.timestamp()) {
                    Theme::Light
                } else {
                    Theme::Dark
                };
            }
            // Times that don't parse fall back to the defaults.
            let dark = crate::settings::parse_clock(&t.dark_from).unwrap_or(19 * 60);
            let light = crate::settings::parse_clock(&t.light_from).unwrap_or(7 * 60);
            let m =
                u32::from(now.hour().unsigned_abs()) * 60 + u32::from(now.minute().unsigned_abs());
            let is_dark = if dark > light {
                m >= dark || m < light
            } else {
                dark <= m && m < light
            };
            if is_dark { Theme::Dark } else { Theme::Light }
        }
    }
}

/// The monitor at half its size in pixels when it's a Retina screen (the
/// scene is drawn for that, and shown pixel-doubled); as it is elsewhere.
fn lighter(m: Monitor) -> Monitor {
    // CLAIRLUNE_FORCE_RETINA: every screen counts as one (CI's screens
    // aren't).
    #[cfg(target_os = "macos")]
    if std::env::var_os("CLAIRLUNE_FORCE_RETINA").is_some()
        || clairlune_platform::macos::backing_scale(&m.id).is_some_and(|s| s >= 2.0)
    {
        return Monitor {
            width: m.width / 2,
            height: m.height / 2,
            ..m
        };
    }
    m
}

/// A monitor's seed: the base seed on the primary, derived from the base seed
/// and the monitor id elsewhere.
pub fn monitor_seed(base: u64, m: &Monitor) -> u64 {
    if m.primary {
        base
    } else {
        hash_label(base, &m.id)
    }
}

/// Draws a small scene of one landscape for Settings' tiles, into
/// `<dir>/<id>.png`: the same seed every time, the camera stood back, in the
/// theme Settings shows (or the other one when the scene keeps to one). It is
/// drawn at a wallpaper's scale and shrunk, so the land reads as shapes
/// rather than a few large glyphs.
pub(crate) fn land_thumb(dir: &Path, id: &str, theme: Theme) -> Result<(), String> {
    use clairlune_scene::ContentContext;
    let ctx = ContentContext {
        enabled_archetypes: vec![id.to_string()],
        enabled_zooms: vec!["wide".into()],
        theme: Some(theme),
        ..ContentContext::default()
    };
    thumb(dir, id, &ctx, theme, 1)
}

/// A tile for a palette: one campfire scene, drawn in it.
pub(crate) fn palette_thumb(dir: &Path, palette: &str, theme: Theme) -> Result<(), String> {
    use clairlune_scene::ContentContext;
    let ctx = ContentContext {
        enabled_archetypes: vec!["mountains".into()],
        enabled_activities: vec!["warm_hands".into()],
        enabled_looks: vec!["line".into()],
        enabled_zooms: vec!["wide".into()],
        enabled_palettes: vec![palette.to_string()],
        contrast: "normal".into(),
        theme: Some(theme),
        ..ContentContext::default()
    };
    thumb(dir, &format!("palette-{palette}"), &ctx, theme, 2)
}

/// A tile for a letter set: the same campfire scene, close enough that the
/// characters show.
pub(crate) fn letters_thumb(dir: &Path, letters: &str, theme: Theme) -> Result<(), String> {
    use clairlune_scene::ContentContext;
    let ctx = ContentContext {
        enabled_archetypes: vec!["mountains".into()],
        enabled_activities: vec!["warm_hands".into()],
        enabled_looks: vec!["line".into()],
        enabled_zooms: vec!["close".into()],
        enabled_letters: vec![letters.to_string()],
        contrast: "normal".into(),
        theme: Some(theme),
        ..ContentContext::default()
    };
    thumb(dir, &format!("letters-{letters}"), &ctx, theme, 4)
}

/// Draws a tile's scene into `<dir>/<name>.png`: all of it, or a part
/// `closer` times smaller around Clawd, so the glyphs and their colours read.
fn thumb(
    dir: &Path,
    id: &str,
    ctx: &clairlune_scene::ContentContext,
    theme: Theme,
    closer: usize,
) -> Result<(), String> {
    use clairlune_render::{render_still, to_rgba};
    use clairlune_scene::{BuildError, BuildOptions};
    const DRAWN: [u32; 2] = [960, 540];
    const SHOWN: usize = 320;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let recipe = compose(7, Aspect::from_size(16, 9), ctx);
    let draw = |theme| {
        let opts = BuildOptions {
            width: DRAWN[0],
            height: DRAWN[1],
            theme,
            buddy: true,
        };
        render_still(&recipe, &opts, None)
    };
    let still = match draw(theme) {
        Err(BuildError::ThemeLocked(_)) => draw(match theme {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        }),
        drawn => drawn,
    }
    .map_err(|e| e.to_string())?;
    let mut rgba = to_rgba(&still.image, &still.palette);
    let mut size = [still.image.width as usize, still.image.height as usize];
    if closer > 1 {
        // Around Clawd, a little above the ground.
        let [cw, ch] = [size[0] / closer, size[1] / closer];
        let c = &recipe.composition;
        let cx = size[0] * c.focus_x_pm as usize / 1000;
        let cy = (size[1] * c.horizon_pm as usize / 1000).saturating_sub(ch / 3);
        let x0 = cx.saturating_sub(cw / 2).min(size[0] - cw);
        let y0 = cy.saturating_sub(ch / 2).min(size[1] - ch);
        rgba = (y0..y0 + ch)
            .flat_map(|y| rgba[(y * size[0] + x0) * 4..(y * size[0] + x0 + cw) * 4].to_vec())
            .collect();
        size = [cw, ch];
    }
    let ([w, h], small) = crate::ui::glass::shrink(size, &rgba, SHOWN);
    let rgb = stretch(
        &small
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect::<Vec<u8>>(),
    );
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut out = enc.write_header().map_err(|e| e.to_string())?;
        out.write_image_data(&rgb).map_err(|e| e.to_string())?;
    }
    let path = dir.join(format!("{id}.png"));
    let part = dir.join(format!("{id}.png.part"));
    std::fs::write(&part, png).map_err(|e| e.to_string())?;
    std::fs::rename(&part, &path).map_err(|e| e.to_string())
}

/// Spreads a shrunk scene's tones over the whole range (at most three times
/// over), the way a print is levelled: glyphs averaged into a tile come out
/// as a faint haze otherwise.
fn stretch(rgb: &[u8]) -> Vec<u8> {
    let luma = |p: &[u8]| (u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) / 10;
    let mut seen = [0usize; 256];
    for p in rgb.as_chunks::<3>().0 {
        seen[luma(p) as usize] += 1;
    }
    let n = rgb.len() / 3;
    let at = |share: f64| {
        let want = (n as f64 * share) as usize;
        let mut sum = 0;
        (0..256)
            .find(|&v| {
                sum += seen[v];
                sum > want
            })
            .unwrap_or(255) as f32
    };
    let (lo, hi) = (at(0.01), at(0.995));
    let gain = (255.0 / (hi - lo).max(1.0)).min(3.0);
    // Keep the middle of what is there where it is when the gain is capped.
    let mid = (lo + hi) / 2.0;
    let centre = if gain < 255.0 / (hi - lo).max(1.0) {
        mid
    } else {
        127.5
    };
    rgb.iter()
        .map(|&v| ((f32::from(v) - mid) * gain + centre).clamp(0.0, 255.0) as u8)
        .collect()
}

pub(crate) fn png_of(img: &IndexedImage, palette: &IndexedPalette) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    encode_png(img, palette, &mut png).map_err(|e| e.to_string())?;
    Ok(png)
}

/// Nearest-neighbour shrink to `width` (thumbnails keep the palette).
pub(crate) fn shrink(img: &IndexedImage, width: u32) -> IndexedImage {
    let width = width.min(img.width).max(1);
    let height = ((u64::from(img.height) * u64::from(width)) / u64::from(img.width)).max(1) as u32;
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let sy = (u64::from(y) * u64::from(img.height) / u64::from(height)) as usize;
        for x in 0..width {
            let sx = (u64::from(x) * u64::from(img.width) / u64::from(width)) as usize;
            pixels.push(img.pixels[sy * img.width as usize + sx]);
        }
    }
    IndexedImage {
        width,
        height,
        pixels,
    }
}

/// One frozen scene per monitor. A saved entry's scenes are replayed as they
/// were saved when the monitor id and size still match (no generator
/// involved); otherwise the recipe is rendered again, and new wallpapers are
/// composed from the seed. Returns the base seed, the scenes, and how many
/// were replayed.
fn packages(
    saved: Option<Source>,
    seed: u64,
    monitors: &[Monitor],
    settings: &Settings,
    recent: &mut Recent,
    want: &Want,
) -> Result<(u64, Vec<ScenePackage>, usize, bool), String> {
    let (base_seed, recipes, changed) = scenes(
        saved.map(|s| s.recipes),
        seed,
        monitors,
        settings,
        recent,
        want,
    );
    let mut out = Vec::new();
    let mut replayed = 0;
    for (m, recipe) in monitors.iter().zip(&recipes) {
        let frozen = saved.and_then(|src| {
            let dir = src.dir?;
            let j = src
                .recipes
                .monitors
                .iter()
                .position(|s| {
                    s.monitor == m.id && (s.width, s.height) == (m.width, m.height) && s.recipe == *recipe
                })?;
            match ScenePackage::load(&dir.join("scene").join(j.to_string())) {
                Ok(p) => Some(p),
                Err(e) => {
                    tracing::warn!(target: "clairlune", dir = %dir.display(), error = %e, "saved scene unreadable; rendering the recipe");
                    None
                }
            }
        });
        let pkg = match frozen {
            Some(p) => {
                replayed += 1;
                p
            }
            None if recipe.archetype == clairlune_render::img2ascii::PHOTO_ARCHETYPE => {
                let dir = saved
                    .and_then(|s| s.dir)
                    .ok_or_else(|| "saved photo folder missing".to_string())?;
                rebuild_saved_photo(dir, m.width, m.height, recipe.seed)?
            }
            None => ScenePackage::capture(recipe, m.width, m.height).map_err(|e| e.to_string())?,
        };
        out.push(pkg);
    }
    Ok((base_seed, out, replayed, changed))
}

/// What the new scenes must fit.
struct Want {
    /// The theme they will be shown in.
    theme: Theme,
    /// Re-showing what's on screen (a theme change): a saved scene with
    /// nothing for this theme gives way to a new one.
    refresh: bool,
    /// One monitor (its id) to give a new scene, from this seed.
    renew: Option<(String, u64)>,
    /// Span mode: the focal group's place on the virtual monitor.
    focus_pm: Option<u32>,
    /// Scrolling scenes (journeys) are fine: live plays smoothly enough,
    /// or the wallpaper is a still frame.
    scrolling: bool,
    /// A new wallpaper from exactly the seed given (typed in Settings).
    exact: bool,
}

impl Want {
    /// Whether a saved scene still fits: the theme has a variant for it, and
    /// it doesn't scroll where scrolling can't look right.
    fn fits(&self, r: &SceneRecipe) -> bool {
        r.tod_for(self.theme).is_some() && (self.scrolling || !r.is_journey())
    }
}

fn scenes(
    job_recipes: Option<&EntryRecipes>,
    seed: u64,
    monitors: &[Monitor],
    settings: &Settings,
    recent: &mut Recent,
    want: &Want,
) -> (u64, Vec<SceneRecipe>, bool) {
    // What a monitor's new scene picks from: its own choices or the ones
    // for all (a span is one scene: the ones for all).
    let context = |m: &Monitor| {
        let mut ctx = if want.focus_pm.is_some() {
            settings.content_context()
        } else {
            settings.content_context_for(&m.id)
        };
        // Only scenes that happen in the theme they'll be shown in: no
        // daytime scene on a dark desktop.
        ctx.theme = Some(want.theme);
        // No scrolling scenes at a frame rate too low to scroll smoothly
        // (a monitor kept on the still frame shows them still).
        if !want.scrolling && !settings.still_only(&m.id) {
            let catalog = clairlune_scene::activity::builtin_catalog();
            ctx.enabled_activities.retain(|id| {
                catalog
                    .get(id)
                    .is_none_or(|a| a.motion.kind != clairlune_scene::activity::MotionKind::Journey)
            });
        }
        ctx
    };
    // A scene is what its seed, the monitor's shape and choices, and the
    // theme make: the recent picks only decide which seeds are taken
    // (`pick_seed`), so a seed brings its scene back. A span scene puts its
    // focal group on the primary monitor (`focus_pm`), never across a seam.
    let make = |seed: u64, m: &Monitor| {
        let mut r = compose(seed, Aspect::from_size(m.width, m.height), &context(m));
        if let Some(f) = want.focus_pm {
            r.composition.focus_x_pm = f;
        }
        r
    };
    // A new scene for one monitor, unlike the recent ones, remembered so
    // the next wallpaper avoids it too.
    let mut new_scene = |seed: u64, m: &Monitor| {
        let (_, r) = pick_seed(seed, recent.entries(), |s| make(s, m));
        recent.push(&r);
        r
    };
    match job_recipes {
        None => {
            // The primary monitor's scene first: the wallpaper's seed (the
            // one Settings shows) is the first seed from `seed` whose scene
            // is unlike the recent ones, or exactly `seed` when it was asked
            // for. The other monitors' seeds follow from it, kept apart from
            // the monitors before them only, so the seed alone brings the
            // whole wallpaper back.
            let first = monitors.iter().position(|m| m.primary).unwrap_or(0);
            let lead = &monitors[first];
            let (base, lead_scene) = if want.exact {
                (seed, make(monitor_seed(seed, lead), lead))
            } else {
                pick_seed(seed, recent.entries(), |s| {
                    make(monitor_seed(s, lead), lead)
                })
            };
            let mut shown = vec![history_of(&lead_scene)];
            let mut out: Vec<Option<SceneRecipe>> = vec![None; monitors.len()];
            out[first] = Some(lead_scene);
            for (i, m) in monitors.iter().enumerate() {
                if i != first {
                    let (_, r) = pick_seed(monitor_seed(base, m), &shown, |s| make(s, m));
                    shown.push(history_of(&r));
                    out[i] = Some(r);
                }
            }
            let out: Vec<SceneRecipe> = out.into_iter().flatten().collect();
            for r in &out {
                recent.push(r);
            }
            (base, out, false)
        }
        Some(r) => {
            let mut changed = false;
            let recipes = monitors
                .iter()
                .map(|m| {
                    if let Some((id, s)) = &want.renew
                        && *id == m.id
                    {
                        changed = true;
                        return new_scene(monitor_seed(*s, m), m);
                    }
                    match r.monitors.iter().find(|s| s.monitor == m.id) {
                        Some(s)
                            if !want.refresh
                                || want.fits(&s.recipe)
                                || s.recipe.archetype
                                    == clairlune_render::img2ascii::PHOTO_ARCHETYPE =>
                        {
                            s.recipe.clone()
                        }
                        // The theme changed and this scene has nothing for
                        // it (or it scrolls, and live went to a low frame
                        // rate): a new one, the same each time for this
                        // wallpaper and theme.
                        Some(_) => {
                            changed = true;
                            let salt = hash_label(r.base_seed, want.theme.as_str());
                            new_scene(monitor_seed(salt, m), m)
                        }
                        None if r.monitors.first().is_some_and(|s| {
                            s.recipe.archetype == clairlune_render::img2ascii::PHOTO_ARCHETYPE
                        }) =>
                        {
                            let mut rec = r.monitors[0].recipe.clone();
                            rec.seed = monitor_seed(r.base_seed, m);
                            rec
                        }
                        None => new_scene(monitor_seed(r.base_seed, m), m),
                    }
                })
                .collect();
            (r.base_seed, recipes, changed)
        }
    }
}

/// What a scene picked, as the recent picks remember it.
fn history_of(r: &SceneRecipe) -> HistoryEntry {
    HistoryEntry {
        activity: r.activity.clone(),
        archetype: r.archetype.clone(),
        platform: r.platform.clone(),
        prop: r.props.first().cloned(),
    }
}

/// How welcome a scene is after these picks (newest last), from 0 to 1: never
/// the activity just shown, less often one shown lately or the landscape
/// just shown. The weighting compose applies when handed the history; here
/// it decides between seeds instead, so each scene stays what its seed makes.
fn welcome(r: &SceneRecipe, history: &[HistoryEntry]) -> f64 {
    let Some(last) = history.last() else {
        return 1.0;
    };
    let mut w = 1.0;
    if let Some(a) = &r.activity {
        if last.activity.as_ref() == Some(a) {
            return 0.0;
        }
        let uses = history
            .iter()
            .filter(|h| h.activity.as_ref() == Some(a))
            .count();
        w *= 4.0 / (4.0 + uses as f64);
    }
    if r.archetype == last.archetype {
        w *= 0.25;
    }
    w
}

/// The first seed from `start` (itself, then seeds derived from it) whose
/// scene is kept, each with the chance [`welcome`] gives it, decided by the
/// seed so it's the same every time: scenes come out weighted as compose
/// would weigh them. The most welcome of the tries when none is kept (one
/// activity on, say).
fn pick_seed(
    start: u64,
    history: &[HistoryEntry],
    mut make: impl FnMut(u64) -> SceneRecipe,
) -> (u64, SceneRecipe) {
    const TRIES: u32 = 40;
    let mut best: Option<(f64, u64, SceneRecipe)> = None;
    for i in 0..TRIES {
        let seed = if i == 0 {
            start
        } else {
            hash_label(start, &format!("try {i}"))
        };
        let r = make(seed);
        let w = welcome(&r, history);
        if clairlune_scene::hash::unit_from_hash(hash_label(seed, "welcome")) < w {
            return (seed, r);
        }
        if best.as_ref().is_none_or(|(b, _, _)| w > *b) {
            best = Some((w, seed, r));
        }
    }
    let (_, seed, r) = best.expect("at least one try");
    (seed, r)
}

/// The most recent picks, newest last: new scenes skip
/// the last activity and weigh down recent ones and the last landscape, so
/// wallpapers in a row, and the monitors of one wallpaper, differ. Kept in
/// `<data>/recent.json` across restarts.
#[derive(Debug, Default)]
pub struct Recent {
    entries: Vec<HistoryEntry>,
    path: Option<PathBuf>,
}

impl Recent {
    /// How many picks are remembered.
    pub const KEEP: usize = 12;

    /// Loads the list; a missing or unreadable file is an empty one.
    pub fn load(path: PathBuf) -> Recent {
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Recent {
            entries,
            path: Some(path),
        }
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    /// Remembers a composed scene (and saves the list).
    fn push(&mut self, r: &SceneRecipe) {
        self.entries.push(history_of(r));
        let extra = self.entries.len().saturating_sub(Self::KEEP);
        self.entries.drain(..extra);
        if let Some(path) = &self.path
            && let Ok(json) = serde_json::to_string_pretty(&self.entries)
            && let Err(e) = std::fs::write(path, json)
        {
            tracing::warn!(target: "clairlune", error = %e, "could not save recent picks");
        }
    }
}

/// Runs jobs until the sender goes away, reporting each result through `done`.
pub fn worker(
    jobs: mpsc::Receiver<Job>,
    done: impl Fn(Done) + Send + 'static,
    archive_dir: PathBuf,
) {
    // COM and the wallpaper host belong to this thread.
    let host = match clairlune_platform::detect() {
        Ok(h) => Some(h),
        Err(e) => {
            tracing::warn!(target: "clairlune", error = %e, "no wallpaper host; scenes are archived but not set");
            done(Done::NoHost(format!(
                "Clairlune can't set the wallpaper on this system yet; scenes are saved in the archive. ({e})"
            )));
            None
        }
    };
    let store = StillStore::default_location();
    let mut recent = Recent::load(
        archive_dir
            .parent()
            .unwrap_or(&archive_dir)
            .join("recent.json"),
    );
    let archive = Archive::open(&archive_dir);
    // Before the first change, remember the user's own wallpaper so it can be
    // put back (`clairlune-cli restore`, or Restore my wallpaper in Settings).
    if let (Some(h), Ok(s)) = (&host, &store) {
        remember_users_wallpaper(h.as_ref(), s);
    }
    for job in jobs {
        let only_saves = job.only_saves();
        let result = match (&archive, &store) {
            // A bug in one job (the crash report has it) mustn't leave the
            // app waiting on this thread for ever.
            (Ok(archive), Ok(store)) => {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(job, host.as_deref(), store, archive, &mut recent)
                }))
                .unwrap_or_else(|_| {
                    Done::Failed(
                        "something went wrong making the wallpaper (see the crash report)".into(),
                    )
                })
            }
            (Err(e), _) | (_, Err(e)) => Done::Failed(format!("data folder: {e}")),
        };
        if let Done::Failed(e) = &result {
            tracing::error!(target: "clairlune", error = %e, "job failed");
        }
        done(match result {
            Done::Failed(e) if only_saves => Done::NotSaved(e),
            other => other,
        });
    }
}

fn run(
    job: Job,
    host: Option<&dyn WallpaperHost>,
    store: &StillStore,
    archive: &Archive,
    recent: &mut Recent,
) -> Done {
    match job {
        Job::Export {
            dest,
            source,
            still,
            theme,
            buddy,
            sign,
        } => export(
            archive,
            &dest,
            source.as_deref(),
            still.as_deref(),
            theme,
            buddy,
            sign,
        ),
        Job::ExportGif {
            dest,
            source,
            theme,
            buddy,
            sign,
        } => export_gif(archive, &dest, source.as_deref(), theme, buddy, sign),
        Job::Photo {
            photo,
            to_library,
            library_dir,
            settings,
        } => apply_photo(
            &photo,
            to_library,
            &library_dir,
            &settings,
            host,
            store,
            archive,
        ),
        Job::Restore => restore(host, store),
        Job::RestoreToRemove => Ok(Done::ReadyToRemove(match restore(host, store) {
            Ok(Done::Failed(e)) | Err(e) => Some(e),
            Ok(_) => None,
        })),
        Job::New {
            seed,
            exact,
            settings,
            at,
            scrolling,
        } => apply(
            None,
            (seed, exact),
            &settings,
            true,
            host,
            store,
            archive,
            recent,
            at,
            scrolling,
        ),
        Job::Recipes {
            recipes,
            source,
            theme,
            buddy,
            settings,
            archive: add,
            at,
            renew,
            scrolling,
            refresh,
        } => apply(
            Some(Source {
                recipes: &recipes,
                dir: source.as_deref(),
                theme,
                buddy,
                renew: renew.as_ref().map(|(id, s)| (id.as_str(), *s)),
                refresh,
            }),
            (0, false),
            &settings,
            add,
            host,
            store,
            archive,
            recent,
            at,
            scrolling,
        ),
    }
    .unwrap_or_else(Done::Failed)
}

/// Saved scenes to show again, and how.
#[derive(Clone, Copy)]
struct Source<'a> {
    recipes: &'a EntryRecipes,
    /// Folder holding `scene/<i>/` packages.
    dir: Option<&'a Path>,
    theme: Option<Theme>,
    buddy: Option<bool>,
    /// One monitor to give a new scene (its id, and the seed).
    renew: Option<(&'a str, u64)>,
    /// Scenes that don't fit the theme or frame rate may be replaced.
    refresh: bool,
}

#[allow(clippy::too_many_arguments)]
fn apply(
    saved: Option<Source>,
    (seed, exact): (u64, bool),
    settings: &Settings,
    add_to_archive: bool,
    host: Option<&dyn WallpaperHost>,
    store: &StillStore,
    archive: &Archive,
    recent: &mut Recent,
    at: Option<Instant>,
    scrolling: bool,
) -> Result<Done, String> {
    let started = Instant::now();
    let monitors = match host {
        Some(h) => h.monitors().map_err(|e| e.to_string())?,
        None => vec![Monitor {
            id: "default".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            primary: true,
            scale: 1,
        }],
    };
    if monitors.is_empty() {
        return Err("no monitors found".into());
    }
    // Span mode: compose, package and archive one scene the size of all the
    // monitors together; each monitor then shows its part.
    let screens = monitors.clone();
    // Lighter on Retina screens (macOS, a scene each): those scenes are
    // drawn at half the size, and the screen shows them pixel-doubled.
    let monitors = if settings.live.lighter_on_retina && !settings.display.span {
        monitors.into_iter().map(lighter).collect()
    } else {
        monitors
    };
    let span =
        (settings.display.span && screens.len() > 1).then(|| span_of(&screens, &settings.display));
    let (monitors, focus_pm) = match &span {
        Some((whole, _, focus)) => (vec![whole.clone()], Some(*focus)),
        None => (monitors, None),
    };
    let wanted = saved
        .and_then(|s| s.theme)
        .unwrap_or_else(|| resolve_theme(&settings.theme));
    let buddy = saved.and_then(|s| s.buddy).unwrap_or(settings.buddy.show);
    let want = Want {
        theme: wanted,
        // Showing an automatic wallpaper again in the current theme.
        refresh: saved.is_some_and(|s| s.refresh && s.theme.is_none()),
        renew: saved
            .and_then(|s| s.renew)
            .map(|(id, s)| (id.to_string(), s)),
        focus_pm,
        scrolling,
        exact,
    };
    let (base_seed, packages, replayed, changed) =
        packages(saved, seed, &monitors, settings, recent, &want)?;
    // A monitor got a new scene: that's a new wallpaper, so Previous can go
    // back to the one before.
    let add_to_archive = add_to_archive || changed;
    let packages: Vec<Arc<ScenePackage>> = packages.into_iter().map(Arc::new).collect();
    let recipes: Vec<SceneRecipe> = packages.iter().map(|p| p.recipe.clone()).collect();
    let mut pngs = Vec::new();
    let mut themes = Vec::new();
    let mut used_theme = wanted;
    let mut primary_still = None;
    for (i, pkg) in packages.iter().enumerate() {
        // Night-only scenes keep their theme.
        let theme = if pkg.themes().contains(&wanted) {
            wanted
        } else {
            pkg.themes()[0]
        };
        themes.push(theme);
        let (img, palette) = pkg.still(theme, buddy).ok_or("scene has no frames")?;
        pngs.push(png_of(&img, palette)?);
        if i == 0 {
            used_theme = theme;
            primary_still = Some((img, palette.clone()));
        }
    }
    // Prepared ahead (a timeline slot): everything is made; show it on time.
    if let Some(at) = at {
        let now = Instant::now();
        if at > now {
            std::thread::sleep(at - now);
        }
    }
    // The thumbnail: the primary scene shrunk to 480 px wide.
    let (img, palette) = primary_still.ok_or("no monitors")?;
    let thumb = shrink(&img, 480);
    let span_still = span.as_ref().map(|_| (img.clone(), palette.clone()));
    let entry_recipes = EntryRecipes {
        base_seed,
        theme: used_theme.as_str().to_string(),
        monitors: monitors
            .iter()
            .zip(&recipes)
            .map(|(m, r)| MonitorScene {
                monitor: m.id.clone(),
                width: m.width,
                height: m.height,
                recipe: r.clone(),
            })
            .collect(),
    };
    let has_photo = recipes
        .iter()
        .any(|r| r.archetype == clairlune_render::img2ascii::PHOTO_ARCHETYPE);
    let saved_photo_meta = saved.and_then(|s| s.dir).and_then(read_photo_meta);
    let source = if add_to_archive {
        // Carry forward `photo.png` and `photo.json` when re-archiving a mixed
        // multi-monitor wallpaper (e.g. "New wallpaper on" one monitor).
        let carried_png = if has_photo {
            saved
                .and_then(|s| s.dir)
                .and_then(|d| std::fs::read(d.join("photo.png")).ok())
        } else {
            None
        };
        let carried_json = if has_photo {
            saved
                .and_then(|s| s.dir)
                .and_then(|d| std::fs::read(d.join("photo.json")).ok())
        } else {
            None
        };
        let mut extras: Vec<(&str, &[u8])> = Vec::new();
        if let Some(b) = &carried_png {
            extras.push(("photo.png", b.as_slice()));
        }
        if let Some(b) = &carried_json {
            extras.push(("photo.json", b.as_slice()));
        }
        let label = if has_photo {
            saved_photo_meta.as_ref().map(|m| m.name.clone())
        } else {
            None
        };
        let entry = archive
            .add_with_extras(
                &NewEntry {
                    created: crate::timefmt::now_unix(),
                    recipes: entry_recipes,
                    pngs: pngs.clone(),
                    thumb_png: png_of(&thumb, &palette)?,
                    packages: packages.clone(),
                },
                label,
                &extras,
            )
            .map_err(|e| format!("archive: {e}"))?;
        let swept = archive.sweep(
            crate::timefmt::now_unix(),
            settings.archive.keep_days,
            settings.archive.max_mb.saturating_mul(1024 * 1024),
        );
        if swept.removed > 0 {
            tracing::info!(target: "clairlune", removed = swept.removed, freed = swept.freed, "archive retention");
        }
        Some(archive.dir().join(&entry.name))
    } else {
        saved.and_then(|s| s.dir.map(Path::to_path_buf))
    };
    // Saved (with every theme) where it's kept; what plays on screen needs
    // only the theme it shows.
    let mut packages = packages;
    for (pkg, theme) in packages.iter_mut().zip(&themes) {
        if let Some(p) = Arc::get_mut(pkg) {
            p.keep_only(*theme);
        }
    }
    let mut live = Vec::new();
    // Snapshot any non-Clairlune wallpaper before overwriting it, so resuming
    // after Restore (or plugging in another monitor) never loses the user's
    // wallpaper.
    if let Some(h) = host {
        remember_users_wallpaper(h, store);
    }
    if let (Some(host), Some((_, views, _)), Some((img, palette))) = (host, &span, &span_still) {
        // Each monitor gets its part of the one scene: a Retina screen beside
        // 1x ones, its part pixel-doubled (live plays it so too).
        for (m, view) in views {
            let part = crop(img, *view);
            let part = if m.width >= view.w * 2 - 1 && view.w > 0 {
                doubled(&part)
            } else {
                part
            };
            let png = png_of(&part, palette)?;
            let path = store
                .write(&m.id, &png)
                .map_err(|e| format!("still: {e}"))?;
            host.set_static(m, &path).map_err(|e| e.to_string())?;
            store.prune(&m.id, &path);
            live.push(LiveScene {
                monitor: m.clone(),
                package: packages[0].clone(),
                theme: themes[0],
                buddy,
                still: Some(path),
                view: Some(*view),
            });
        }
    } else if let Some(host) = host {
        for (i, (m, png)) in monitors.iter().zip(&pngs).enumerate() {
            let path = store.write(&m.id, png).map_err(|e| format!("still: {e}"))?;
            host.set_static(m, &path).map_err(|e| e.to_string())?;
            store.prune(&m.id, &path);
            // The screen as it is (a lighter scene is smaller than it).
            let screen = screens.iter().find(|s| s.id == m.id).unwrap_or(m);
            live.push(LiveScene {
                monitor: screen.clone(),
                package: packages[i].clone(),
                theme: themes[i],
                buddy,
                still: Some(path),
                view: None,
            });
        }
    }
    let primary = &recipes[0];
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(
        target: "clairlune",
        seed = base_seed,
        theme = used_theme.as_str(),
        monitors = screens.len(),
        span = span.is_some(),
        archetype = %primary.archetype,
        activity = primary.activity.as_deref().unwrap_or("-"),
        recipe_hash = %primary.hash_hex(),
        replayed,
        ms,
        memory_mb = crate::memory_mb(),
        "wallpaper applied"
    );
    let is_photo = primary.archetype == clairlune_render::img2ascii::PHOTO_ARCHETYPE;
    let display_archetype = if is_photo {
        saved_photo_meta
            .map(|m| m.name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Custom ASCII".into())
    } else {
        primary.archetype.clone()
    };
    Ok(Done::Applied {
        source,
        seed: base_seed,
        theme: used_theme,
        wanted,
        archetype: display_archetype,
        activity: primary.activity.clone(),
        is_photo,
        monitors: screens.len(),
        ms,
        live,
    })
}

/// Saves any monitor showing the user's own wallpaper before Clairlune
/// replaces it. No-op when every monitor already shows Clairlune's still.
fn remember_users_wallpaper(host: &dyn WallpaperHost, store: &StillStore) {
    match host.snapshot().map(|snap| store.remember_if_users(&snap)) {
        Ok(Ok(true)) => {
            tracing::info!(target: "clairlune", "remembered the current wallpaper for restore")
        }
        Ok(Ok(false)) => {}
        Ok(Err(e)) => {
            tracing::warn!(target: "clairlune", error = %e, "could not save the current wallpaper")
        }
        Err(e) => {
            tracing::warn!(target: "clairlune", error = %e, "could not read the current wallpaper")
        }
    }
}

/// Puts back the remembered wallpaper and removes Clairlune's stills.
pub(crate) fn restore(
    host: Option<&dyn WallpaperHost>,
    store: &StillStore,
) -> Result<Done, String> {
    let host = host.ok_or("no wallpaper host on this system")?;
    let snapshot = store
        .original()
        .map_err(|e| e.to_string())?
        .ok_or("there is no earlier wallpaper to put back")?;
    host.restore(&snapshot).map_err(|e| e.to_string())?;
    store.forget_original().map_err(|e| e.to_string())?;
    let removed = store.clear_stills();
    tracing::info!(target: "clairlune", removed, "restored the user's wallpaper");
    Ok(Done::Restored)
}

/// On-disk `photo.json` format: stores the human-readable image title alongside
/// the conversion settings (backward-compatible with `0.35.0`'s bare `AsciiConfig`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SavedPhotoMeta {
    #[serde(default)]
    pub name: String,
    #[serde(flatten)]
    pub config: clairlune_render::img2ascii::AsciiConfig,
}

pub(crate) fn read_photo_meta(dir: &Path) -> Option<SavedPhotoMeta> {
    let text = std::fs::read_to_string(dir.join("photo.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// Re-renders a saved custom ASCII wallpaper (`photo.png` + `photo.json`) when
/// monitor dimensions changed from the size it was frozen at.
fn rebuild_saved_photo(
    dir: &Path,
    width: u32,
    height: u32,
    seed: u64,
) -> Result<ScenePackage, String> {
    use clairlune_render::img2ascii::{RgbaImage, build_photo_package};
    let png_bytes = std::fs::read(dir.join("photo.png")).map_err(|e| format!("photo.png: {e}"))?;
    let ([pw, ph], rgba) =
        crate::ui::decode_png_rgba(&png_bytes).ok_or_else(|| "bad photo.png".to_string())?;
    let src = RgbaImage::new(pw as u32, ph as u32, rgba)?;
    let cfg_json =
        std::fs::read_to_string(dir.join("photo.json")).map_err(|e| format!("photo.json: {e}"))?;
    let meta: SavedPhotoMeta =
        serde_json::from_str(&cfg_json).map_err(|e| format!("photo.json: {e}"))?;
    build_photo_package(&src, &meta.config, width, height, seed)
}

fn photo_seed(photo: &PhotoSource, config_json: &str) -> u64 {
    use clairlune_scene::hash::hash_bytes;
    let mut bytes = Vec::with_capacity(config_json.len() + 256);
    bytes.extend_from_slice(photo.name.as_bytes());
    bytes.extend_from_slice(config_json.as_bytes());
    bytes.extend_from_slice(&photo.image.width.to_le_bytes());
    bytes.extend_from_slice(&photo.image.height.to_le_bytes());
    let step = (photo.image.pixels.len() / 128).max(1);
    for &b in photo.image.pixels.iter().step_by(step) {
        bytes.push(b);
    }
    hash_bytes(&bytes)
}

fn apply_photo(
    photo: &PhotoSource,
    to_library: bool,
    library_dir: &Path,
    settings: &Settings,
    host: Option<&dyn WallpaperHost>,
    store: &StillStore,
    archive: &Archive,
) -> Result<Done, String> {
    use clairlune_render::img2ascii::{
        AsciiColorMode, PHOTO_ARCHETYPE, build_photo_package, encode_rgba_png,
    };
    let started = Instant::now();
    let monitors = match host {
        Some(h) => h.monitors().map_err(|e| e.to_string())?,
        None => vec![Monitor {
            id: "default".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            primary: true,
            scale: 1,
        }],
    };
    if monitors.is_empty() {
        return Err("no monitors found".into());
    }
    let screens = monitors.clone();
    let monitors = if settings.live.lighter_on_retina && !settings.display.span {
        monitors.into_iter().map(lighter).collect()
    } else {
        monitors
    };
    let span =
        (settings.display.span && screens.len() > 1).then(|| span_of(&screens, &settings.display));
    let monitors = match &span {
        Some((whole, _, _)) => vec![whole.clone()],
        None => monitors,
    };

    let capped = photo.image.capped(1920);
    let photo_png = encode_rgba_png(capped.width, capped.height, &capped.pixels)?;
    let meta = SavedPhotoMeta {
        name: photo.name.clone(),
        config: photo.config.clone(),
    };
    let photo_json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    let config_only_json =
        serde_json::to_string_pretty(&photo.config).map_err(|e| e.to_string())?;
    let base_seed = photo_seed(photo, &config_only_json);
    let wanted = resolve_theme(&settings.theme);

    let mut packages = Vec::with_capacity(monitors.len());
    let mut recipes = Vec::with_capacity(monitors.len());
    let mut pngs = Vec::with_capacity(monitors.len());
    let mut themes = Vec::with_capacity(monitors.len());
    let mut used_theme = wanted;
    let mut primary_still = None;

    for (i, m) in monitors.iter().enumerate() {
        let seed = monitor_seed(base_seed, m);
        let pkg = build_photo_package(&capped, &photo.config, m.width, m.height, seed)?;
        let theme = if pkg.themes().contains(&wanted) {
            wanted
        } else {
            pkg.themes()[0]
        };
        let (img, palette) = pkg.still(theme, false).ok_or("scene has no frames")?;
        pngs.push(png_of(&img, palette)?);
        if i == 0 {
            used_theme = theme;
            primary_still = Some((img, palette.clone()));
        }
        recipes.push(pkg.recipe.clone());
        themes.push(theme);
        packages.push(Arc::new(pkg));
    }

    let (img, palette) = primary_still.ok_or("no monitors")?;
    let thumb = shrink(&img, 480);
    let thumb_png = png_of(&thumb, &palette)?;
    let entry_recipes = EntryRecipes {
        base_seed,
        theme: used_theme.as_str().to_string(),
        monitors: monitors
            .iter()
            .zip(&recipes)
            .map(|(m, r)| MonitorScene {
                monitor: m.id.clone(),
                width: m.width,
                height: m.height,
                recipe: r.clone(),
            })
            .collect(),
    };

    if to_library {
        let lib = crate::library::Library::open(library_dir).map_err(|e| e.to_string())?;
        let id = format!("lib_{:08x}", base_seed as u32);
        let existing = lib.get(&id);
        let item_dir = lib.item_dir(&id);
        let tmp = lib.dir().join(format!("{id}.part"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        std::fs::write(
            tmp.join("recipe.json"),
            serde_json::to_string_pretty(&entry_recipes).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::write(tmp.join("thumb.png"), &thumb_png).map_err(|e| e.to_string())?;
        std::fs::write(tmp.join("photo.png"), &photo_png).map_err(|e| e.to_string())?;
        std::fs::write(tmp.join("photo.json"), &photo_json).map_err(|e| e.to_string())?;
        for (i, png) in pngs.iter().enumerate() {
            std::fs::write(tmp.join(format!("wallpaper-{i}.png")), png)
                .map_err(|e| e.to_string())?;
        }
        for (i, pkg) in packages.iter().enumerate() {
            pkg.save(&tmp.join("scene").join(i.to_string()))
                .map_err(|e| e.to_string())?;
        }
        let item = crate::library::Item {
            id,
            name: existing
                .as_ref()
                .map(|e| e.name.clone())
                .unwrap_or_else(|| photo.name.clone()),
            created: existing
                .as_ref()
                .map_or_else(crate::timefmt::now_unix, |e| e.created),
            tags: existing.map(|e| e.tags).unwrap_or_default(),
            display: if photo.config.has_live_weather() {
                crate::library::DisplayChoice::Live
            } else {
                crate::library::DisplayChoice::Still
            },
            theme: match photo.config.color_mode {
                AsciiColorMode::Black => crate::library::ThemeChoice::Dark,
                AsciiColorMode::White => crate::library::ThemeChoice::Light,
                _ => crate::library::ThemeChoice::Follow,
            },
            buddy: crate::library::BuddyChoice::Off,
            seed: base_seed,
            archetype: PHOTO_ARCHETYPE.into(),
            activity: None,
            generator_version: clairlune_scene::GENERATOR_VERSION,
        };
        std::fs::write(
            tmp.join("item.json"),
            serde_json::to_string_pretty(&item).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&item_dir);
        std::fs::rename(&tmp, &item_dir).map_err(|e| e.to_string())?;
        return Ok(Done::SavedLibrary(item.name));
    }

    let span_still = span.as_ref().map(|_| (img.clone(), palette.clone()));
    let entry = archive
        .add_with_extras(
            &NewEntry {
                created: crate::timefmt::now_unix(),
                recipes: entry_recipes,
                pngs: pngs.clone(),
                thumb_png,
                packages: packages.clone(),
            },
            Some(photo.name.clone()),
            &[
                ("photo.png", &photo_png),
                ("photo.json", photo_json.as_bytes()),
            ],
        )
        .map_err(|e| format!("archive: {e}"))?;
    let entry_dir = archive.dir().join(&entry.name);
    let _ = archive.sweep(
        crate::timefmt::now_unix(),
        settings.archive.keep_days,
        settings.archive.max_mb.saturating_mul(1024 * 1024),
    );

    for (pkg, theme) in packages.iter_mut().zip(&themes) {
        if let Some(p) = Arc::get_mut(pkg) {
            p.keep_only(*theme);
        }
    }

    let mut live = Vec::new();
    if let Some(h) = host {
        remember_users_wallpaper(h, store);
    }
    if let (Some(host), Some((_, views, _)), Some((img, palette))) = (host, &span, &span_still) {
        for (m, view) in views {
            let part = crop(img, *view);
            let part = if m.width >= view.w * 2 - 1 && view.w > 0 {
                doubled(&part)
            } else {
                part
            };
            let png = png_of(&part, palette)?;
            let path = store
                .write(&m.id, &png)
                .map_err(|e| format!("still: {e}"))?;
            host.set_static(m, &path).map_err(|e| e.to_string())?;
            store.prune(&m.id, &path);
            live.push(LiveScene {
                monitor: m.clone(),
                package: packages[0].clone(),
                theme: themes[0],
                buddy: false,
                still: Some(path),
                view: Some(*view),
            });
        }
    } else if let Some(host) = host {
        for (i, (m, png)) in monitors.iter().zip(&pngs).enumerate() {
            let path = store.write(&m.id, png).map_err(|e| format!("still: {e}"))?;
            host.set_static(m, &path).map_err(|e| e.to_string())?;
            store.prune(&m.id, &path);
            let screen = screens.iter().find(|s| s.id == m.id).unwrap_or(m);
            live.push(LiveScene {
                monitor: screen.clone(),
                package: packages[i].clone(),
                theme: themes[i],
                buddy: false,
                still: Some(path),
                view: None,
            });
        }
    }

    let ms = started.elapsed().as_millis() as u64;
    Ok(Done::Applied {
        source: Some(entry_dir),
        seed: base_seed,
        theme: used_theme,
        wanted,
        archetype: photo.name.clone(),
        activity: None,
        is_photo: true,
        monitors: screens.len(),
        ms,
        live,
    })
}

/// The folder to export from: `source`, or the newest archive entry.
fn export_source(archive: &Archive, source: Option<&Path>) -> Result<PathBuf, String> {
    match source {
        Some(dir) => Ok(dir.to_path_buf()),
        None => {
            let entry: Entry = archive.latest().ok_or("nothing to export yet")?;
            Ok(archive.dir().join(entry.name))
        }
    }
}

fn file_stem(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "clairlune".into())
}

/// Where a saved image goes: under its wallpaper's name, or beside the one
/// saved from it earlier when that looks different (the other theme, without
/// Clawd, unsigned). The same image again is the same file.
fn free_place(dest: &Path, stem: &str, ext: &str, bytes: &[u8]) -> PathBuf {
    let first = dest.join(format!("{stem}.{ext}"));
    let free = |p: &PathBuf| match std::fs::read(p) {
        Ok(there) => there == bytes,
        Err(_) => !p.exists(),
    };
    std::iter::once(first.clone())
        .chain((2..100).map(|n| dest.join(format!("{stem}-{n}.{ext}"))))
        .find(free)
        .unwrap_or(first)
}

/// Exports a saved scene (primary monitor) as a 6 s looping GIF, played from
/// its frozen package, so it matches what was on screen.
fn export_gif(
    archive: &Archive,
    dest: &Path,
    source: Option<&Path>,
    theme: Theme,
    buddy: bool,
    sign: bool,
) -> Result<Done, String> {
    let dir = export_source(archive, source)?;
    let pkg = ScenePackage::load(&dir.join("scene").join("0"))
        .map_err(|e| format!("saved scene: {e}"))?;
    let theme = if pkg.themes().contains(&theme) {
        theme
    } else {
        pkg.themes()[0]
    };
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut gif = Vec::new();
    let stats = clairlune_render::encode_package_gif(
        &pkg,
        theme,
        buddy,
        6000,
        clairlune_render::Smoothness::Balanced,
        sign.then_some(clairlune_render::SIGNATURE),
        &mut gif,
    )
    .map_err(|e| e.to_string())?;
    let out = free_place(dest, &file_stem(&dir), "gif", &gif);
    clairlune_render::write_bytes(&out, &gif).map_err(|e| format!("{}: {e}", out.display()))?;
    tracing::info!(target: "clairlune", path = %out.display(), frames = stats.frames_written, ms = stats.elapsed_ms, "exported gif");
    Ok(Done::Exported(out))
}

/// Produces PNG bytes for an exported scene (re-rendering `scene/0` when a
/// specific theme/Clawd was requested and no live `still` overrides it).
pub(crate) fn png_bytes_for_export(
    dir: &Path,
    still: Option<&Path>,
    theme: Option<Theme>,
    buddy: Option<bool>,
    sign: bool,
) -> Result<Vec<u8>, String> {
    let bytes = if let Some(still_path) = still.filter(|p| p.is_file()) {
        std::fs::read(still_path).map_err(|e| format!("{}: {e}", still_path.display()))?
    } else if let Some(want_theme) = theme
        && let Ok(pkg) = ScenePackage::load(&dir.join("scene").join("0"))
    {
        let th = if pkg.themes().contains(&want_theme) {
            want_theme
        } else {
            pkg.themes()[0]
        };
        let (img, pal) = pkg
            .still(th, buddy.unwrap_or(false))
            .ok_or_else(|| "scene has no frames".to_string())?;
        png_of(&img, pal)?
    } else {
        let wp = dir.join("wallpaper-0.png");
        std::fs::read(&wp).map_err(|e| format!("{}: {e}", wp.display()))?
    };
    let signed = sign.then(|| signed_png(&bytes)).flatten();
    if sign && signed.is_none() {
        tracing::warn!(target: "clairlune", dir = %dir.display(), "not an indexed scene image; saved unsigned");
    }
    Ok(signed.unwrap_or(bytes))
}

/// Copies a saved scene's primary image to `dest`, signed when asked.
fn export(
    archive: &Archive,
    dest: &Path,
    source: Option<&Path>,
    still: Option<&Path>,
    theme: Option<Theme>,
    buddy: Option<bool>,
    sign: bool,
) -> Result<Done, String> {
    let dir = export_source(archive, source)?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let bytes = png_bytes_for_export(&dir, still, theme, buddy, sign)?;
    let out = free_place(dest, &file_stem(&dir), "png", &bytes);
    clairlune_render::write_bytes(&out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    tracing::info!(target: "clairlune", path = %out.display(), sign, "exported");
    Ok(Done::Exported(out))
}

/// A scene's PNG (8-bit indexed, in the scene palette's layout) with the
/// signature written in; `None` for any other kind of PNG.
pub(crate) fn signed_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let dec = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = dec.read_info().ok()?;
    let info = reader.info();
    if info.color_type != png::ColorType::Indexed || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let colors = info
        .palette
        .as_ref()?
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| clairlune_scene::Rgb {
            r: c[0],
            g: c[1],
            b: c[2],
        })
        .collect();
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    buf.truncate(frame.buffer_size());
    let mut img = IndexedImage {
        width: frame.width,
        height: frame.height,
        pixels: buf,
    };
    let palette = IndexedPalette::from_colors(colors);
    let signature =
        clairlune_render::Signature::new(img.width, img.height, clairlune_render::SIGNATURE)?;
    signature.apply(&mut img);
    png_of(&img, &palette).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_image_doesnt_replace_a_different_one() {
        let dir = std::env::temp_dir().join(format!("clairlune-free-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = |bytes: &[u8]| {
            let at = free_place(&dir, "2026_seed-7", "png", bytes);
            std::fs::write(&at, bytes).unwrap();
            at.file_name().unwrap().to_string_lossy().into_owned()
        };
        let names = [save(b"light"), save(b"dark"), save(b"light"), save(b"dark")];
        std::fs::remove_dir_all(&dir).unwrap();
        let (light, dark) = ("2026_seed-7.png", "2026_seed-7-2.png");
        assert_eq!(names, [light, dark, light, dark]);
    }

    fn monitor(w: u32, h: u32) -> Monitor {
        Monitor {
            id: r"\?\DISPLAY#TEST#1".into(),
            x: 0,
            y: 0,
            width: w,
            height: h,
            primary: true,
            scale: 1,
        }
    }

    fn want(theme: Theme) -> Want {
        Want {
            theme,
            refresh: false,
            renew: None,
            focus_pm: None,
            scrolling: true,
            exact: false,
        }
    }

    fn two_monitors() -> [Monitor; 2] {
        [
            monitor(640, 360),
            Monitor {
                id: "second".into(),
                x: 640,
                primary: false,
                scale: 1,
                ..monitor(640, 360)
            },
        ]
    }

    /// Saved recipes for these monitors, one per monitor.
    fn saved(monitors: &[Monitor], recipes: &[SceneRecipe]) -> EntryRecipes {
        EntryRecipes {
            base_seed: 5,
            theme: "dark".into(),
            monitors: monitors
                .iter()
                .zip(recipes)
                .map(|(m, r)| MonitorScene {
                    monitor: m.id.clone(),
                    width: m.width,
                    height: m.height,
                    recipe: r.clone(),
                })
                .collect(),
        }
    }

    #[test]
    fn landscape_tiles_are_levelled_within_reason() {
        // A faint two-tone haze spreads out, at most three times over.
        let mut px = Vec::new();
        for i in 0..200 {
            let v = if i % 2 == 0 { 100 } else { 140 };
            px.extend_from_slice(&[v, v, v]);
        }
        let out = stretch(&px);
        assert_eq!((out[0], out[3]), (60, 180), "{:?}", &out[..6]);
        // A full range stays as it is; one flat tone stays flat.
        let full: Vec<u8> = (0..=255u8).flat_map(|v| [v, v, v]).collect();
        let out = stretch(&full);
        assert!(out[0] < 4 && out[out.len() - 1] > 251);
        let flat = vec![90u8; 30];
        assert!(stretch(&flat).windows(2).all(|w| w[0] == w[1]));
    }

    #[test]
    fn new_scenes_happen_in_the_theme_they_are_shown_in() {
        let settings = Settings::default();
        let mut recent = Recent::default();
        for theme in [Theme::Dark, Theme::Light] {
            for seed in 0..40u64 {
                let (_, recipes, _) = scenes(
                    None,
                    seed,
                    &two_monitors(),
                    &settings,
                    &mut recent,
                    &want(theme),
                );
                for r in &recipes {
                    assert!(r.tod_for(theme).is_some(), "seed {seed}: {:?}", r.activity);
                }
            }
        }
    }

    #[test]
    fn a_theme_change_replaces_a_scene_without_that_theme() {
        let settings = Settings::default();
        let screens = two_monitors();
        let day_only = |seed| {
            let ctx = clairlune_scene::ContentContext {
                enabled_activities: vec!["tennis".into()],
                ..clairlune_scene::ContentContext::default()
            };
            compose(seed, Aspect::from_size(640, 360), &ctx)
        };
        // A scene with both themes (and no scrolling).
        let both = (9u64..)
            .map(|seed| {
                compose(
                    seed,
                    Aspect::from_size(640, 360),
                    &settings.content_context(),
                )
            })
            .find(|r| !r.is_theme_locked() && !r.is_journey())
            .unwrap();
        let day = day_only(2);
        assert!(day.tod_for(Theme::Dark).is_none());
        let entry = saved(&screens, &[both.clone(), day.clone()]);
        // Shown again in dark after the system went dark: the day-only
        // scene gives way, the other stays.
        let mut w = want(Theme::Dark);
        w.refresh = true;
        let (_, recipes, changed) = scenes(
            Some(&entry),
            0,
            &screens,
            &settings,
            &mut Recent::default(),
            &w,
        );
        assert!(changed);
        assert_eq!(recipes[0], both);
        assert!(recipes[1].tod_for(Theme::Dark).is_some());
        // The same replacement each time (no flicker between re-renders).
        let (_, again, _) = scenes(
            Some(&entry),
            0,
            &screens,
            &settings,
            &mut Recent::default(),
            &w,
        );
        assert_eq!(again[1].activity, recipes[1].activity);
        // Not a re-render (Previous): the saved scenes as they were.
        let (_, kept, changed) = scenes(
            Some(&entry),
            0,
            &screens,
            &settings,
            &mut Recent::default(),
            &want(Theme::Dark),
        );
        assert!(!changed);
        assert_eq!(kept, vec![both, day]);
    }

    #[test]
    fn no_scrolling_scenes_at_a_low_frame_rate() {
        let mut settings = Settings::default();
        settings.content.activities = vec!["hike_ridge".into(), "warm_hands".into()];
        let screens = two_monitors();
        let mut w = want(Theme::Dark);
        w.scrolling = false;
        for seed in 0..30u64 {
            let (_, recipes, _) =
                scenes(None, seed, &screens, &settings, &mut Recent::default(), &w);
            assert!(recipes.iter().all(|r| !r.is_journey()), "seed {seed}");
        }
        // A journey on screen when the frame rate drops gives way.
        let hike = {
            let ctx = clairlune_scene::ContentContext {
                enabled_activities: vec!["hike_ridge".into()],
                enabled_archetypes: vec!["mountains".into()],
                ..clairlune_scene::ContentContext::default()
            };
            compose(1, Aspect::from_size(640, 360), &ctx)
        };
        assert!(hike.is_journey());
        let (_, kept, _) = scenes(None, 2, &screens, &settings, &mut Recent::default(), &w);
        let entry = saved(&screens, &[kept[0].clone(), hike]);
        w.refresh = true;
        let (_, after, changed) = scenes(
            Some(&entry),
            0,
            &screens,
            &settings,
            &mut Recent::default(),
            &w,
        );
        assert!(changed);
        assert_eq!(after[0], kept[0]);
        assert!(!after[1].is_journey());
    }

    #[test]
    fn one_monitor_gets_a_new_scene_and_the_other_keeps_its_own() {
        let settings = Settings::default();
        let screens = two_monitors();
        let mut recent = Recent::default();
        let (_, first, _) = scenes(
            None,
            3,
            &screens,
            &settings,
            &mut recent,
            &want(Theme::Dark),
        );
        let entry = saved(&screens, &first);
        let mut w = want(Theme::Dark);
        w.renew = Some(("second".into(), 1234));
        let (_, next, changed) = scenes(Some(&entry), 0, &screens, &settings, &mut recent, &w);
        assert!(changed);
        assert_eq!(next[0], first[0]);
        assert_ne!(next[1], first[1]);
        assert!(next[1].tod_for(Theme::Dark).is_some());
    }

    #[test]
    fn saved_scenes_replay_when_the_monitor_matches() {
        let dir = std::env::temp_dir().join(format!("clairlune-apply-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let archive = Archive::open(&dir).unwrap();
        let settings = Settings::default();
        let m = monitor(640, 360);
        // A new wallpaper: composed and captured.
        let (seed, pkgs, replayed, _) = packages(
            None,
            77,
            std::slice::from_ref(&m),
            &settings,
            &mut Recent::default(),
            &want(Theme::Dark),
        )
        .unwrap();
        assert_eq!((seed, replayed), (77, 0));
        let recipes = EntryRecipes {
            base_seed: seed,
            theme: "dark".into(),
            monitors: vec![MonitorScene {
                monitor: m.id.clone(),
                width: 640,
                height: 360,
                recipe: pkgs[0].recipe.clone(),
            }],
        };
        let entry = archive
            .add(&NewEntry {
                created: 1,
                recipes: recipes.clone(),
                pngs: vec![vec![0; 4]],
                thumb_png: vec![0; 4],
                packages: pkgs.into_iter().map(Arc::new).collect(),
            })
            .unwrap();
        let entry_dir = archive.dir().join(&entry.name);
        let src = Source {
            recipes: &recipes,
            dir: Some(&entry_dir),
            theme: None,
            buddy: None,
            renew: None,
            refresh: false,
        };
        // Same monitor: replayed from the package.
        let (_, again, replayed, _) = packages(
            Some(src),
            0,
            std::slice::from_ref(&m),
            &settings,
            &mut Recent::default(),
            &want(Theme::Dark),
        )
        .unwrap();
        assert_eq!(replayed, 1);
        assert_eq!(again[0].recipe, recipes.monitors[0].recipe);
        // A different size: rendered again from the recipe.
        let (_, resized, replayed, _) = packages(
            Some(src),
            0,
            &[monitor(800, 450)],
            &settings,
            &mut Recent::default(),
            &want(Theme::Dark),
        )
        .unwrap();
        assert_eq!(replayed, 0);
        assert_eq!((resized[0].width, resized[0].height), (800, 450));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_pngs_are_signed_in_a_corner_only() {
        use clairlune_scene::{BuildOptions, ContentContext};
        let recipe = compose(7, Aspect::from_size(16, 9), &ContentContext::default());
        let theme = if recipe.tod_for(Theme::Dark).is_some() {
            Theme::Dark
        } else {
            Theme::Light
        };
        let opts = BuildOptions {
            width: 1280,
            height: 720,
            theme,
            buddy: true,
        };
        let still = clairlune_render::render_still(&recipe, &opts, None).unwrap();
        let plain = png_of(&still.image, &still.palette).unwrap();
        let signed = signed_png(&plain).expect("a scene's PNG signs");
        let (size, a) = crate::ui::decode_png_rgba(&plain).unwrap();
        let (size_b, b) = crate::ui::decode_png_rgba(&signed).unwrap();
        assert_eq!(size, size_b);
        let w = size[0];
        let differ: Vec<usize> = (0..a.len() / 4)
            .filter(|&i| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4])
            .collect();
        assert!(!differ.is_empty(), "nothing was written");
        assert!(
            differ
                .iter()
                .all(|&i| i % w > w / 2 && i / w > size[1] * 9 / 10),
            "signed outside the bottom-right corner"
        );
        // Not a scene's PNG: left to be copied as it is.
        let rgba = image_rgba_png();
        assert!(signed_png(&rgba).is_none());
    }

    /// A small RGBA PNG (not indexed).
    fn image_rgba_png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 2, 2);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255; 16]).unwrap();
        }
        out
    }

    #[test]
    fn a_wallpapers_seed_brings_it_back() {
        // Wallpapers made after others (the recent picks steer which seeds
        // are taken), then each made again from its seed alone, with other
        // recent picks: the same scenes on both monitors.
        let settings = Settings::default();
        let two = [
            monitor(640, 360),
            Monitor {
                id: "second".into(),
                x: 640,
                primary: false,
                scale: 1,
                ..monitor(640, 360)
            },
        ];
        let mut recent = Recent::default();
        let mut other = Recent::default();
        let exact = Want {
            exact: true,
            ..want(Theme::Dark)
        };
        for seed in 0..12u64 {
            let (base, made, _) =
                scenes(None, seed, &two, &settings, &mut recent, &want(Theme::Dark));
            assert_eq!(made[0].seed, base, "the primary's seed is the wallpaper's");
            let (again_base, again, _) = scenes(None, base, &two, &settings, &mut other, &exact);
            assert_eq!((again_base, &again), (base, &made), "seed {seed}");
        }
    }

    #[test]
    fn seeds_are_picked_like_compose_weighs_the_recent_ones() {
        let last = |activity: &str, archetype: &str| HistoryEntry {
            activity: Some(activity.into()),
            archetype: archetype.into(),
            platform: "rock_ledge".into(),
            prop: None,
        };
        use clairlune_scene::ContentContext;
        let r = compose(3, Aspect::from_size(16, 9), &ContentContext::default());
        let a = r.activity.clone().unwrap();
        assert_eq!(welcome(&r, &[]), 1.0);
        assert_eq!(welcome(&r, &[last(&a, "elsewhere")]), 0.0);
        let before = [last(&a, "elsewhere"), last("x", &r.archetype)];
        assert!((welcome(&r, &before) - 0.8 * 0.25).abs() < 1e-9);
        // With one activity on, it's the only choice: still a scene.
        let ctx = ContentContext {
            enabled_activities: vec![a.clone()],
            ..ContentContext::default()
        };
        let (_, r) = pick_seed(5, &[last(&a, "x")], |s| {
            compose(s, Aspect::from_size(16, 9), &ctx)
        });
        assert_eq!(r.activity.as_deref(), Some(a.as_str()));
    }

    #[test]
    fn recent_picks_keep_wallpapers_and_monitors_apart() {
        let settings = Settings::default();
        let path =
            std::env::temp_dir().join(format!("clairlune-recent-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut recent = Recent::load(path.clone());
        let two = [
            monitor(640, 360),
            Monitor {
                id: "second".into(),
                x: 640,
                primary: false,
                scale: 1,
                ..monitor(640, 360)
            },
        ];
        let mut last: Option<String> = None;
        for seed in 0..20u64 {
            let (_, recipes, _) =
                scenes(None, seed, &two, &settings, &mut recent, &want(Theme::Dark));
            let acts: Vec<_> = recipes.iter().map(|r| r.activity.clone()).collect();
            // The two monitors of one wallpaper differ...
            assert_ne!(acts[0], acts[1], "seed {seed}");
            // ...and a wallpaper doesn't start with the activity just shown.
            assert_ne!(acts[0], last, "seed {seed}");
            last = acts[1].clone();
        }
        assert_eq!(recent.entries().len(), Recent::KEEP);
        // The list survives a restart.
        assert_eq!(Recent::load(path.clone()).entries(), recent.entries());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn thumbnails_shrink_to_width() {
        let img = IndexedImage {
            width: 1920,
            height: 1080,
            pixels: vec![3; 1920 * 1080],
        };
        let t = shrink(&img, 480);
        assert_eq!((t.width, t.height), (480, 270));
        assert!(t.pixels.iter().all(|&p| p == 3));
    }

    #[test]
    fn span_covers_every_monitor_with_its_own_part() {
        let m = |id: &str, x: i32, y: i32, w: u32, h: u32, primary: bool| Monitor {
            id: id.into(),
            x,
            y,
            width: w,
            height: h,
            primary,
            scale: 1,
        };
        // A taller primary and a smaller monitor to its right, lower down.
        let display = crate::settings::DisplaySettings::default();
        let (whole, views, focus) = span_of(
            &[
                m("a", 0, 0, 2560, 1440, true),
                m("b", 2560, 180, 1920, 1080, false),
            ],
            &display,
        );
        assert_eq!((whole.width, whole.height), (4480, 1440));
        // The scene centres on the primary.
        assert_eq!(focus, 1280 * 1000 / 4480);
        assert_eq!(
            views[0].1,
            PixelRect {
                x: 0,
                y: 0,
                w: 2560,
                h: 1440
            }
        );
        assert_eq!(
            views[1].1,
            PixelRect {
                x: 2560,
                y: 180,
                w: 1920,
                h: 1080
            }
        );
        // A monitor to the left of the primary (negative coordinates).
        let (whole, views, _) = span_of(
            &[
                m("a", 0, 0, 1920, 1080, true),
                m("b", -1920, 0, 1920, 1080, false),
            ],
            &display,
        );
        assert_eq!(whole.width, 3840);
        assert_eq!(views[0].1.x, 1920);
        assert_eq!(views[1].1.x, 0);
    }

    /// Records what each monitor was set to.
    struct FakeHost {
        monitors: Vec<Monitor>,
        set: std::sync::Mutex<Vec<(String, PathBuf)>>,
    }

    impl WallpaperHost for FakeHost {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn capabilities(&self) -> clairlune_platform::Capabilities {
            clairlune_platform::Capabilities {
                per_monitor: true,
                live: false,
            }
        }
        fn monitors(&self) -> Result<Vec<Monitor>, clairlune_platform::PlatformError> {
            Ok(self.monitors.clone())
        }
        fn current(
            &self,
            _: &Monitor,
        ) -> Result<Option<PathBuf>, clairlune_platform::PlatformError> {
            Ok(None)
        }
        fn set_static(
            &self,
            m: &Monitor,
            path: &Path,
        ) -> Result<(), clairlune_platform::PlatformError> {
            self.set
                .lock()
                .unwrap()
                .push((m.id.clone(), path.to_path_buf()));
            Ok(())
        }
        fn snapshot(
            &self,
        ) -> Result<clairlune_platform::Snapshot, clairlune_platform::PlatformError> {
            Ok(clairlune_platform::Snapshot {
                monitors: Vec::new(),
                position: None,
            })
        }
        fn restore(
            &self,
            _: &clairlune_platform::Snapshot,
        ) -> Result<(), clairlune_platform::PlatformError> {
            Ok(())
        }
    }

    #[test]
    fn a_retina_screen_in_a_spread_gets_its_part_doubled() {
        // A 1x monitor, and a Retina one under it (macOS: positions in
        // points). The scene is drawn at 1x; the Retina screen's still is its
        // part, pixel-doubled to its own size, and live plays the part.
        let dir = std::env::temp_dir().join(format!("clairlune-retina-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let host = FakeHost {
            monitors: vec![
                Monitor {
                    id: "main".into(),
                    x: 0,
                    y: 0,
                    width: 640,
                    height: 360,
                    primary: true,
                    scale: 1,
                },
                Monitor {
                    id: "laptop".into(),
                    x: 80,
                    y: 360,
                    width: 960,
                    height: 600,
                    primary: false,
                    scale: 2,
                },
            ],
            set: std::sync::Mutex::new(Vec::new()),
        };
        let store = StillStore::new(dir.join("current")).unwrap();
        let archive = Archive::open(dir.join("archive")).unwrap();
        let mut settings = Settings::default();
        settings.display.span = true;
        let done = apply(
            None,
            (5, false),
            &settings,
            true,
            Some(&host),
            &store,
            &archive,
            &mut Recent::default(),
            None,
            true,
        )
        .unwrap();
        let Done::Applied { live, .. } = done else {
            panic!("applied")
        };
        assert_eq!((live[0].package.width, live[0].package.height), (640, 660));
        assert_eq!(
            live[1].view,
            Some(PixelRect {
                x: 80,
                y: 360,
                w: 480,
                h: 300
            })
        );
        let set = host.set.lock().unwrap();
        let size = |path: &Path| {
            let dec =
                png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
            let info = dec.read_info().unwrap().info().clone();
            (info.width, info.height)
        };
        assert_eq!(size(&set[0].1), (640, 360));
        assert_eq!(size(&set[1].1), (960, 600));
        drop(set);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Span mode end to end: one scene the size of both monitors, archived
    /// once; each monitor gets a still of its own size cut from it, and a live
    /// scene showing its part, with the focal group on the primary monitor.
    #[test]
    fn span_mode_spreads_one_scene_across_the_monitors() {
        let dir = std::env::temp_dir().join(format!("clairlune-span-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let host = FakeHost {
            monitors: vec![
                Monitor {
                    id: "left".into(),
                    x: 0,
                    y: 0,
                    width: 640,
                    height: 360,
                    primary: true,
                    scale: 1,
                },
                Monitor {
                    id: "right".into(),
                    x: 640,
                    y: 40,
                    width: 480,
                    height: 270,
                    primary: false,
                    scale: 1,
                },
            ],
            set: std::sync::Mutex::new(Vec::new()),
        };
        let store = StillStore::new(dir.join("current")).unwrap();
        let archive = Archive::open(dir.join("archive")).unwrap();
        let mut settings = Settings::default();
        settings.display.span = true;
        let done = apply(
            None,
            (11, false),
            &settings,
            true,
            Some(&host),
            &store,
            &archive,
            &mut Recent::default(),
            None,
            true,
        )
        .unwrap();
        let Done::Applied { live, monitors, .. } = done else {
            panic!("applied")
        };
        assert_eq!(monitors, 2);
        assert_eq!(live.len(), 2);
        // One scene, the size of the bounding box, shared by both.
        assert!(Arc::ptr_eq(&live[0].package, &live[1].package));
        assert_eq!((live[0].package.width, live[0].package.height), (1120, 360));
        assert_eq!(
            live[0].view,
            Some(PixelRect {
                x: 0,
                y: 0,
                w: 640,
                h: 360
            })
        );
        assert_eq!(
            live[1].view,
            Some(PixelRect {
                x: 640,
                y: 40,
                w: 480,
                h: 270
            })
        );
        // Each monitor's still is its own size.
        let set = host.set.lock().unwrap();
        assert_eq!(set.len(), 2);
        for ((id, path), m) in set.iter().zip(&host.monitors) {
            assert_eq!(id, &m.id);
            let dec =
                png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
            let info = dec.read_info().unwrap().info().clone();
            assert_eq!((info.width, info.height), (m.width, m.height));
        }
        // The focal group sits on the primary (left) monitor.
        let graph = live[0].package.graph(live[0].theme).unwrap();
        let track = graph.character.unwrap();
        if !track.flies() {
            let (lo, hi) = track.x_range();
            assert!(
                hi < 640 && lo >= 0,
                "the group at {lo}..{hi} isn't on the primary monitor"
            );
        }
        // Archived once, as one scene.
        assert_eq!(archive.entries().len(), 1);
        drop(set);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_then_apply_remembers_the_users_wallpaper_again() {
        struct StatefulHost {
            monitors: Vec<Monitor>,
            wallpapers: std::sync::Mutex<Vec<(String, Option<PathBuf>)>>,
        }
        impl WallpaperHost for StatefulHost {
            fn name(&self) -> &'static str {
                "stateful"
            }
            fn capabilities(&self) -> clairlune_platform::Capabilities {
                clairlune_platform::Capabilities {
                    per_monitor: true,
                    live: false,
                }
            }
            fn monitors(&self) -> Result<Vec<Monitor>, clairlune_platform::PlatformError> {
                Ok(self.monitors.clone())
            }
            fn current(
                &self,
                m: &Monitor,
            ) -> Result<Option<PathBuf>, clairlune_platform::PlatformError> {
                Ok(self
                    .wallpapers
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|(id, _)| id == &m.id)
                    .and_then(|(_, p)| p.clone()))
            }
            fn set_static(
                &self,
                m: &Monitor,
                path: &Path,
            ) -> Result<(), clairlune_platform::PlatformError> {
                let mut w = self.wallpapers.lock().unwrap();
                match w.iter_mut().find(|(id, _)| id == &m.id) {
                    Some(entry) => entry.1 = Some(path.to_path_buf()),
                    None => w.push((m.id.clone(), Some(path.to_path_buf()))),
                }
                Ok(())
            }
            fn snapshot(
                &self,
            ) -> Result<clairlune_platform::Snapshot, clairlune_platform::PlatformError>
            {
                Ok(clairlune_platform::Snapshot {
                    monitors: self.wallpapers.lock().unwrap().clone(),
                    position: Some(4),
                })
            }
            fn restore(
                &self,
                snap: &clairlune_platform::Snapshot,
            ) -> Result<(), clairlune_platform::PlatformError> {
                *self.wallpapers.lock().unwrap() = snap.monitors.clone();
                Ok(())
            }
        }

        let dir =
            std::env::temp_dir().join(format!("clairlune-restore-cycle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let user_pic = dir.join("user-sea.jpg");
        let host = StatefulHost {
            monitors: vec![Monitor {
                id: "m1".into(),
                x: 0,
                y: 0,
                width: 640,
                height: 360,
                primary: true,
                scale: 1,
            }],
            wallpapers: std::sync::Mutex::new(vec![("m1".into(), Some(user_pic.clone()))]),
        };
        let store = StillStore::new(dir.join("current")).unwrap();
        let archive = Archive::open(dir.join("archive")).unwrap();
        let settings = Settings::default();

        // First apply snapshots the user's wallpaper and sets Clairlune's still.
        apply(
            None,
            (3, false),
            &settings,
            true,
            Some(&host),
            &store,
            &archive,
            &mut Recent::default(),
            None,
            true,
        )
        .unwrap();
        assert_ne!(
            host.current(&host.monitors[0]).unwrap(),
            Some(user_pic.clone())
        );

        // Restore puts the user's wallpaper back and clears the saved snapshot.
        assert!(matches!(
            restore(Some(&host), &store).unwrap(),
            Done::Restored
        ));
        assert_eq!(
            host.current(&host.monitors[0]).unwrap(),
            Some(user_pic.clone())
        );
        assert_eq!(store.original().unwrap(), None);

        // Resuming in the same session applies again and must remember the user's
        // wallpaper before overwriting it, so a second Restore still succeeds.
        apply(
            None,
            (7, false),
            &settings,
            true,
            Some(&host),
            &store,
            &archive,
            &mut Recent::default(),
            None,
            true,
        )
        .unwrap();
        assert!(matches!(
            restore(Some(&host), &store).unwrap(),
            Done::Restored
        ));
        assert_eq!(host.current(&host.monitors[0]).unwrap(), Some(user_pic));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_photo_saves_to_library_applies_and_rebuilds_when_screen_size_changes() {
        use clairlune_render::img2ascii::{AsciiConfig, inspire_sample};
        let (_, img) = inspire_sample(1, true);
        let photo = PhotoSource {
            name: "Horizon sun".into(),
            image: img,
            config: AsciiConfig {
                columns: 80,
                weather: "fireflies".into(),
                ..AsciiConfig::default()
            },
        };
        let dir =
            std::env::temp_dir().join(format!("clairlune-photo-apply-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = StillStore::new(dir.join("current")).unwrap();
        let archive = Archive::open(dir.join("archive")).unwrap();
        let lib_dir = dir.join("library");
        let settings = Settings::default();

        // 1. Save directly into the Library without changing the wallpaper.
        let saved_lib = apply_photo(&photo, true, &lib_dir, &settings, None, &store, &archive)
            .expect("library save");
        assert!(matches!(saved_lib, Done::SavedLibrary(ref n) if n == "Horizon sun"));
        let lib = crate::library::Library::open(&lib_dir).unwrap();
        let items = lib.items();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].display, crate::library::DisplayChoice::Live);

        // 2. Re-applying that Library item onto a monitor of a DIFFERENT resolution
        //    rebuilds cleanly from photo.png + photo.json.
        let item_dir = lib.item_dir(&items[0].id);
        let entry_recipes: EntryRecipes =
            serde_json::from_str(&std::fs::read_to_string(item_dir.join("recipe.json")).unwrap())
                .unwrap();
        let new_monitors = [monitor(800, 450)];
        let (_, pkgs, replayed, _) = packages(
            Some(Source {
                recipes: &entry_recipes,
                dir: Some(&item_dir),
                theme: None,
                buddy: Some(false),
                renew: None,
                refresh: true,
            }),
            0,
            &new_monitors,
            &settings,
            &mut Recent::default(),
            &want(Theme::Light),
        )
        .expect("rebuilds at new monitor size");
        assert_eq!(replayed, 0);
        assert_eq!((pkgs[0].width, pkgs[0].height), (800, 450));

        // 3. Applying as wallpaper writes photo.png + photo.json into the Archive BEFORE
        //    measuring Entry.bytes, preserves `entry.label`, and saving that Archive entry
        //    to the Library reuses the deterministic ID without duplicating.
        let host = FakeHost {
            monitors: vec![monitor(640, 360)],
            set: std::sync::Mutex::new(Vec::new()),
        };
        let applied = apply_photo(
            &photo,
            false,
            &lib_dir,
            &settings,
            Some(&host),
            &store,
            &archive,
        )
        .expect("apply photo wallpaper");
        assert!(
            matches!(applied, Done::Applied { is_photo: true, ref archetype, .. } if archetype == "Horizon sun")
        );
        let arch_entry = archive.latest().expect("archived photo");
        assert_eq!(arch_entry.label.as_deref(), Some("Horizon sun"));
        let arch_dir = archive.dir().join(&arch_entry.name);
        let photo_png_bytes = std::fs::metadata(arch_dir.join("photo.png")).unwrap().len();
        assert!(
            arch_entry.bytes > photo_png_bytes,
            "entry.bytes ({}) must include photo.png ({photo_png_bytes})",
            arch_entry.bytes
        );
        let saved_from_arch = lib.save_entry(&arch_dir, &arch_entry, 999).unwrap();
        assert_eq!(
            saved_from_arch.id, items[0].id,
            "deterministic ID prevents duplicate"
        );
        assert_eq!(saved_from_arch.name, "Horizon sun");
        assert_eq!(lib.items().len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
