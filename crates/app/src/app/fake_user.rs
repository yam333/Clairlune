//! A made-up person at the real app, on a machine made for it (the "Check:
//! fake users" workflow; only in builds with the `fake-users` feature).
//!
//! `ui/swarm.rs` puts a crowd at simulated windows, thousands of steps a
//! second. This is one user of the real thing: the real windows, worker,
//! wallpaper, live playback and files. They click, type and drag in whatever
//! is open, use the menu, resize, and now and then spoil a file on disk the
//! way people and other programs do. Meanwhile these must hold:
//!
//! - no crash report appears, and the app keeps answering;
//! - what the windows changed is in settings.toml and timeline.toml;
//! - a wallpaper being made is up (or has failed) within a while;
//! - the desktop shows Clairlune's wallpaper, or after Restore the one that
//!   was there before;
//! - the wallpaper follows the theme.

use crate::ui::view::{Section, UiAction};
use crate::*;
use clairlune_platform::{Monitor, StillStore, WallpaperHost};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use std::collections::{BTreeMap, BTreeSet};

/// Between two things they do.
const STEP: Duration = Duration::from_millis(60);
/// How long something may be wrong before it counts: the app looks at files
/// and the theme every 20 seconds.
const PATIENCE: Duration = Duration::from_secs(50);

pub(crate) struct FakeUser {
    seed: u64,
    dice: u64,
    until: Instant,
    next: Instant,
    /// The rules are looked at now and then, not every step.
    next_look: Instant,
    last_seen: Instant,
    longest_wait: Duration,
    /// Since when each rule has been broken.
    wrong_since: BTreeMap<&'static str, Instant>,
    problems: BTreeMap<String, String>,
    did: Vec<String>,
    count: BTreeMap<String, u32>,
    notes: BTreeSet<String>,
    crashes: usize,
    most_memory: u64,
    host: Option<Box<dyn WallpaperHost>>,
    /// What was on each monitor before Clairlune.
    before: Vec<(Monitor, Option<PathBuf>)>,
}

impl FakeUser {
    /// `CLAIRLUNE_FAKE_USER=<seconds>[,<seed>]`, and only on GitHub's
    /// runners: this takes the desktop over.
    pub(crate) fn from_env(data_dir: &Path) -> Option<FakeUser> {
        let asked = std::env::var("CLAIRLUNE_FAKE_USER").ok()?;
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
            println!("Fake users only sit at throwaway machines (GitHub Actions).");
            std::process::exit(2);
        }
        let mut parts = asked.split(',').map(|p| p.trim().parse::<u64>().ok());
        let seconds = parts.next().flatten().unwrap_or(60);
        let seed = parts.next().flatten().unwrap_or(1);
        let host = clairlune_platform::detect().ok();
        // Only the first session starts from the machine's own wallpaper;
        // later ones find it in this file.
        let list = data_dir.join("fake-user-before.json");
        let before: Vec<(Monitor, Option<PathBuf>)> = host
            .as_ref()
            .and_then(|h| h.monitors().ok())
            .unwrap_or_default()
            .into_iter()
            .map(|m| {
                let was = host.as_ref().and_then(|h| h.current(&m).ok()).flatten();
                (m, was)
            })
            .collect();
        let known: Option<Vec<Option<PathBuf>>> = std::fs::read(&list)
            .ok()
            .and_then(|t| serde_json::from_slice(&t).ok());
        let before = match known {
            Some(k) => before
                .into_iter()
                .zip(k)
                .map(|((m, _), was)| (m, was))
                .collect(),
            None => {
                let was: Vec<_> = before.iter().map(|(_, w)| w.clone()).collect();
                if let Ok(t) = serde_json::to_vec(&was) {
                    let _ = std::fs::write(&list, t);
                }
                before
            }
        };
        let now = Instant::now();
        println!("fake user {seed} sits down for {seconds} s at {before:?}");
        Some(FakeUser {
            seed,
            dice: seed,
            until: now + Duration::from_secs(seconds),
            next: now + Duration::from_secs(2),
            next_look: now + Duration::from_secs(5),
            last_seen: now,
            longest_wait: Duration::ZERO,
            wrong_since: BTreeMap::new(),
            problems: BTreeMap::new(),
            did: Vec::new(),
            count: BTreeMap::new(),
            notes: BTreeSet::new(),
            crashes: diagnostics::crash_reports(data_dir).len(),
            most_memory: 0,
            host,
            before,
        })
    }

    pub(crate) fn wake(&self) -> Instant {
        self.next
    }

    /// Whether they'd rather not: it opens other apps, waits for a real hand
    /// or ends the session.
    pub(crate) fn skips(action: &UiAction) -> bool {
        matches!(
            action,
            UiAction::OpenLink(_)
                | UiAction::RevealPath(_)
                | UiAction::ChooseExportFolder
                | UiAction::ChooseAsciiImage
                | UiAction::OpenLogs
                | UiAction::OpenCrashReports
                | UiAction::OpenArchiveFolder
                | UiAction::OpenUpdate
                | UiAction::InstallUpdate
                | UiAction::CheckUpdates
                | UiAction::ReportProblem
                | UiAction::RemoveEverything
                | UiAction::OpenLoginItems
                | UiAction::Quit
        )
    }

    pub(crate) fn reached(&mut self, action: &UiAction) {
        let name: String = format!("{action:?}")
            .chars()
            .take_while(|c| c.is_alphanumeric())
            .collect();
        self.did(name);
    }

    fn did(&mut self, what: String) {
        *self.count.entry(what.clone()).or_default() += 1;
        if self.did.last() != Some(&what) {
            self.did.push(what);
        }
    }

    /// SplitMix64.
    fn roll(&mut self) -> u64 {
        self.dice = self.dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.dice;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.roll() % n.max(1) as u64) as usize
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.roll() % 10_000) as f32 / 10_000.0
    }

    fn wrong(&mut self, what: String) {
        let last: Vec<&str> = self
            .did
            .iter()
            .rev()
            .take(10)
            .rev()
            .map(|s| s.as_str())
            .collect();
        let how = last.join(", ");
        println!("PROBLEM {what}\n    after {how}");
        self.problems.entry(what).or_insert(how);
    }

    /// Counts a rule as broken once it has been for `PATIENCE`.
    fn rule(&mut self, name: &'static str, holds: bool, how: impl FnOnce() -> String) {
        if holds {
            self.wrong_since.remove(name);
            return;
        }
        let now = Instant::now();
        let since = *self.wrong_since.entry(name).or_insert(now);
        if now.duration_since(since) > PATIENCE {
            let how = how();
            self.wrong(format!("{name}: {how}"));
            // Said once; look again from here.
            self.wrong_since
                .insert(name, now + Duration::from_secs(3600));
        }
    }

    /// The last words, and whether all was well.
    pub(crate) fn report(&self) -> bool {
        println!(
            "\nfake user {}: {} kinds of problems",
            self.seed,
            self.problems.len()
        );
        for (what, how) in &self.problems {
            println!("- {what}\n    after {how}");
        }
        println!("they did: {:?}", self.count);
        println!("notes they saw: {:#?}", self.notes);
        println!(
            "most memory: {} MB, longest wait: {} ms",
            self.most_memory,
            self.longest_wait.as_millis()
        );
        self.problems.is_empty()
    }
}

/// What people leave in the files (`None`: the file goes).
const SPOILED: [Option<&[u8]>; 7] = [
    None,
    Some(b""),
    Some(b"[["),
    Some(b"\xff\xfe[\0t\0"),
    Some(b"[theme]\nmode = \"light\"\n"),
    Some(b"[theme]\nmode = \"dark\"\n[schedule]\nchange_every_minutes = 4294967295\n[display]\nmode = \"live\"\nspan = true\n"),
    Some(b"[live]\nsmoothness_fps = 0\n[archive]\nkeep_days = 1\nmax_mb = 18446744073709551615\n"),
];

const SPOILED_TIMELINES: [Option<&[u8]>; 6] = [
    None,
    Some(b""),
    Some(b"layout ="),
    Some(b"\xff\xfe[\0t\0"),
    Some(b"layout = \"single\"\n[[slot]]\nstart = \"00:00\"\ncontent = { type = \"random\" }\n[[slot]]\nstart = \"12:00\"\ncontent = { type = \"item\", id = \"../..\" }\n"),
    Some(b"layout = \"weekly\"\n[[day.monday.slot]]\nstart = \"24:00\"\ncontent = { type = \"random\" }\n"),
];

impl App {
    fn windows(&mut self) -> [&mut Option<ui::UiWindow>; 5] {
        [
            &mut self.settings_window,
            &mut self.library_window,
            &mut self.timeline_window,
            &mut self.archive_window,
            &mut self.ascii_window,
        ]
    }

    pub(crate) fn run_fake_user(&mut self, event_loop: &ActiveEventLoop) {
        let Some(mut user) = self.fake_user.take() else {
            return;
        };
        let now = Instant::now();
        let gap = now.duration_since(user.last_seen);
        user.last_seen = now;
        if gap > user.longest_wait {
            user.longest_wait = gap;
            if gap > Duration::from_secs(5) {
                user.wrong(format!("the app didn't answer for {} s", gap.as_secs()));
            }
        }
        if now >= user.next {
            user.next = now + STEP;
            // `on_ui_action` counts what they reach.
            self.fake_user = Some(user);
            self.fake_step(event_loop);
            let Some(u) = self.fake_user.take() else {
                return;
            };
            user = u;
        }
        if now >= user.next_look {
            user.next_look = now + Duration::from_secs(3);
            self.fake_look(&mut user);
        }
        user.last_seen = Instant::now();
        if now >= user.until {
            event_loop.exit();
        }
        self.fake_user = Some(user);
    }

    fn fake_step(&mut self, event_loop: &ActiveEventLoop) {
        let Some(user) = &mut self.fake_user else {
            return;
        };
        match user.below(100) {
            0..=5 => {
                use tray::Action;
                let i = user.below(3);
                let action = match user.below(20) {
                    0..=2 => Action::NewWallpaper,
                    3 => Action::NewWallpaperOn(i),
                    4 | 5 => Action::Previous,
                    6 => Action::TogglePause,
                    7 => Action::Theme(settings::ThemeMode::Light),
                    8 => Action::Theme(settings::ThemeMode::Dark),
                    9 => Action::Theme(settings::ThemeMode::FollowSystem),
                    10 => Action::ToggleLive,
                    11 => Action::SavePng,
                    12 => Action::SaveGif,
                    13 | 14 => Action::SaveToLibrary,
                    15 => Action::About,
                    _ => Action::OpenSettings,
                };
                user.did(format!("menu {action:?}"));
                self.on_action(action, event_loop);
            }
            6..=9 => {
                let seed = user.roll() % 50;
                let action = match user.below(8) {
                    0 => UiAction::OpenLibrary,
                    1 => UiAction::OpenArchive,
                    2 => UiAction::EditTimeline,
                    3 => UiAction::OpenAscii,
                    4 => UiAction::RestoreWallpaper,
                    5 => UiAction::Resume,
                    6 => UiAction::FromSeed(seed),
                    _ => UiAction::ExportDiagnostics,
                };
                self.on_ui_action(action, event_loop);
            }
            10..=11 => {
                let i = user.below(5);
                user.did(format!("closed window {i}"));
                *self.windows()[i] = None;
                self.trim_if_idle();
            }
            12..=13 => {
                let (i, how) = (user.below(5), user.below(4));
                let size = winit::dpi::LogicalSize::new(
                    user.between(300.0, 2200.0),
                    user.between(200.0, 1400.0),
                );
                user.did(format!("resized window {i} ({how})"));
                if let Some(w) = self.windows()[i] {
                    match how {
                        0 => w.window().set_minimized(true),
                        1 => w.window().set_maximized(true),
                        _ => {
                            w.window().set_minimized(false);
                            w.window().set_maximized(false);
                            let _ = w.window().request_inner_size(size);
                        }
                    }
                }
            }
            14 => self.fake_accident(),
            _ => {
                let open: Vec<usize> = (0..5).filter(|i| self.windows()[*i].is_some()).collect();
                let Some(user) = &mut self.fake_user else {
                    return;
                };
                if open.is_empty() {
                    return self.on_action(tray::Action::OpenSettings, event_loop);
                }
                let i = open[user.below(open.len())];
                let other = (i == 0 && user.below(12) == 0).then(|| {
                    let all = Section::ALL;
                    all[user.below(all.len())]
                });
                let mut dice = user.dice;
                user.roll();
                if let Some(w) = self.windows()[i] {
                    if let Some(section) = other {
                        w.set_section(section);
                    }
                    let events = fake_events(w, &mut dice);
                    w.fake_input(events);
                }
            }
        }
    }

    /// Something happens to the files while the app runs.
    fn fake_accident(&mut self) {
        let current = self.current.clone();
        let (settings, timeline, data) = (
            self.settings_path.clone(),
            self.timeline_path.clone(),
            self.data_dir.clone(),
        );
        let Some(user) = &mut self.fake_user else {
            return;
        };
        let (what, bytes) = match user.below(12) {
            0..=3 => {
                let i = user.below(SPOILED.len());
                user.did(format!("settings.toml became {i}"));
                (settings, SPOILED[i])
            }
            4..=7 => {
                let i = user.below(SPOILED_TIMELINES.len());
                user.did(format!("timeline.toml became {i}"));
                (timeline, SPOILED_TIMELINES[i])
            }
            8 => {
                user.did("the archive's index was cut short".into());
                (
                    data.join("archive").join("index.json"),
                    Some(&b"{\"entries\": ["[..]),
                )
            }
            9 => {
                user.did("state.json was damaged".into());
                (data.join("state.json"), Some(&b"\0\0"[..]))
            }
            10 => {
                user.did("the scene on screen was deleted from the disk".into());
                if let Some(dir) = current {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return;
            }
            _ => {
                user.did("the pictures folder was cleaned".into());
                let dir = self.export_dir();
                if dir.ends_with(APP_NAME) {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return;
            }
        };
        let _ = match bytes {
            Some(b) => std::fs::write(what, b),
            None => std::fs::remove_file(what),
        };
    }

    /// The rules.
    fn fake_look(&mut self, user: &mut FakeUser) {
        let crashes = diagnostics::crash_reports(&self.data_dir);
        if crashes.len() != user.crashes {
            user.crashes = crashes.len();
            if let Some(p) = crashes.last() {
                let text = std::fs::read_to_string(p).unwrap_or_default();
                let start: String = text.chars().take(1500).collect();
                user.wrong(format!("a crash report: {start}"));
            }
        }
        if let Some(note) = &self.status.note {
            user.notes.insert(note.chars().take(200).collect());
        }
        user.most_memory = user.most_memory.max(memory_mb());
        user.rule("too much memory", memory_mb() < 2000, || {
            format!("{} MB", memory_mb())
        });
        let busy = self.busy;
        user.rule("a wallpaper is never done", !busy, String::new);

        // (Not for a file that changed since: the app has yet to read it. One
        // with a mistake in it stays until the next change in a window.)
        let saved = file_stamp(&self.settings_path) != self.settings_stamp
            || Settings::reload(&self.settings_path).map_or(true, |s| s == self.settings);
        user.rule("the settings aren't saved", saved, String::new);
        let saved = file_stamp(&self.timeline_path) != self.timeline_stamp
            || timeline::Timeline::load(&self.timeline_path).map_or(true, |t| t == self.timeline);
        user.rule("the timeline isn't saved", saved, String::new);

        let theme = apply::resolve_theme(&self.settings.theme);
        let follows =
            busy || self.current_theme.is_some() || self.asked_theme.is_none_or(|t| t == theme);
        user.rule("the wallpaper doesn't follow the theme", follows, || {
            format!("{:?} for {theme:?}", self.asked_theme)
        });
        if let Some(gone) = self.current.as_ref().filter(|p| !p.exists()) {
            user.notes
                .insert(format!("on screen, but deleted: {}", gone.display()));
        }

        let ours = StillStore::default_location().map(|s| s.dir().to_path_buf());
        let restored = self.restored();
        let mut bad = Vec::new();
        if let (Some(host), Ok(ours), false) = (&user.host, ours, busy) {
            for (m, was) in &user.before {
                let on = host.current(m).ok().flatten();
                let right = if restored {
                    on == *was
                } else {
                    on.as_ref().is_some_and(|p| p.starts_with(&ours))
                };
                if !right {
                    bad.push(format!("{on:?} on {} (was {was:?})", m.id));
                }
            }
        }
        let name = if restored {
            "Restore didn't bring the wallpaper back"
        } else {
            "the desktop shows something else"
        };
        for n in [
            "Restore didn't bring the wallpaper back",
            "the desktop shows something else",
        ] {
            user.rule(n, n != name || bad.is_empty(), || bad.join(", "));
        }
    }
}

/// One thing done with the mouse or the keyboard in a window.
fn fake_events(w: &ui::UiWindow, dice: &mut u64) -> Vec<Vec<Event>> {
    let mut user = Dice(dice);
    let (ctx, size) = (w.fake_context(), w.fake_size());
    let targets: Vec<egui::Rect> = ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, ws)| ws.iter().copied())
            .filter(|w| w.enabled && w.sense.interactive() && w.interact_rect.is_positive())
            .map(|w| w.interact_rect)
            .collect()
    });
    let aim = |user: &mut Dice| -> Pos2 {
        if targets.is_empty() || user.below(12) == 0 {
            return pos2(user.between(0.0, size.x), user.between(0.0, size.y));
        }
        let r = targets[user.below(targets.len())];
        pos2(
            user.between(r.left(), r.right()).clamp(0.0, size.x),
            user.between(r.top(), r.bottom()).clamp(0.0, size.y),
        )
    };
    let press = |pos, pressed, button| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let key = |key, pressed, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    if ctx.text_edit_focused() && user.below(2) == 0 {
        let text = [
            "evening",
            "Harbour at night",
            "0",
            "-1",
            "12:30",
            "99:99",
            "40.7, -74",
            "NaN, inf",
            "../../x",
            "\u{65e5}\u{672c}\u{1f980}",
            "  ",
            "18446744073709551616",
        ][user.below(12)];
        let end = [Key::Enter, Key::Tab, Key::Escape][user.below(3)];
        return vec![
            vec![key(Key::A, true, Modifiers::COMMAND)],
            vec![key(Key::A, false, Modifiers::COMMAND)],
            vec![Event::Text(text.into())],
            vec![key(end, true, Modifiers::NONE)],
            vec![key(end, false, Modifiers::NONE)],
        ];
    }
    let at = aim(&mut user);
    let button = if user.below(8) == 0 {
        PointerButton::Secondary
    } else {
        PointerButton::Primary
    };
    let click = [
        vec![Event::PointerMoved(at)],
        vec![press(at, true, button)],
        vec![press(at, false, button)],
    ];
    match user.below(12) {
        0..=6 => click.to_vec(),
        7 => [&click[..], &click[1..]].concat(),
        8 => {
            let to = aim(&mut user);
            vec![
                vec![Event::PointerMoved(at)],
                vec![press(at, true, PointerButton::Primary)],
                vec![Event::PointerMoved(at + (to - at) * 0.4)],
                vec![Event::PointerMoved(to)],
                vec![press(to, false, PointerButton::Primary)],
            ]
        }
        9 => {
            let k = [
                Key::Enter,
                Key::Escape,
                Key::Tab,
                Key::Space,
                Key::Delete,
                Key::ArrowDown,
                Key::ArrowUp,
                Key::ArrowRight,
                Key::Plus,
                Key::Minus,
            ][user.below(10)];
            let m = [Modifiers::NONE, Modifiers::NONE, Modifiers::COMMAND][user.below(3)];
            vec![vec![key(k, true, m)], vec![key(k, false, m)]]
        }
        _ => vec![
            vec![Event::PointerMoved(at)],
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, user.between(-700.0, 700.0)),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }],
        ],
    }
}

/// The user's dice, for the part that has a window borrowed.
struct Dice<'a>(&'a mut u64);

impl Dice<'_> {
    fn below(&mut self, n: usize) -> usize {
        *self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.below(10_000) as f32 / 10_000.0
    }
}
