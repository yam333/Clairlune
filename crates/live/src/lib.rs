//! Clairlune's live wallpaper: a saved scene
//! plays behind the desktop icons.
//!
//! [`Player`] keeps the frame between ticks with the incremental compositor
//! and writes only the rectangles that changed into a 0RGB buffer, which the
//! presenter copies to the screen as damage. The pixels come from the same
//! compositor as the still PNG, with the same palette, so the first live
//! frame (at the hero time) is the static wallpaper, except that on a GPU
//! the particles sit at their own sub-cell positions ([`Player::set_smooth`])
//! instead of the cell grid.

use change::{Cells, Change, Picture};
use clairlune_render::clock::Clock;
use clairlune_render::{IncrementalFrame, IndexedImage, PixelRect, ScenePackage};
use clairlune_scene::Theme;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod change;
pub mod cover;
#[cfg(windows)]
pub mod d3d11;
#[cfg(windows)]
pub mod desktop;
pub mod dirty;
pub mod gpu;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(target_os = "macos")]
pub mod menu_bar;
#[cfg(target_os = "macos")]
pub mod surface;

pub use change::Leaving;

/// What a screen that plays shows from now on ([`Player`]s change in place,
/// in the windows they have).
pub enum Next {
    /// The scene it plays.
    Same,
    /// This one, once the old one has left that way.
    Scene(Box<Player>, Leaving),
}

/// What a maximized or full-screen app pauses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoverPolicy {
    /// The monitor it covers.
    #[default]
    ThatMonitor,
    /// Every monitor.
    AllMonitors,
    /// Nothing.
    Off,
}

/// What one frame cost, for budgets and logs.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    /// Pixels uploaded or copied, over all monitors.
    pub pixels: u64,
    /// Rectangles uploaded or copied.
    pub rects: usize,
    /// Monitors paused because a window covers them.
    pub covered: usize,
    /// Paused everywhere: the session is locked or the displays are off.
    pub away: bool,
    /// Presents that waited over 50 ms for the swapchain (the compositor
    /// holding frames back).
    pub stalls: usize,
    /// Time spent compositing, uploading and presenting.
    pub busy: Duration,
    /// Of which uploading, and drawing plus presenting.
    pub upload: Duration,
    pub present: Duration,
}

/// Shared full-scene compositor when one [`ScenePackage`] is spread across
/// several monitors: composites once per tick instead of once per monitor.
struct SharedSpread {
    frame: IncrementalFrame,
    /// `(t_ms, clock)` currently in `frame`.
    at: Option<(u64, Clock)>,
    /// Incremented whenever `frame` advances to a new instant.
    seq: u64,
    journey_top: Option<u32>,
}

enum FrameSource {
    /// Whole-package player (one scene per monitor): composites directly.
    Direct(IncrementalFrame),
    /// One monitor's crop of a spread scene.
    Shared {
        shared: Arc<Mutex<SharedSpread>>,
        own: IndexedImage,
        /// Rectangles (in package coordinates) drawn onto `own` on this
        /// monitor's last `advance`.
        drawn: Vec<PixelRect>,
        seen_seq: u64,
        synced: bool,
    },
}

/// Plays one saved scene, one frame at a time.
pub struct Player {
    pkg: Arc<ScenePackage>,
    theme: Theme,
    buddy: bool,
    source: FrameSource,
    /// Palette index to 0RGB.
    colors: [u32; 256],
    /// Scene time when playback started (the hero time, so the first frame
    /// is the still), and when that was.
    t0: u64,
    started: Instant,
    /// `Clock::Live` (particles on the cell grid) or `Clock::Smooth`.
    clock: Clock,
    /// The part of the frame this player shows (one monitor of a scene
    /// spread over several); the whole frame otherwise.
    view: PixelRect,
    /// The scene before this one still leaves, since then.
    change: Option<(Box<Change>, Instant)>,
    /// The next frame differs all over: a change begins or is over.
    all_new: bool,
}

impl Player {
    /// `None` if the scene has no such theme.
    pub fn new(pkg: Arc<ScenePackage>, theme: Theme, buddy: bool) -> Option<Player> {
        if pkg.width == 0 || pkg.height == 0 {
            return None;
        }
        let frame = pkg.incremental(theme)?;
        let colors = palette_colors(&pkg, theme)?;
        let t0 = pkg.hero_ms(theme)?;
        let view = PixelRect {
            x: 0,
            y: 0,
            w: pkg.width,
            h: pkg.height,
        };
        Some(Player {
            pkg,
            theme,
            buddy,
            source: FrameSource::Direct(frame),
            colors,
            t0,
            started: Instant::now(),
            clock: Clock::Live,
            view,
            change: None,
            all_new: false,
        })
    }

    /// A player showing only `view` of the scene's frame (span mode: each
    /// monitor shows its part of one scene). Every method then works in the
    /// view's own coordinates. `None` if the scene has no such theme or the
    /// view isn't inside the frame.
    pub fn new_view(
        pkg: Arc<ScenePackage>,
        theme: Theme,
        buddy: bool,
        view: PixelRect,
    ) -> Option<Player> {
        Self::build_view(pkg, theme, buddy, view, None)
    }

    fn build_view(
        pkg: Arc<ScenePackage>,
        theme: Theme,
        buddy: bool,
        view: PixelRect,
        existing: Option<Arc<Mutex<SharedSpread>>>,
    ) -> Option<Player> {
        let inside =
            |at: u32, len: u32, room: u32| at.checked_add(len).is_some_and(|end| end <= room);
        if view.w == 0
            || view.h == 0
            || !inside(view.x, view.w, pkg.width)
            || !inside(view.y, view.h, pkg.height)
        {
            return None;
        }
        let colors = palette_colors(&pkg, theme)?;
        let t0 = pkg.hero_ms(theme)?;
        let shared = match existing {
            Some(s) => s,
            None => {
                let frame = pkg.incremental(theme)?;
                let journey_top = pkg.journey_band_top(theme);
                Arc::new(Mutex::new(SharedSpread {
                    frame,
                    at: None,
                    seq: 0,
                    journey_top,
                }))
            }
        };
        let (own, synced) = {
            let guard = shared.lock().unwrap_or_else(|e| e.into_inner());
            let mut own = IndexedImage::new(view.w, view.h);
            copy_crop(guard.frame.image(), view, &whole_rect(view), &mut own);
            (own, guard.at.is_none())
        };
        Some(Player {
            pkg,
            theme,
            buddy,
            source: FrameSource::Shared {
                shared,
                own,
                drawn: Vec::new(),
                seen_seq: 0,
                synced,
            },
            colors,
            t0,
            started: Instant::now(),
            clock: Clock::Live,
            view,
            change: None,
            all_new: false,
        })
    }

    /// Whether this player plays the same `(package, theme, buddy)` scene, so
    /// another monitor can share its spread compositor via [`Player::with_view`].
    pub fn shares_scene(&self, pkg: &Arc<ScenePackage>, theme: Theme, buddy: bool) -> bool {
        Arc::ptr_eq(&self.pkg, pkg) && self.theme == theme && self.buddy == buddy
    }

    /// Particles at sub-cell positions (`Clock::Smooth`), for presenters on
    /// a GPU: a higher frame rate then moves them smoothly. Off by default,
    /// so the first frame is the still exactly; the CPU fallback keeps it
    /// off.
    pub fn set_smooth(&mut self, on: bool) {
        self.clock = if on { Clock::Smooth } else { Clock::Live };
    }

    /// Whether this player already plays that: the same scene, the same way.
    /// (A picture made into text is known by its pixels only.)
    pub fn plays(
        &self,
        pkg: &Arc<ScenePackage>,
        theme: Theme,
        buddy: bool,
        view: Option<PixelRect>,
    ) -> bool {
        self.shows_the_scene_of(pkg)
            && (self.theme, self.buddy) == (theme, buddy)
            && self.view
                == view.unwrap_or(PixelRect {
                    x: 0,
                    y: 0,
                    w: pkg.width,
                    h: pkg.height,
                })
    }

    /// Whether `pkg` is the scene this player plays, in any theme.
    pub fn shows_the_scene_of(&self, pkg: &Arc<ScenePackage>) -> bool {
        Arc::ptr_eq(&self.pkg, pkg)
            || (!is_photo(pkg)
                && self.pkg.recipe == pkg.recipe
                && (self.pkg.width, self.pkg.height) == (pkg.width, pkg.height))
    }

    /// Makes this player come after `old` on the same screen: from
    /// [`Player::begin_change`] on it shows the old scene leave and its own
    /// being typed, and then plays. The sizes must be the same.
    pub fn come_after(&mut self, old: &Player, leaving: Leaving, seed: u64) {
        self.change = None;
        if self.size() != old.size() {
            self.all_new = true;
            return;
        }
        self.advance_scene(self.t0);
        let (from, to) = (old.picture(), self.picture());
        let bare = self.pkg.background(self.theme);
        let (view, width) = (self.view, self.pkg.width);
        let bare = |x: u32, y: u32| {
            bare.map_or(0, |b| {
                b.pixels[((view.y + y) * width + view.x + x) as usize]
            })
        };
        let change = Change::new(&from, &to, bare, leaving, seed);
        self.begin(Box::new(change), leaving, Instant::now());
    }

    /// The change begins now (every screen's at the same time, once all are
    /// ready).
    pub fn begin_change(&mut self, now: Instant, leaving: Leaving) {
        if let Some((change, _)) = self.change.take() {
            self.begin(change, leaving, now);
        }
    }

    fn begin(&mut self, change: Box<Change>, leaving: Leaving, now: Instant) {
        // The scene holds still until the change is over.
        self.started = now + Duration::from_millis(Change::ms(leaving));
        self.change = Some((change, now));
        self.all_new = true;
    }

    /// Whether the scene before this one is still leaving, or this one
    /// coming.
    pub fn is_changing(&self) -> bool {
        self.change.is_some() && Instant::now() < self.started
    }

    /// The change as it is `ms` after its start, whatever the time; the
    /// rectangles that changed. `None` without one (tests, pictures of it).
    #[doc(hidden)]
    pub fn step_change(&mut self, ms: u64) -> Option<Vec<PixelRect>> {
        self.change.as_mut().map(|(change, _)| change.step(ms))
    }

    /// How long a change takes, in milliseconds.
    pub fn change_ms(leaving: Leaving) -> u64 {
        Change::ms(leaving)
    }

    /// Lets go of a change that's over, also where nobody saw it end.
    pub fn rest(&mut self) {
        if self.change.is_some() && !self.is_changing() {
            self.change = None;
            self.all_new = true;
        }
    }

    /// What's on screen, for a change to start from.
    fn picture(&self) -> Picture {
        if let Some((change, _)) = &self.change {
            return change.picture();
        }
        let (w, h) = self.size();
        let cells = match self.pkg.graph(self.theme).map(|g| &g.grid) {
            Some(g) => Cells::over(
                w,
                h,
                g.origin_x as i32 - self.view.x as i32,
                g.origin_y as i32 - self.view.y as i32,
                g.cell_w,
                g.cell_h,
            ),
            None => Cells::over(w, h, 0, 0, 8, 16),
        };
        Picture {
            image: self.image().clone(),
            colors: self.colors,
            parts: change::parts(is_photo(&self.pkg)),
            cells,
        }
    }

    /// Another player of the same scene at the same moment, showing `view`
    /// of it (one scene on several screens, each showing its part) and sharing
    /// one full-scene compositor when spread. `None` if the view isn't inside
    /// the frame.
    pub fn with_view(&self, view: PixelRect) -> Option<Player> {
        let existing = match &self.source {
            FrameSource::Shared { shared, .. } => Some(shared.clone()),
            FrameSource::Direct(_) => None,
        };
        let mut p = Self::build_view(self.pkg.clone(), self.theme, self.buddy, view, existing)?;
        p.t0 = self.t0;
        p.started = self.started;
        p.clock = self.clock;
        Some(p)
    }

    /// Whether the scene is a journey (its whole frame moves every tick).
    pub fn is_journey(&self) -> bool {
        self.pkg
            .graph(self.theme)
            .is_some_and(|g| g.journey.is_some())
    }

    /// The size of what this player shows.
    pub fn size(&self) -> (u32, u32) {
        (self.view.w, self.view.h)
    }

    /// The player's current frame (its view) as palette indices.
    pub fn image(&self) -> &IndexedImage {
        if let Some((change, _)) = &self.change {
            return change.image();
        }
        match &self.source {
            FrameSource::Direct(frame) => frame.image(),
            FrameSource::Shared { own, .. } => own,
        }
    }

    /// Palette indices of `w` pixels of row `y` from column `x`, in the
    /// view's coordinates.
    pub fn index_row(&self, x: u32, y: u32, w: u32) -> &[u8] {
        let img = self.image();
        let a = y as usize * img.width as usize + x as usize;
        &img.pixels[a..a + w as usize]
    }

    /// The palette as 0RGB, by index.
    pub fn colors(&self) -> &[u32; 256] {
        match &self.change {
            Some((change, _)) => change.colors(),
            None => &self.colors,
        }
    }

    /// Scene time now: the hero time plus the time since playback started.
    /// A pause only stops drawing; the next frame shows the time it is.
    pub fn now_ms(&self) -> u64 {
        self.t0 + self.started.elapsed().as_millis() as u64
    }

    /// Moves to `t_ms`; returns the rectangles that changed, in the view's
    /// coordinates (changes outside the view are left out). While the scene
    /// before this one leaves, moves that on instead.
    pub fn advance(&mut self, t_ms: u64) -> Vec<PixelRect> {
        self.rest();
        let rects = match &mut self.change {
            Some((change, since)) => change.step(since.elapsed().as_millis() as u64),
            None => self.advance_scene(t_ms),
        };
        if std::mem::take(&mut self.all_new) {
            return vec![whole_rect(self.view)];
        }
        rects
    }

    fn advance_scene(&mut self, t_ms: u64) -> Vec<PixelRect> {
        let v = self.view;
        match &mut self.source {
            FrameSource::Direct(frame) => self
                .pkg
                .advance(frame, self.theme, self.buddy, t_ms, self.clock)
                .unwrap_or_default(),
            FrameSource::Shared {
                shared,
                own,
                drawn,
                seen_seq,
                synced,
            } => {
                let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                let reuse = *seen_seq < guard.seq
                    && guard.at.is_some_and(|(s_t, s_clock)| {
                        s_clock == self.clock && t_ms.abs_diff(s_t) <= 4
                    });
                if !reuse {
                    let _ = self.pkg.advance(
                        &mut guard.frame,
                        self.theme,
                        self.buddy,
                        t_ms,
                        self.clock,
                    );
                    guard.at = Some((t_ms, self.clock));
                    guard.seq = guard.seq.wrapping_add(1);
                }
                *seen_seq = guard.seq;
                let now_drawn = guard.frame.drawn();
                if !*synced {
                    let all = whole_rect(v);
                    copy_crop(guard.frame.image(), v, &all, own);
                    drawn.clear();
                    drawn.extend(now_drawn.iter().copied().filter(|r| overlaps(*r, v)));
                    *synced = true;
                    return vec![all];
                }
                let mut changed: Vec<PixelRect> = match guard.journey_top {
                    Some(top) => {
                        let top = top.min(self.pkg.height);
                        let above = |r: &PixelRect| -> Option<PixelRect> {
                            let y1 = (r.y + r.h).min(top);
                            (r.y < y1).then(|| PixelRect { h: y1 - r.y, ..*r })
                        };
                        let mut list: Vec<PixelRect> = drawn
                            .iter()
                            .chain(now_drawn)
                            .filter_map(above)
                            .filter_map(|r| clip_to_view(r, v))
                            .collect();
                        if top < self.pkg.height {
                            let band = PixelRect {
                                x: 0,
                                y: top,
                                w: self.pkg.width,
                                h: self.pkg.height - top,
                            };
                            if let Some(b) = clip_to_view(band, v) {
                                list.push(b);
                            }
                        }
                        list
                    }
                    None => drawn
                        .iter()
                        .chain(now_drawn)
                        .filter_map(|&r| clip_to_view(r, v))
                        .collect(),
                };
                changed.sort_unstable();
                changed.dedup();
                for r in &changed {
                    copy_crop(guard.frame.image(), v, r, own);
                }
                drawn.clear();
                drawn.extend(now_drawn.iter().copied().filter(|r| overlaps(*r, v)));
                changed
            }
        }
    }

    /// Writes those rectangles (view coordinates) of the current frame into
    /// a 0RGB buffer of the view's size.
    pub fn write(&self, buf: &mut [u32], rects: &[PixelRect]) {
        let w = self.view.w as usize;
        debug_assert_eq!(buf.len(), w * self.view.h as usize);
        let colors = self.colors();
        for r in rects {
            for y in r.y..r.y + r.h {
                let a = y as usize * w + r.x as usize;
                let row = self.index_row(r.x, y, r.w);
                for (out, &i) in buf[a..a + r.w as usize].iter_mut().zip(row) {
                    *out = colors[usize::from(i)];
                }
            }
        }
    }

    /// One rectangle (view coordinates) of the current frame as 0RGB
    /// pixels, row by row.
    pub fn rect_pixels(&self, r: &PixelRect, out: &mut Vec<u32>) {
        out.clear();
        let colors = self.colors();
        for y in r.y..r.y + r.h {
            out.extend(
                self.index_row(r.x, y, r.w)
                    .iter()
                    .map(|&i| colors[usize::from(i)]),
            );
        }
    }

    /// Writes the whole view.
    pub fn write_all(&self, buf: &mut [u32]) {
        let whole = PixelRect {
            x: 0,
            y: 0,
            w: self.view.w,
            h: self.view.h,
        };
        self.write(buf, &[whole]);
    }
}

/// The highest frame rate for a journey: its land moves, so every frame is
/// the whole screen, and Very smooth already scrolls evenly.
pub const JOURNEY_MAX_FPS: u32 = 30;

/// A picture made into text, not a scene.
fn is_photo(pkg: &ScenePackage) -> bool {
    pkg.recipe.archetype == clairlune_render::img2ascii::PHOTO_ARCHETYPE
}

/// Puts the next scenes in the players' place, each after the one before it,
/// and begins every change at once.
#[cfg(any(windows, target_os = "macos"))]
fn take_places(players: Vec<&mut Player>, next: Vec<Next>) {
    let mut begun = Vec::new();
    for (i, (player, next)) in players.into_iter().zip(next).enumerate() {
        if let Next::Scene(mut new, leaving) = next {
            new.clock = player.clock;
            let seed = new.pkg.recipe.seed.wrapping_add(i as u64);
            new.come_after(player, leaving, seed);
            *player = *new;
            begun.push((player, leaving));
        }
    }
    let now = Instant::now();
    for (player, leaving) in begun {
        player.begin_change(now, leaving);
    }
}

fn palette_colors(pkg: &ScenePackage, theme: Theme) -> Option<[u32; 256]> {
    let mut colors = [0u32; 256];
    for (i, c) in pkg.palette(theme)?.colors().iter().enumerate() {
        colors[i] = (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b);
    }
    Some(colors)
}

fn whole_rect(view: PixelRect) -> PixelRect {
    PixelRect {
        x: 0,
        y: 0,
        w: view.w,
        h: view.h,
    }
}

fn overlaps(a: PixelRect, b: PixelRect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

fn clip_to_view(r: PixelRect, v: PixelRect) -> Option<PixelRect> {
    let x0 = r.x.max(v.x);
    let y0 = r.y.max(v.y);
    let x1 = (r.x + r.w).min(v.x + v.w);
    let y1 = (r.y + r.h).min(v.y + v.h);
    (x1 > x0 && y1 > y0).then(|| PixelRect {
        x: x0 - v.x,
        y: y0 - v.y,
        w: x1 - x0,
        h: y1 - y0,
    })
}

/// Copies `rect` (in `view`'s local coordinates) from `src` into `dst`.
fn copy_crop(src: &IndexedImage, view: PixelRect, rect: &PixelRect, dst: &mut IndexedImage) {
    let sw = src.width as usize;
    let dw = dst.width as usize;
    for y in rect.y..rect.y + rect.h {
        let sa = (view.y + y) as usize * sw + (view.x + rect.x) as usize;
        let da = y as usize * dw + rect.x as usize;
        dst.pixels[da..da + rect.w as usize].copy_from_slice(&src.pixels[sa..sa + rect.w as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clairlune_render::to_rgba;
    use clairlune_scene::{Aspect, ContentContext, compose};

    fn player() -> Player {
        let r = compose(42, Aspect::from_size(320, 180), &ContentContext::default());
        let pkg = Arc::new(ScenePackage::capture(&r, 320, 180).unwrap());
        let theme = pkg.themes()[0];
        Player::new(pkg, theme, true).unwrap()
    }

    fn rgb(buf: &[u32]) -> Vec<u8> {
        buf.iter()
            .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255])
            .collect()
    }

    #[test]
    fn the_first_frame_is_the_still_and_updates_keep_the_buffer_exact() {
        let mut p = player();
        let (w, h) = p.size();
        let mut buf = vec![0u32; (w * h) as usize];
        let t0 = p.t0;
        let rects = p.advance(t0);
        p.write_all(&mut buf);
        let _ = rects;
        let (still, palette) = p.pkg.still(p.theme, true).unwrap();
        assert_eq!(rgb(&buf), to_rgba(&still, palette));
        // Then only the changed rects, as a presenter does.
        for k in 1..40u64 {
            let t = t0 + k * 83;
            let rects = p.advance(t);
            p.write(&mut buf, &rects);
            let (full, palette) = p.pkg.frame(p.theme, true, t, Clock::Live).unwrap();
            assert_eq!(rgb(&buf), to_rgba(&full, palette), "t {t}");
        }
    }

    /// Span mode: a player showing part of a wide scene keeps a buffer of
    /// just that part exact, from its own changed rects, like a whole-frame
    /// player does.
    #[test]
    fn a_view_shows_its_part_of_the_frame_exactly() {
        let (w, h) = (640, 180);
        let r = compose(7, Aspect::from_size(w, h), &ContentContext::default());
        let pkg = Arc::new(ScenePackage::capture(&r, w, h).unwrap());
        let theme = pkg.themes()[0];
        // The right half, as a second monitor of the same height.
        let view = PixelRect {
            x: 320,
            y: 0,
            w: 320,
            h: 180,
        };
        let mut p = Player::new_view(pkg.clone(), theme, true, view).unwrap();
        assert_eq!(p.size(), (320, 180));
        let mut buf = vec![0u32; 320 * 180];
        let t0 = p.t0;
        p.advance(t0);
        p.write_all(&mut buf);
        let crop = |t: u64| -> Vec<u32> {
            let (full, palette) = pkg.frame(theme, true, t, Clock::Live).unwrap();
            let colors: Vec<u32> = palette
                .colors()
                .iter()
                .map(|c| (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b))
                .collect();
            (0..180)
                .flat_map(|y| (320..640).map(move |x| (x, y)))
                .map(|(x, y)| colors[usize::from(full.pixels[y * 640 + x])])
                .collect()
        };
        assert_eq!(buf, crop(t0));
        for k in 1..40u64 {
            let t = t0 + k * 83;
            let rects = p.advance(t);
            assert!(rects.iter().all(|r| r.x + r.w <= 320 && r.y + r.h <= 180));
            p.write(&mut buf, &rects);
            assert_eq!(buf, crop(t), "t {t}");
        }
        // A view outside the frame is refused.
        let outside = PixelRect {
            x: 400,
            y: 0,
            w: 320,
            h: 180,
        };
        assert!(Player::new_view(pkg, theme, true, outside).is_none());
    }

    #[test]
    fn shared_spread_views_stay_exact_even_when_one_monitor_pauses() {
        let (w, h) = (640, 180);
        for activity in ["warm_hands", "broom_journey"] {
            let ctx = ContentContext {
                enabled_activities: vec![activity.into()],
                ..ContentContext::default()
            };
            let r = compose(11, Aspect::from_size(w, h), &ctx);
            let pkg = Arc::new(ScenePackage::capture(&r, w, h).unwrap());
            let theme = pkg.themes()[0];
            let left_v = PixelRect {
                x: 0,
                y: 0,
                w: 320,
                h: 180,
            };
            let right_v = PixelRect {
                x: 320,
                y: 0,
                w: 320,
                h: 180,
            };
            let mut left = Player::new_view(pkg.clone(), theme, true, left_v).unwrap();
            left.set_smooth(true);
            let mut right = left.with_view(right_v).unwrap();
            let mut buf_l = vec![0u32; 320 * 180];
            let mut buf_r = vec![0u32; 320 * 180];
            let t0 = left.t0;

            let crop = |t: u64, x0: usize| -> Vec<u32> {
                let (full, palette) = pkg.frame(theme, true, t, Clock::Smooth).unwrap();
                let colors: Vec<u32> = palette
                    .colors()
                    .iter()
                    .map(|c| (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b))
                    .collect();
                (0..180)
                    .flat_map(|y| (x0..x0 + 320).map(move |x| (x, y)))
                    .map(|(x, y)| colors[usize::from(full.pixels[y * 640 + x])])
                    .collect()
            };

            left.advance(t0);
            right.advance(t0);
            left.write_all(&mut buf_l);
            right.write_all(&mut buf_r);
            assert_eq!(buf_l, crop(t0, 0), "{activity} hero left");
            assert_eq!(buf_r, crop(t0, 320), "{activity} hero right");

            for step in 1..=30u64 {
                let t = t0 + step * 83;
                let rl = left.advance(t);
                left.write(&mut buf_l, &rl);
                assert_eq!(buf_l, crop(t, 0), "{activity} step {step} left");
                // Pause the right monitor for steps 8..22 while left keeps advancing,
                // then uncover it and check incremental catch-up!
                if !(8..22).contains(&step) {
                    let rr = right.advance(t);
                    right.write(&mut buf_r, &rr);
                    assert_eq!(buf_r, crop(t, 320), "{activity} step {step} right");
                }
            }
        }
    }

    fn on_screen(p: &Player) -> Vec<u32> {
        let (w, h) = p.size();
        let mut buf = vec![0u32; (w * h) as usize];
        p.write_all(&mut buf);
        buf
    }

    const WAYS: [Leaving; 4] = [
        Leaving::Fall,
        Leaving::Scatter,
        Leaving::Blow,
        Leaving::Stay,
    ];

    fn playing(seed: u64, activity: &str, theme: Theme, view: Option<PixelRect>) -> Player {
        let (w, h) = (480, 270);
        let ctx = ContentContext {
            enabled_activities: vec![activity.into()],
            theme: Some(theme),
            ..ContentContext::default()
        };
        let r = compose(seed, Aspect::from_size(w, h), &ctx);
        let pkg = Arc::new(ScenePackage::capture(&r, w, h).unwrap());
        let mut p = match view {
            Some(v) => Player::new_view(pkg, theme, true, v).unwrap(),
            None => Player::new(pkg, theme, true).unwrap(),
        };
        p.advance(p.t0 + seed * 977);
        p
    }

    /// Steps a change to its end, as a presenter that copies only what's
    /// reported, which must have the whole frame each time.
    fn watch(p: &mut Player, buf: &mut [u32], leaving: Leaving, every: u64) {
        for ms in (0..=Player::change_ms(leaving)).step_by(every as usize) {
            let rects = p.step_change(ms).unwrap();
            p.write(buf, &rects);
            assert!(*buf == *on_screen(p), "{leaving:?} at {ms} ms");
        }
        let rects = p.step_change(Player::change_ms(leaving)).unwrap();
        p.write(buf, &rects);
    }

    /// From the old picture exactly to the new scene's still exactly, in any
    /// pair of themes, on a whole screen or a part, journeys too; and then
    /// the scene plays from there.
    #[test]
    fn a_change_goes_from_the_old_picture_to_the_new_still() {
        let part = PixelRect {
            x: 101,
            y: 33,
            w: 300,
            h: 200,
        };
        let (dark, light) = (Theme::Dark, Theme::Light);
        for (i, leaving) in WAYS.into_iter().enumerate() {
            for (from, to, activity, view) in [
                (dark, dark, "broom_journey", None),
                (dark, light, "warm_hands", Some(part)),
                (light, dark, "stroll", None),
            ] {
                let old = playing(3 + i as u64, "warm_hands", from, view);
                let mut new = playing(13 + i as u64, activity, to, view);
                let before = on_screen(&old);
                new.advance(new.t0);
                let still = on_screen(&new);
                new.come_after(&old, leaving, 5);
                let mut buf = on_screen(&new);
                assert!(buf == before, "{leaving:?} begins as the old one");
                watch(&mut new, &mut buf, leaving, 61);
                assert!(buf == still, "{leaving:?} ends as the new one");

                // Its time is over: all is reported once, and it plays.
                assert!(new.is_changing() && new.now_ms() == new.t0);
                new.started = Instant::now();
                assert!(!new.is_changing());
                let t = new.t0 + 400;
                assert_eq!(new.advance(t), [whole_rect(new.view)]);
                assert!(new.change.is_none());
                let (full, palette) = new.pkg.frame(to, true, t, Clock::Live).unwrap();
                let colors: Vec<u32> = palette
                    .colors()
                    .iter()
                    .map(|c| (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b))
                    .collect();
                let v = new.view;
                let want: Vec<u32> = (v.y..v.y + v.h)
                    .flat_map(|y| (v.x..v.x + v.w).map(move |x| (y * 480 + x) as usize))
                    .map(|i| colors[usize::from(full.pixels[i])])
                    .collect();
                assert!(on_screen(&new) == want, "{leaving:?} then plays");
            }
        }
    }

    /// New wallpaper clicked again and again: each change starts from what's
    /// on screen, however far the one before got.
    #[test]
    fn a_change_can_start_in_the_middle_of_another() {
        let mut shown = playing(1, "warm_hands", Theme::Dark, None);
        for n in 0..8u64 {
            let leaving = WAYS[n as usize % 4];
            let theme = [Theme::Light, Theme::Dark][(n / 2) as usize % 2];
            let mut new = playing(20 + n, "stroll", theme, None);
            new.advance(new.t0);
            let still = on_screen(&new);
            let before = on_screen(&shown);
            new.come_after(&shown, leaving, n);
            let mut buf = on_screen(&new);
            assert!(buf == before, "change {n} begins with what's there");
            for ms in [0, 200 + n * 90, 700 + n * 200] {
                let rects = new.step_change(ms).unwrap();
                new.write(&mut buf, &rects);
                assert!(buf == on_screen(&new), "change {n} at {ms} ms");
            }
            shown = new;
            if n == 7 {
                watch(&mut shown, &mut buf, leaving, 2000);
                assert!(buf == still);
            }
        }
    }

    /// What plays already is left alone, and the same scene in the other
    /// theme is known as such.
    #[test]
    fn a_player_knows_its_scene() {
        let p = playing(5, "warm_hands", Theme::Dark, None);
        let again = Arc::new(ScenePackage::capture(&p.pkg.recipe, 480, 270).unwrap());
        assert!(p.plays(&again, Theme::Dark, true, None));
        assert!(!p.plays(&again, Theme::Dark, false, None));
        assert!(!p.plays(&again, Theme::Light, true, None));
        assert!(p.shows_the_scene_of(&again));
        let other = playing(6, "warm_hands", Theme::Dark, None);
        assert!(!p.plays(&other.pkg, Theme::Dark, true, None));
        assert!(!p.shows_the_scene_of(&other.pkg));
    }
}
