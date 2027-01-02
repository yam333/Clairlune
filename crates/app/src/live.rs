//! Live mode in the app: the scenes on screen play behind
//! the desktop icons. Switching Live on or off never makes a new scene: the
//! still set with each wallpaper is the live frame at the hero time, so going
//! live starts from exactly what's there, and stopping leaves it.

use crate::apply::LiveScene;
use std::path::Path;
use std::time::{Duration, Instant};

/// The live host: windows in the desktop layer (Windows), or desktop-level
/// windows on every screen (macOS).
#[cfg(windows)]
type Host = clairlune_live::desktop::Desktop;
#[cfg(target_os = "macos")]
type Host = clairlune_live::mac::MacDesktop;

/// The frame rate while one wallpaper gives way to the next: what falls or
/// flies needs more than a scene that plays calmly.
const CHANGE_FPS: u32 = 30;

/// How often to check that the desktop layer is still there (Explorer
/// restarts take it, and the windows in it, away).
#[cfg_attr(not(windows), allow(dead_code))]
const HEALTH_CHECK: Duration = Duration::from_secs(1);

/// macOS picks the menu bar's colours from the wallpaper, and only while it
/// sees it: after the theme changed under a live window, the menus kept the
/// other theme's colour. The still it sees is the live frame, so Live only
/// starts this much later.
#[cfg(target_os = "macos")]
const MENU_BAR_SETTLE: Duration = Duration::from_secs(2);

/// Whether Explorer came back without the still a monitor had: with an older
/// one of ours (it may be deleted by now), or with what was there before
/// Clairlune. Another picture is one the user chose meanwhile, and stays.
#[cfg_attr(not(windows), allow(dead_code))]
fn still_gone(
    monitor: &str,
    on: Option<&Path>,
    still: &Path,
    before: &clairlune_platform::Snapshot,
) -> bool {
    let as_before = || {
        let mut all = before.monitors.iter();
        all.any(|(id, was)| id == monitor && was.as_deref() == on)
    };
    let older = |on: &Path| on != still && (!on.is_file() || on.parent() == still.parent());
    on.is_some_and(older) || as_before()
}

pub struct Live {
    /// What's on screen, to play (and to play again after a restart).
    scenes: Vec<LiveScene>,
    /// Monitors (by id) kept on the still frame.
    still_monitors: Vec<String>,
    enabled: bool,
    fps: u32,
    /// What a maximized or full-screen app pauses.
    cover_pause: crate::settings::CoverPause,
    /// Whether the next wallpaper comes in front of everyone's eyes: the old
    /// letters leave and the new ones are typed.
    animate_changes: bool,
    /// On battery: drop to 6 fps, or stop animating.
    battery_saver: bool,
    battery_pause: bool,
    on_battery: bool,
    desktop: Option<Host>,
    /// Where the other apps' windows are, and the menu bars that are solid
    /// while those all but fill a screen (Live or Still frame).
    #[cfg(target_os = "macos")]
    windows: clairlune_live::mac::AppWindows,
    #[cfg(target_os = "macos")]
    pub menu_bars: clairlune_live::menu_bar::MenuBars,
    /// Live starts again then: the still shows until macOS has picked the
    /// menu bar's colours from it ([`MENU_BAR_SETTLE`]).
    #[cfg(target_os = "macos")]
    start_at: Option<Instant>,
    /// The theme changed with the scene: once that has come, Live stops for
    /// so long too.
    #[cfg(target_os = "macos")]
    settle_next: bool,
    next: Option<Instant>,
    checked: Option<Instant>,
    /// For Settings: what plays, or why live isn't available.
    pub status: Option<String>,
    /// Frames drawn since the last usage line, their total and worst time.
    frames: u64,
    busy: Duration,
    worst: Duration,
}

/// What live playback did since it was last asked, for the usage line.
pub struct FrameUse {
    pub frames: u64,
    pub busy: Duration,
    pub worst: Duration,
    /// Monitors playing, and the frame rate now (0: not playing).
    pub monitors: usize,
    pub fps: u32,
}

impl Live {
    pub fn new(enabled: bool, fps: u32) -> Live {
        Live {
            scenes: Vec::new(),
            still_monitors: Vec::new(),
            enabled,
            fps: fps.clamp(1, 60),
            cover_pause: crate::settings::CoverPause::default(),
            animate_changes: true,
            battery_saver: true,
            battery_pause: false,
            on_battery: false,
            desktop: None,
            #[cfg(target_os = "macos")]
            windows: Default::default(),
            #[cfg(target_os = "macos")]
            menu_bars: Default::default(),
            #[cfg(target_os = "macos")]
            start_at: None,
            #[cfg(target_os = "macos")]
            settle_next: false,
            next: None,
            checked: None,
            status: None,
            frames: 0,
            busy: Duration::ZERO,
            worst: Duration::ZERO,
        }
    }

    /// What was drawn since the last call (and resets the count).
    pub fn take_use(&mut self) -> FrameUse {
        let playing = self.desktop.is_some();
        let out = FrameUse {
            frames: self.frames,
            busy: self.busy,
            worst: self.worst,
            monitors: if playing { self.playing().count() } else { 0 },
            fps: if playing { self.effective_fps() } else { 0 },
        };
        self.frames = 0;
        self.busy = Duration::ZERO;
        self.worst = Duration::ZERO;
        out
    }

    fn count(&mut self, busy: Duration) {
        self.frames += 1;
        self.busy += busy;
        self.worst = self.worst.max(busy);
    }

    /// Sets each monitor's still again (macOS: after a Space change, the
    /// new Space shows its own picture until then).
    #[cfg(target_os = "macos")]
    pub fn reset_stills(&self) {
        let Ok(host) = clairlune_platform::detect() else {
            return;
        };
        for s in &self.scenes {
            if let Some(still) = &s.still
                && let Err(e) = host.set_static(&s.monitor, still)
            {
                tracing::warn!(target: "clairlune", error = %e, "could not set the still again");
            }
        }
    }

    /// Explorer restarted: the old windows are gone, so playing starts again,
    /// and a monitor where Explorer forgot the still gets it back.
    #[cfg(windows)]
    pub fn refresh(&mut self) {
        self.restart();
        let stills: Vec<_> = self
            .scenes
            .iter()
            .filter_map(|s| Some((s.monitor.clone(), s.still.clone()?)))
            .collect();
        // (Explorer may take its time to answer.)
        let _ = std::thread::Builder::new()
            .name("clairlune-stills".into())
            .spawn(move || {
                let Ok(host) = clairlune_platform::detect() else {
                    return;
                };
                let before = stills
                    .first()
                    .and_then(|(_, still)| clairlune_platform::StillStore::new(still.parent()?).ok()?.original().ok()?)
                    .unwrap_or_default();
                for (monitor, still) in stills {
                    let gone = host
                        .current(&monitor)
                        .is_ok_and(|on| still_gone(&monitor.id, on.as_deref(), &still, &before));
                    if gone && let Err(e) = host.set_static(&monitor, &still) {
                        tracing::warn!(target: "clairlune", error = %e, "could not set the still again");
                    }
                }
            });
    }

    /// A wallpaper was applied: play its scenes.
    pub fn show(&mut self, scenes: Vec<LiveScene>) {
        #[cfg(target_os = "macos")]
        let new_theme = scenes.first().map(|s| s.theme) != self.scenes.first().map(|s| s.theme);
        self.scenes = scenes;
        #[cfg(target_os = "macos")]
        self.menu_bars.set(
            self.scenes
                .iter()
                .map(|s| {
                    (
                        s.monitor.id.clone(),
                        s.theme == clairlune_scene::Theme::Dark,
                    )
                })
                .collect(),
        );
        let changed = self.change();
        #[cfg(target_os = "macos")]
        {
            self.settle_next = changed && (new_theme || self.settle_next);
        }
        if changed {
            return;
        }
        #[cfg(target_os = "macos")]
        if new_theme && self.enabled && !self.scenes.is_empty() {
            self.stop();
            self.start_at = Some(Instant::now() + MENU_BAR_SETTLE);
            return;
        }
        self.restart();
    }

    /// Whether wallpapers come and go in front of everyone's eyes.
    pub fn set_animate_changes(&mut self, on: bool) {
        self.animate_changes = on;
    }

    /// Goes on with the scenes to show in the windows that play now, each
    /// after the one before it, leaving alone those that play already. False
    /// when that isn't possible or wanted: then they start over.
    fn change(&mut self) -> bool {
        use clairlune_live::{Leaving, Next};
        let calm = !self.animate_changes
            || clairlune_platform::reduce_motion()
            || (self.on_battery && (self.battery_saver || self.battery_pause));
        let Some(desktop) = self.desktop.as_ref().filter(|_| self.enabled && !calm) else {
            return false;
        };
        #[cfg(windows)]
        if !desktop.healthy() {
            return false;
        }
        let scenes: Vec<&LiveScene> = self.playing().collect();
        if !desktop.monitors().eq(scenes.iter().map(|s| &s.monitor)) {
            return false;
        }
        let Some(now) = scenes
            .iter()
            .map(|s| desktop.player(&s.monitor))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        let same: Vec<bool> = now
            .iter()
            .zip(&scenes)
            .map(|(p, s)| p.plays(&s.package, s.theme, s.buddy, s.view))
            .collect();
        // One scene across several screens plays as one.
        let one = scenes.iter().any(|s| s.view.is_some()) && same.contains(&false);
        let wanted = scenes.iter().zip(&same).filter(|(_, same)| one || !**same);
        let Some(players) = players(wanted.map(|(s, _)| *s)) else {
            return false;
        };
        // All of them leave the same way.
        let leaving = scenes.iter().zip(&now).zip(&same).find(|(_, same)| !**same);
        let leaving = leaving.map_or(Leaving::Stay, |((s, p), _)| {
            if p.shows_the_scene_of(&s.package) {
                Leaving::Stay
            } else {
                Leaving::of(s.package.recipe.seed)
            }
        });
        let mut players = players.into_iter();
        let mut next = Vec::new();
        for (old, same) in now.iter().zip(&same) {
            if *same && !one {
                next.push(Next::Same);
                continue;
            }
            match players.next() {
                Some((_, p)) if p.size() == old.size() => {
                    next.push(Next::Scene(Box::new(p), leaving));
                }
                _ => return false,
            }
        }
        let Some(desktop) = self.desktop.as_mut() else {
            return false;
        };
        desktop.change(next);
        let most = desktop.max_fps();
        tracing::info!(target: "clairlune", ?leaving, kept = same.iter().filter(|s| **s).count(), "live: the next scene comes");
        self.status = Some(playing_status(self.playing().count(), self.fps, most));
        self.next = Some(Instant::now());
        true
    }

    /// Live or Still frame, from the setting.
    pub fn set_enabled(&mut self, on: bool) {
        if on != self.enabled {
            self.enabled = on;
            self.restart();
        }
    }

    /// Monitors (by id) that keep the still frame while the others play.
    pub fn set_still_monitors(&mut self, ids: Vec<String>) {
        if ids != self.still_monitors {
            self.still_monitors = ids;
            self.restart();
        }
    }

    /// The scenes that play (not on a monitor kept still).
    fn playing(&self) -> impl Iterator<Item = &LiveScene> {
        self.scenes
            .iter()
            .filter(|s| !self.still_monitors.contains(&s.monitor.id))
    }

    pub fn set_fps(&mut self, fps: u32) {
        self.fps = fps.clamp(1, 60);
        if let Some(d) = &self.desktop {
            self.status = Some(playing_status(
                self.playing().count(),
                self.fps,
                d.max_fps(),
            ));
        }
    }

    /// What to do on battery.
    pub fn set_battery_policy(&mut self, saver: bool, pause: bool) {
        self.battery_saver = saver;
        self.battery_pause = pause;
    }

    /// What a maximized or full-screen app pauses.
    pub fn set_cover_pause(&mut self, pause: crate::settings::CoverPause) {
        self.cover_pause = pause;
        if let Some(d) = &mut self.desktop {
            d.cover_policy = cover_policy(pause);
        }
    }

    /// The frame rate now: Battery saver's 6 fps on battery when asked, and
    /// no more than the presenter is worth (GDI: Balanced).
    fn effective_fps(&self) -> u32 {
        let cap = self.desktop.as_ref().map_or(60, |d| d.max_fps());
        let fps = self.fps.min(cap);
        if self.on_battery && self.battery_saver {
            fps.min(6)
        } else {
            fps
        }
    }

    /// The lowest frame rate a scrolling scene (a journey) still looks right
    /// at; below it (Battery saver) journeys aren't shown.
    pub const SCROLL_MIN_FPS: u32 = 12;

    /// Whether scrolling scenes look right now: a still frame shows them
    /// still, and live needs enough frames a second to scroll smoothly.
    pub fn scrolling_ok(&self) -> bool {
        !self.enabled || self.effective_fps() >= Self::SCROLL_MIN_FPS
    }

    /// Whether live wallpaper windows are currently running.
    pub fn is_playing(&self) -> bool {
        self.desktop.is_some()
    }

    /// How long one frame lasts now.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn frame_interval(&self) -> Duration {
        self.frame()
    }

    fn frame(&self) -> Duration {
        let mut fps = self.effective_fps();
        if let Some(d) = self.desktop.as_ref().filter(|d| d.is_changing()) {
            fps = fps.max(CHANGE_FPS.min(d.max_fps()));
        }
        Duration::from_secs_f64(1.0 / f64::from(fps))
    }

    fn restart(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.start_at = None;
            self.settle_next = false;
        }
        self.stop();
        if !self.enabled || self.scenes.is_empty() {
            self.status = None;
            return;
        }
        self.start();
    }

    fn start(&mut self) {
        if self.playing().next().is_none() {
            self.status = Some("Every monitor shows the still frame (Settings, Display).".into());
            return;
        }
        let Some(players) = players(self.playing()) else {
            self.status = Some("Live isn't available: a scene lacks its theme.".into());
            return;
        };
        match Host::start(players) {
            Ok(mut desktop) => {
                desktop.cover_policy = cover_policy(self.cover_pause);
                self.status = Some(playing_status(
                    self.playing().count(),
                    self.fps,
                    desktop.max_fps(),
                ));
                self.desktop = Some(desktop);
                self.next = Some(Instant::now());
                self.checked = Some(Instant::now());
            }
            Err(e) => {
                tracing::warn!(target: "clairlune", error = %e, "live wallpaper didn't start");
                self.status = Some(format!(
                    "Live isn't available here ({e}); the still frame is the wallpaper."
                ));
            }
        }
    }

    /// Stops playing. On the classic desktop a stale layer can keep the last
    /// live frame, so the stills are set again.
    fn stop(&mut self) {
        self.next = None;
        #[cfg(target_os = "macos")]
        if self.desktop.take().is_some() {
            tracing::info!(target: "clairlune", "live wallpaper stopped");
        }
        #[cfg(windows)]
        if let Some(desktop) = self.desktop.take() {
            let classic = desktop.layout() == "classic";
            drop(desktop);
            if classic && let Ok(host) = clairlune_platform::detect() {
                for s in &self.scenes {
                    if let Some(still) = &s.still {
                        let _ = host.set_static(&s.monitor, still);
                    }
                }
            }
            tracing::info!(target: "clairlune", "live wallpaper stopped");
        }
        if !self.enabled {
            self.status = None;
        }
    }

    /// Draws a frame when one is due; returns when to come back.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        #[cfg(target_os = "macos")]
        {
            if clairlune_platform::macos::screens_asleep() {
                return None;
            }
            if self.settle_next && !self.desktop.as_ref().is_some_and(|d| d.is_changing()) {
                self.settle_next = false;
                self.stop();
                self.start_at = Some(now + MENU_BAR_SETTLE);
            }
            if self.start_at.is_some_and(|t| now >= t) {
                self.restart();
            }
            if clairlune_platform::macos::take_windows_changed() {
                self.menu_bars.note_windows_changed(now);
                if let Some(d) = &mut self.desktop {
                    d.note_windows_changed();
                }
            }
            let bars = self.menu_bars.tick(now, &mut self.windows);
            let frame = self.start_at.or_else(|| self.tick_frame(now));
            [bars, frame].into_iter().flatten().min()
        }
        #[cfg(not(target_os = "macos"))]
        self.tick_frame(now)
    }

    fn tick_frame(&mut self, now: Instant) -> Option<Instant> {
        #[cfg(windows)]
        {
            let desktop = self.desktop.as_mut()?;
            if self.checked.is_none_or(|t| now >= t + HEALTH_CHECK) {
                self.checked = Some(now);
                self.on_battery = power_source(self.on_battery);
                if !desktop.healthy() {
                    tracing::info!(target: "clairlune", "the desktop layer changed (Explorer restarted?); starting live again");
                    self.restart();
                    return self.next;
                }
            }
            let next = self.next?;
            if self.on_battery && self.battery_pause {
                // Paused on battery: the frame on screen stays; look again
                // at the next health check.
                return self.checked.map(|t| t + HEALTH_CHECK);
            }
            if now >= next {
                let drawn = desktop.tick();
                if let Ok(stats) = &drawn {
                    let busy = stats.busy;
                    self.count(busy);
                }
                if let Err(e) = drawn {
                    tracing::warn!(target: "clairlune", error = %e, "live frame failed; stopping");
                    self.stop();
                    self.status = Some(format!(
                        "Live stopped ({e}); the still frame is the wallpaper."
                    ));
                    return None;
                }
                self.next = Some(next_frame(next, self.frame(), now, Instant::now()));
            }
            self.next
        }
        // macOS: a covered, locked or sleeping screen reports its window
        // occluded, which the host checks every frame.
        #[cfg(target_os = "macos")]
        {
            let desktop = self.desktop.as_mut()?;
            if self.checked.is_none_or(|t| now >= t + HEALTH_CHECK) {
                self.checked = Some(now);
                self.on_battery = power_source(self.on_battery);
            }
            let next = self.next?;
            if self.on_battery && self.battery_pause {
                // Paused on battery: the frame on screen stays; look again
                // at the next check.
                return self.checked.map(|t| t + HEALTH_CHECK);
            }
            if now >= next {
                let drawn = desktop.tick(&mut self.windows);
                if let Ok(stats) = &drawn {
                    let busy = stats.busy;
                    self.count(busy);
                }
                if let Err(e) = drawn {
                    tracing::warn!(target: "clairlune", error = %e, "live frame failed; stopping");
                    self.stop();
                    self.status = Some(format!(
                        "Live stopped ({e}); the still frame is the wallpaper."
                    ));
                    return None;
                }
                self.next = Some(next_frame(next, self.frame(), now, Instant::now()));
            }
            self.next
        }
    }
}

/// A player for each of the scenes. `None` if one lacks its theme.
fn players<'a>(
    scenes: impl Iterator<Item = &'a LiveScene>,
) -> Option<Vec<(clairlune_platform::Monitor, clairlune_live::Player)>> {
    use clairlune_live::Player;
    let mut list: Vec<(clairlune_platform::Monitor, Player)> = Vec::new();
    for s in scenes {
        let player = match s.view {
            Some(v) => match list
                .iter()
                .find(|(_, p)| p.shares_scene(&s.package, s.theme, s.buddy))
            {
                Some((_, first)) => first.with_view(v),
                None => Player::new_view(s.package.clone(), s.theme, s.buddy, v),
            },
            None => Player::new(s.package.clone(), s.theme, s.buddy),
        }?;
        list.push((s.monitor.clone(), player));
    }
    Some(list)
}

/// When the frame after one due at `due` and drawn from `began` to `done` is.
/// It keeps the rhythm, but never tries to catch up after a stall. Where
/// drawing is slow (no graphics card, big screens) live takes two thirds of
/// the time at most: clicks and the app's windows need the rest.
fn next_frame(due: Instant, every: Duration, began: Instant, done: Instant) -> Instant {
    (due + every).max(done + (done - began) / 2)
}

/// "Playing on 2 monitors at 30 fps."
fn playing_status(monitors: usize, fps: u32, most: u32) -> String {
    let capped = if most < fps {
        format!(" (at most {most} fps here)")
    } else {
        String::new()
    };
    format!(
        "Playing on {monitors} monitor{} at {} fps{capped}.",
        if monitors == 1 { "" } else { "s" },
        fps.min(most)
    )
}

/// On battery now (logged when it changes from `was`).
fn power_source(was: bool) -> bool {
    let now = clairlune_platform::on_battery();
    if now != was {
        tracing::info!(target: "clairlune", on_battery = now, "live: power source");
    }
    now
}

fn cover_policy(p: crate::settings::CoverPause) -> clairlune_live::CoverPolicy {
    use crate::settings::CoverPause;
    use clairlune_live::CoverPolicy;
    match p {
        CoverPause::ThatMonitor => CoverPolicy::ThatMonitor,
        CoverPause::AllMonitors => CoverPolicy::AllMonitors,
        CoverPause::Off => CoverPolicy::Off,
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_frames_leave_time_for_clicks() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        // Quick ones keep the rhythm, also when one started a little late.
        assert_eq!(next_frame(t, ms(83), t, t + ms(5)), t + ms(83));
        assert_eq!(next_frame(t, ms(16), t + ms(3), t + ms(9)), t + ms(16));
        // Slow ones and a stall: a pause half as long, and no catching up.
        assert_eq!(next_frame(t, ms(83), t, t + ms(80)), t + ms(120));
        assert_eq!(next_frame(t, ms(83), t + ms(900), t + ms(910)), t + ms(915));
    }

    #[test]
    fn explorer_forgot_the_still_but_the_user_did_not_choose() {
        let dir = std::env::temp_dir().join(format!("clairlune-stills-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("current")).unwrap();
        let file = |name: &str| {
            std::fs::write(dir.join(name), b"x").unwrap();
            dir.join(name)
        };
        let still = file("current/new.png");
        let (older, windows, holiday) = (
            file("current/old.png"),
            file("img0.jpg"),
            file("holiday.jpg"),
        );
        let before = clairlune_platform::Snapshot {
            monitors: vec![("a".into(), Some(windows.clone())), ("b".into(), None)],
            position: None,
        };
        let gone = |id: &str, on: Option<&Path>| still_gone(id, on, &still, &before);
        assert!(!gone("a", Some(&still)));
        assert!(gone("a", Some(&older)));
        assert!(gone("a", Some(&dir.join("current/deleted.png"))));
        assert!(gone("a", Some(&windows)));
        assert!(!gone("a", Some(&holiday)));
        // A plain colour, as before; and one chosen since.
        assert!(gone("b", None));
        assert!(!gone("a", None));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
