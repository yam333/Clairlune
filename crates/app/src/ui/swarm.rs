//! A crowd of made-up people at the app's windows, to find what breaks.
//!
//! Each fake user sits at all five windows over one simulated app (the same
//! settings, library, timeline and archive, changed by what the windows ask
//! for). They have habits (clicking, dragging, typing nonsense, resizing...)
//! and each has only some of them: testers who all do a bit of everything
//! find less than a crowd where each does a few things a lot. They aim at the
//! controls egui says are there. After every frame the same rules hold:
//!
//! - nothing panics;
//! - a change to the settings or the timeline is announced, or it would be
//!   lost when Clairlune closes;
//! - both are values the files can hold, and come back the same from them;
//! - one key press does one thing, and typing in a box only types;
//! - no text is cut off at the side, no control is out of reach or without a
//!   name for a screen reader, and nothing on screen reads like a mistake
//!   ("NaN").
//!
//! Everything a user does follows from their number, so a failure names the
//! one to call back: `CLAIRLUNE_SWARM_SEED=<number> CLAIRLUNE_SWARM_USERS=1
//! cargo test -p clairlune --bin clairlune crowd -- --ignored`.

use super::*;
use crate::archive::Entry;
use crate::library::{BuddyChoice, DisplayChoice, ThemeChoice};
use crate::timeline::{self, Timeline};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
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
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
    fn unit(&mut self) -> f32 {
        self.below(10_001) as f32 / 10_000.0
    }
    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// What people type into boxes meant for something else.
const TYPED: [&str; 34] = [
    "",
    " ",
    "0",
    "7",
    "42",
    "-1",
    "1e9",
    "18446744073709551615",
    "18446744073709551616",
    "12:30",
    "24:00",
    "7:5",
    "23:59",
    "00:00",
    "99:99",
    ":",
    "40.71, -74.01",
    "91, 181",
    "-90,-180",
    "NaN, NaN",
    "inf,inf",
    "0,0",
    ",",
    ",,,",
    "évening, calm, évening",
    "\u{65e5}\u{672c}\u{8a9e}",
    "\u{1f980}\u{1f319}",
    "\u{202e}abc",
    "e\u{301}",
    "a\nb",
    "<script>",
    "../../x",
    "\"quote'",
    "a very long line of text that goes on and on and on, further than any box here was made for, and then some",
];

const KEYS: [Key; 22] = [
    Key::Tab,
    Key::Enter,
    Key::Escape,
    Key::Space,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::Delete,
    Key::Backspace,
    Key::Home,
    Key::End,
    Key::PageDown,
    Key::A,
    Key::Z,
    Key::D,
    Key::N,
    Key::F,
    Key::CloseBracket,
    Key::OpenBracket,
    Key::Plus,
    Key::Minus,
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Habit {
    Click,
    DoubleClick,
    RightClick,
    Drag,
    Type,
    Keys,
    Scroll,
    Resize,
    Zoom,
    Wander,
    Wait,
    Theme,
    /// Things change under them: an entry expires, a job runs, a monitor goes.
    World,
}

const HABITS: [Habit; 13] = [
    Habit::Click,
    Habit::DoubleClick,
    Habit::RightClick,
    Habit::Drag,
    Habit::Type,
    Habit::Keys,
    Habit::Scroll,
    Habit::Resize,
    Habit::Zoom,
    Habit::Wander,
    Habit::Wait,
    Habit::Theme,
    Habit::World,
];

/// One window: what `UiWindow` holds, without the window.
struct Screen {
    kind: Kind,
    ctx: egui::Context,
    view: ViewState,
    library: library_view::LibraryState,
    timeline: timeline_view::TimelineState,
    archive: archive_view::ArchiveState,
    ascii: ascii_view::AsciiState,
    size: Vec2,
    scale: f32,
    /// Asked for with the keys.
    zoom: f32,
    time: f64,
    held: bool,
    /// Layout that looked wrong in the last frame. egui needs a frame to get
    /// over a resize, so only what is still there in the next one counts.
    suspects: Vec<String>,
    /// What a screen reader would say of each control in the last frame.
    names: HashMap<egui::accesskit::NodeId, Named>,
}

#[derive(Clone, Debug, PartialEq)]
struct Named {
    role: egui::Role,
    label: String,
    value: String,
}

impl Screen {
    fn name(&self, id: egui::Id) -> Option<&Named> {
        self.names.get(&id.accesskit_id())
    }

    fn boxes(&self) -> Vec<(Rect, String)> {
        widgets(&self.ctx)
            .into_iter()
            .filter(|w| w.interact_rect.is_positive())
            .filter_map(|w| {
                let n = self.name(w.id)?;
                (n.role == egui::Role::TextInput || n.role == egui::Role::MultilineTextInput)
                    .then(|| (w.interact_rect, n.value.clone()))
            })
            .collect()
    }
}

fn least(kind: Kind) -> Vec2 {
    let (w, h) = least_size(kind);
    vec2(w as f32, h as f32)
}

/// A folder with a few pictures in it, made once for the whole crowd.
fn pictures() -> &'static Path {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("clairlune-swarm-pictures");
        for (name, w, h) in [
            ("lib_a", 480u32, 270u32),
            ("lib_b", 480, 1040),
            ("lib_c", 1, 1),
        ] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            let img = egui::ColorImage::filled([w as usize, h as usize], egui::Color32::BROWN);
            save_png(&dir.join(name).join("thumb.png"), &img).unwrap();
        }
        std::fs::create_dir_all(dir.join("lib_bad")).unwrap();
        std::fs::write(dir.join("lib_bad").join("thumb.png"), b"not a picture").unwrap();
        dir
    })
}

struct Desk {
    dice: Dice,
    screens: Vec<Screen>,
    theme: Theme,
    settings: Settings,
    saved: Settings,
    status: Status,
    items: Vec<Item>,
    uses: BTreeMap<String, Vec<String>>,
    timeline: Timeline,
    saved_timeline: Timeline,
    entries: Vec<Entry>,
    current: Option<String>,
    /// Frames since the settings or the timeline differ from what was saved.
    unsaid: usize,
    /// What they did last, for the report.
    did: Vec<String>,
    /// What they got the windows to do, and how often: a crowd that never
    /// types in a box or never deletes anything says little.
    reached: BTreeMap<String, u64>,
    problems: BTreeMap<String, String>,
}

fn names(dice: &mut Dice) -> String {
    dice.pick(&[
        "Quiet harbour", "x", "", "   ", "\u{65e5}\u{672c}\u{306e}\u{6708}\u{591c}", "\u{1f980}\u{1f980}\u{1f980}",
        "A name that somebody pasted in from a web page and never looked at again, so it is far too long for any row",
        "Averyveryveryverylongnamewithnospacesinitatallwhichcannotbewrappedanywhereatallnotevenhere",
        "Couldn't open /Users/somebody/Pictures/Holidays 2026/the lake/an empty one.jpg: Format error decoding Jpeg: I/O errors Not enough bytes, expected 2 but found 0",
    ])
    .to_string()
}

impl Desk {
    fn new(number: u64) -> Desk {
        let mut dice = Dice(number);
        let some = |dice: &mut Dice, most: usize| match dice.below(4) {
            0 => 0,
            1 => 1,
            _ => dice.below(most),
        };
        let items: Vec<Item> = (0..some(&mut dice, 30))
            .map(|i| {
                let mut item = Item {
                    id: match i {
                        0 => "lib_a".into(),
                        1 => "lib_b".into(),
                        2 => "lib_c".into(),
                        3 => "lib_bad".into(),
                        _ => format!("lib_{i}"),
                    },
                    name: names(&mut dice),
                    created: *dice.pick(&[0, 1_790_000_000, u64::MAX]),
                    tags: (0..dice.below(5)).map(|_| names(&mut dice)).collect(),
                    display: DisplayChoice::Follow,
                    theme: ThemeChoice::Follow,
                    buddy: BuddyChoice::Follow,
                    seed: dice.next(),
                    archetype: dice
                        .pick(&["shore", "standing_stones", "", "no_such_place", "photo"])
                        .to_string(),
                    activity: dice
                        .pick(&[None, Some("stroll".into()), Some("no_such_thing".into())])
                        .clone(),
                    generator_version: 4,
                };
                let id = item.id.clone();
                item.tidy(&id);
                item
            })
            .collect();
        let mut created = 0;
        let entries: Vec<Entry> = (0..some(&mut dice, 60))
            .map(|i| {
                created += dice.below(200_000) as u64;
                Entry {
                    name: if i < 3 {
                        ["lib_a", "lib_b", "lib_bad"][i].into()
                    } else {
                        format!("entry-{i}")
                    },
                    created: 1_790_000_000 + created,
                    seed: dice.next(),
                    theme: dice.pick(&["dark", "light", ""]).to_string(),
                    archetype: "shore".into(),
                    activity: dice.pick(&[None, Some("stroll".into())]).clone(),
                    moment: ["whale", "no_such_moment"].get(i).map(|m| m.to_string()),
                    label: dice.chance(4).then(|| names(&mut dice)),
                    pinned: dice.chance(3),
                    bytes: *dice.pick(&[0, 1, 900_000, 40_000_000, u64::MAX / 100]),
                }
            })
            .collect();
        let current = (!entries.is_empty()).then(|| dice.pick(&entries).name.clone());
        let mut desk = Desk {
            screens: Vec::new(),
            theme: Theme::Dark,
            settings: Settings::default(),
            saved: Settings::default(),
            status: Status {
                what: "stroll in cave".into(),
                seed: Some(dice.next()),
                next_in_minutes: Some(12),
                start_at_login: Some(false),
                at_oldest: dice.chance(4),
                ask_start_at_login: dice.chance(6),
                export_dir: "C:/Users/someone/Pictures/Clairlune".into(),
                report: "Clairlune 0.0.0\n".repeat(dice.below(40)),
                ..Status::default()
            },
            items,
            uses: BTreeMap::new(),
            timeline: Timeline::default(),
            saved_timeline: Timeline::default(),
            entries,
            current,
            unsaid: 0,
            did: Vec::new(),
            reached: BTreeMap::new(),
            problems: BTreeMap::new(),
            dice,
        };
        desk.plug_monitors();
        for kind in [
            Kind::Settings,
            Kind::Library,
            Kind::Timeline,
            Kind::Archive,
            Kind::Ascii,
        ] {
            let ctx = context(desk.theme);
            ctx.enable_accesskit();
            let section = *desk.dice.pick(&view::Section::ALL);
            desk.screens.push(Screen {
                kind,
                ctx,
                view: ViewState {
                    section,
                    thumb: None,
                    toast: None,
                    page: Default::default(),
                    backdrop: None,
                    grain: None,
                    chrome: None,
                    lands: Default::default(),
                },
                library: Default::default(),
                timeline: Default::default(),
                archive: Default::default(),
                ascii: Default::default(),
                size: least(kind),
                scale: 1.0,
                zoom: 1.0,
                time: 0.0,
                held: false,
                suspects: Vec::new(),
                names: HashMap::new(),
            });
        }
        desk
    }

    /// One to four monitors, side by side, above each other, or anyhow.
    fn plug_monitors(&mut self) {
        let d = &mut self.dice;
        let n = 1 + d.below(4);
        let (mut x, mut y) = (0, 0);
        self.status.screens = (0..n)
            .map(|i| {
                let (w, h) = *d.pick(&[
                    (1920, 1080),
                    (2560, 1440),
                    (3840, 2160),
                    (1080, 1920),
                    (3440, 1440),
                    (1280, 800),
                ]);
                let m = clairlune_platform::Monitor {
                    id: format!("DISPLAY{i}"),
                    x,
                    y,
                    width: w,
                    height: h,
                    primary: i == 0,
                    scale: *d.pick(&[1, 1, 2]),
                };
                let (aw, ah) = m.arranged_size();
                match d.below(4) {
                    0 => y += ah as i32,
                    1 => x -= aw as i32,
                    _ => x += aw as i32,
                }
                m
            })
            .collect();
        let names = crate::tray::monitor_labels(&self.status.screens);
        self.status.monitors = self
            .status
            .screens
            .iter()
            .map(|m| m.id.clone())
            .zip(names)
            .collect();
    }

    fn wrong(&mut self, at: usize, what: String) {
        let page = match self.screens[at].kind {
            Kind::Settings => format!("Settings > {}", self.screens[at].view.section.name()),
            k => format!("{k:?}"),
        };
        let last = self
            .did
            .iter()
            .rev()
            .take(6)
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        let s = &self.screens[at];
        self.problems
            .entry(format!("[{page}] {what}"))
            .or_insert_with(|| format!("{:?} at {}: {last}", s.size, s.scale));
    }

    /// Runs one frame of a window and checks the rules.
    fn frame(&mut self, at: usize, events: Vec<Event>) {
        let theme = self.theme;
        let s = &mut self.screens[at];
        s.time += 1.0 / 30.0;
        let room = zoom_to_fit(&s.ctx, s.kind, s.size, s.zoom);
        let size = s.size / s.ctx.zoom_factor();
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            focused: true,
            time: Some(s.time),
            max_texture_side: Some(8192),
            events,
            ..Default::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(s.scale);
        let mut actions = Vec::new();
        let ctx = s.ctx.clone();
        let key = input.events.iter().find_map(|e| match e {
            Event::Key {
                key, pressed: true, ..
            } => Some(*key),
            _ => None,
        });
        let typing = key.is_some() && ctx.text_edit_focused();
        let mut out = ctx.run_ui(input, |ui| {
            zoom_keys(ui.ctx(), &mut s.zoom, room);
            let mut model = Model {
                settings: &mut self.settings,
                status: &self.status,
                library: &self.items,
                library_dir: pictures(),
                uses: &self.uses,
                timeline: &mut self.timeline,
                archive: &self.entries,
                archive_dir: pictures(),
                current_entry: self.current.as_deref(),
            };
            show(
                ui,
                s.kind,
                theme,
                &mut s.view,
                (
                    &mut s.library,
                    &mut s.timeline,
                    &mut s.archive,
                    &mut s.ascii,
                ),
                &mut model,
                &mut actions,
            );
        });
        s.view.chrome = None;
        out.textures_delta.clear();
        if let Some(tree) = out.platform_output.accesskit_update.take() {
            s.names = tree
                .nodes
                .iter()
                .map(|(id, n)| {
                    let named = Named {
                        role: n.role(),
                        // Its own name, or that of the text beside it.
                        label: match (n.label(), n.labelled_by()) {
                            (Some(l), _) => l.to_string(),
                            (None, []) => String::new(),
                            (None, _) => "(the text beside it)".into(),
                        },
                        value: n.value().unwrap_or_default().to_string(),
                    };
                    (*id, named)
                })
                .collect();
        }
        let texts = texts(&out.shapes);
        // Nothing is drawn while they aren't looking; making the triangles
        // is part of a frame, though, and can go wrong too.
        if self.dice.chance(20) {
            let shapes = std::mem::take(&mut out.shapes);
            ctx.tessellate(shapes, out.pixels_per_point);
        }
        let mut asked: Vec<String> = actions
            .iter()
            .filter(|a| !matches!(a, UiAction::AsciiStatusNote(_)))
            .map(|a| {
                format!("{a:?}")
                    .chars()
                    .take_while(|c| c.is_alphanumeric())
                    .collect()
            })
            .collect();
        asked.dedup();
        if key.is_some() && asked.len() > 1 {
            self.wrong(
                at,
                format!("{key:?} did two things: {}", asked.join(" and ")),
            );
        }
        if let (true, Some(did)) = (
            typing,
            asked.iter().find(|a| {
                !matches!(
                    a.as_str(),
                    "SettingsChanged" | "UpdateLibrary" | "TimelineChanged" | "FromSeed"
                )
            }),
        ) {
            self.wrong(at, format!("{key:?} in a text box: {did}"));
        }
        for a in &asked {
            *self.reached.entry(a.clone()).or_default() += 1;
        }
        for a in actions {
            self.answer(at, a);
        }
        let size = self.screens[at].size / ctx.zoom_factor();
        self.check(at, size, &ctx, texts);
    }

    /// What the app does with a window's request, near enough.
    fn answer(&mut self, at: usize, action: UiAction) {
        match action {
            UiAction::SettingsChanged => {
                self.saved = self.settings.clone();
                self.theme = match self.settings.theme.mode {
                    crate::settings::ThemeMode::Light => Theme::Light,
                    crate::settings::ThemeMode::Dark => Theme::Dark,
                    _ => self.theme,
                };
                self.restyle();
            }
            UiAction::TimelineChanged => {
                self.saved_timeline = self.timeline.clone();
                self.recount();
            }
            UiAction::AnswerStartAtLogin(_) => self.status.ask_start_at_login = false,
            UiAction::SetStartAtLogin(on) => self.status.start_at_login = Some(on),
            UiAction::Resume => {
                self.settings.schedule.paused = false;
                self.saved.schedule.paused = false;
                self.status.paused = false;
            }
            UiAction::DeleteLibrary { id, forget } => {
                self.items.retain(|i| i.id != id);
                self.timeline.forget_item(&id, forget);
                self.saved_timeline = self.timeline.clone();
                self.recount();
            }
            UiAction::UpdateLibrary(item) => {
                let unnamed = item.name.trim().is_empty();
                if unnamed
                    && self
                        .items
                        .iter()
                        .any(|i| i.id == item.id && i.name != item.name)
                {
                    self.wrong(at, "took a library item's name away".into());
                }
                match self.items.iter_mut().find(|i| i.id == item.id) {
                    Some(i) => *i = *item,
                    None => self.wrong(at, "changed a library item that isn't there".into()),
                }
            }
            UiAction::PinArchive { name, pinned } => {
                if let Some(e) = self.entries.iter_mut().find(|e| e.name == name) {
                    e.pinned = pinned;
                }
            }
            UiAction::DeleteArchive(name) => {
                self.entries.retain(|e| e.name != name);
                if self.current.as_deref() == Some(&name) {
                    self.current = None;
                }
            }
            UiAction::ApplyArchive(name) => self.current = Some(name),
            UiAction::ApplyLibrary(id) => {
                if !self.items.iter().any(|i| i.id == id) {
                    self.wrong(at, "showed a library item that isn't there".into());
                }
            }
            UiAction::ChooseAsciiImage | UiAction::PasteAsciiImage | UiAction::LoadAsciiFile(_) => {
                let (w, h) =
                    *self
                        .dice
                        .pick(&[(1, 1), (1, 900), (900, 1), (3, 3), (64, 48), (300, 200)]);
                let see_through = self.dice.chance(4);
                let px = (0..w * h * 4)
                    .map(|i| {
                        if i % 4 == 3 && see_through {
                            0
                        } else {
                            self.dice.next() as u8
                        }
                    })
                    .collect();
                let img = clairlune_render::img2ascii::RgbaImage::new(w, h, px).unwrap();
                let name = names(&mut self.dice);
                self.screens[4].ascii.set_image(name, img);
            }
            UiAction::AsciiStatusNote(note) => self.status.note = Some(note),
            _ => {}
        }
    }

    fn restyle(&mut self) {
        for s in &mut self.screens {
            style::apply(&s.ctx, self.theme);
            s.ascii.on_theme_changed();
        }
    }

    fn recount(&mut self) {
        self.uses = self
            .items
            .iter()
            .map(|i| (i.id.clone(), self.timeline.uses(&i.id)))
            .filter(|(_, u)| !u.is_empty())
            .collect();
    }

    fn check(
        &mut self,
        at: usize,
        size: Vec2,
        ctx: &egui::Context,
        texts: Vec<(String, Rect, Rect)>,
    ) {
        let mut suspects: Vec<(String, String)> = Vec::new();
        // Changes reach the app (a drag may say so when it ends).
        if self.settings == self.saved && self.timeline == self.saved_timeline {
            self.unsaid = 0;
        } else if !self.screens[at].held {
            self.unsaid += 1;
        }
        if self.unsaid > 6 {
            let what = if self.settings != self.saved {
                format!(
                    "changed the settings without saying so: {}",
                    first_difference(&self.saved, &self.settings)
                )
            } else {
                "changed the timeline without saying so".into()
            };
            self.wrong(at, what);
            self.saved = self.settings.clone();
            self.saved_timeline = self.timeline.clone();
        }
        for p in bad_settings(&self.settings)
            .into_iter()
            .chain(bad_timeline(&self.timeline))
        {
            self.wrong(at, p);
        }
        let notes: Vec<Rect> = texts
            .iter()
            .filter(|(text, ..)| self.status.note.as_ref() == Some(text))
            .map(|(_, shown, _)| *shown)
            .collect();
        for (text, shown, clip) in texts {
            if [
                "NaN",
                "inf ",
                "Some(",
                "{}",
                "of widget ID",
                "every Only",
                "  ,",
                "-0 ",
            ]
            .iter()
            .any(|b| text.contains(b))
                && !TYPED.iter().any(|t| !t.is_empty() && text.contains(t))
                && !self.did.iter().any(|d| d.contains("NaN"))
            {
                self.wrong(
                    at,
                    format!("reads {:?}", text.chars().take(80).collect::<String>()),
                );
            }
            let up_and_down =
                shown.top() >= clip.top() - 1.0 && shown.bottom() <= clip.bottom() + 1.0;
            let cut = (shown.right() - clip.right()).max(clip.left() - shown.left());
            // (Text with less room than it needs is clipped on purpose: a
            // short slot's label, a long value in its box, the drifting name.)
            let had_room = shown.width() + 18.0 < clip.width();
            // (Nor what is being dragged, a monitor in the arrangement.)
            let held = self.screens[at].held;
            if up_and_down && cut > 3.0 && had_room && !held {
                let what: String = text.chars().take(60).collect();
                suspects.push((
                    format!("text cut off at the side: {what:?}"),
                    format!("cut {cut:.0}: {shown:?} in {clip:?}"),
                ));
            }
        }
        let screen = &self.screens[at];
        // The note at the sidebar's foot. (Under the pointer it opens in full.)
        let pointer = ctx.pointer_latest_pos().unwrap_or(Pos2::ZERO);
        if let Some(note) = &self.status.note
            && screen.kind == Kind::Settings
            && !notes.iter().any(|r| r.expand(8.0).contains(pointer))
        {
            for w in widgets(ctx) {
                let section = screen.name(w.id).is_some_and(|n| {
                    view::Section::ALL.iter().any(|s| s.name() == n.label)
                        && w.rect.left() < view::SETTINGS_MIN_WIDTH / 4.0
                });
                if section && let Some(r) = notes.iter().find(|r| r.shrink(2.0).intersects(w.rect))
                {
                    suspects.push((
                        "the note is over the sections".into(),
                        format!("{r:?} over {:?}: {note:?}", w.rect),
                    ));
                }
            }
        }
        let named = |id| {
            screen.name(id).map_or("a control".to_string(), |n| {
                let label: String = n.label.chars().take(40).collect();
                format!("{:?} {label:?}", n.role)
            })
        };
        // Someone who can't see the window hears what each control is.
        for w in widgets(ctx) {
            let n = screen.name(w.id);
            let input = n.is_some_and(|n| egui::accessibility::is_input(n.role));
            // (Tab stops there, so it is told what it is.)
            let stop = w.sense.is_focusable() && w.enabled && w.visible;
            if (input || stop) && n.is_none_or(|n| n.label.trim().is_empty()) {
                suspects.push((
                    format!("a {:?} without a name", n.map(|n| n.role)),
                    format!("it is at {:?} and says {:?}", w.rect, n.map(|n| &n.value)),
                ));
            }
        }
        let out_of_reach: Vec<(String, Rect)> = widgets(ctx)
            .into_iter()
            .filter(|w| w.rect.width() > 1.0 && w.rect.height() > 1.0)
            .filter_map(|w| {
                if !w.rect.is_finite() {
                    return Some((format!("{} is nowhere", named(w.id)), w.rect));
                }
                let across = w.rect.right() > size.x + 2.0 || w.rect.left() < -2.0;
                // (What's being dragged goes where the pointer goes.)
                (w.visible && across && !screen.held && w.rect.width() < size.x).then(|| {
                    (
                        format!("{} is partly outside the window", named(w.id)),
                        w.rect,
                    )
                })
            })
            .collect();
        suspects.extend(
            out_of_reach
                .into_iter()
                .map(|(what, rect)| (what, format!("it is at {rect:?}"))),
        );
        let before = std::mem::replace(
            &mut self.screens[at].suspects,
            suspects.iter().map(|(what, _)| what.clone()).collect(),
        );
        for (what, how) in suspects {
            if before.contains(&what) {
                self.did.push(how);
                self.wrong(at, what);
                self.did.pop();
            }
        }
    }

    /// Something to aim at: a control, now and then a random spot.
    fn aim(&mut self, at: usize, drag: bool) -> Pos2 {
        let s = &self.screens[at];
        let bounds = Rect::from_min_size(Pos2::ZERO, s.size);
        let targets: Vec<Rect> = widgets(&s.ctx)
            .into_iter()
            .filter(|w| {
                if drag {
                    w.sense.senses_drag()
                } else {
                    w.sense.senses_click()
                }
            })
            .map(|w| w.interact_rect.intersect(bounds))
            .filter(|r| r.is_positive())
            .collect();
        let d = &mut self.dice;
        if targets.is_empty() || d.chance(12) {
            return pos2(
                d.between(-5.0, s.size.x + 5.0),
                d.between(-5.0, s.size.y + 5.0),
            );
        }
        let r = *d.pick(&targets);
        pos2(
            d.between(r.left(), r.right()),
            d.between(r.top(), r.bottom()),
        )
    }

    fn click(&mut self, at: usize, pos: Pos2, button: PointerButton, times: usize) {
        let press = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(at, vec![Event::PointerMoved(pos)]);
        for _ in 0..times {
            self.frame(at, vec![press(true)]);
            self.frame(at, vec![press(false)]);
        }
    }

    fn act(&mut self, at: usize, habit: Habit) {
        let page = self.screens[at].view.section;
        self.did.push(if at == 0 {
            format!("{habit:?} {}", page.name())
        } else {
            format!("{habit:?} {:?}", self.screens[at].kind)
        });
        match habit {
            Habit::Click | Habit::DoubleClick | Habit::RightClick => {
                let pos = self.aim(at, false);
                let button = if habit == Habit::RightClick {
                    PointerButton::Secondary
                } else {
                    PointerButton::Primary
                };
                self.click(
                    at,
                    pos,
                    button,
                    if habit == Habit::DoubleClick { 2 } else { 1 },
                );
            }
            Habit::Drag => {
                let from = self.aim(at, true);
                let press = |pos, pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                self.frame(at, vec![Event::PointerMoved(from)]);
                self.screens[at].held = true;
                self.frame(at, vec![press(from, true)]);
                let mut pos = from;
                for _ in 0..1 + self.dice.below(8) {
                    pos = match self.dice.below(6) {
                        0 => self.aim(at, false),
                        1 => {
                            pos + vec2(
                                self.dice.between(-3000.0, 3000.0),
                                self.dice.between(-3000.0, 3000.0),
                            )
                        }
                        _ => {
                            pos + vec2(
                                self.dice.between(-90.0, 90.0),
                                self.dice.between(-40.0, 40.0),
                            )
                        }
                    };
                    self.frame(at, vec![Event::PointerMoved(pos)]);
                    if self.dice.chance(12) {
                        self.world();
                    }
                }
                self.screens[at].held = false;
                if self.dice.chance(8) {
                    // Let go somewhere else entirely.
                    self.frame(at, vec![Event::PointerGone]);
                } else if self.dice.chance(8) {
                    self.press_key(at, Key::Escape, Modifiers::NONE);
                }
                self.frame(at, vec![press(pos, false)]);
            }
            Habit::Type => {
                // Into a box if there is one, over what it holds.
                let boxes = self.screens[at].boxes();
                if !boxes.is_empty() {
                    let r = self.dice.pick(&boxes).0;
                    self.click(at, r.center(), PointerButton::Primary, 1);
                    self.press_key(at, Key::A, Modifiers::COMMAND);
                    if self.screens[at].ctx.text_edit_focused() {
                        *self.reached.entry("(a text box)".into()).or_default() += 1;
                    }
                }
                let text = self.dice.pick(&TYPED).to_string();
                self.did.push(format!("typed {text:?}"));
                if self.dice.chance(4) {
                    self.frame(at, vec![Event::Paste(text)]);
                } else {
                    for c in text.chars().take(24) {
                        self.frame(at, vec![Event::Text(c.to_string())]);
                    }
                }
                match self.dice.below(4) {
                    0 => self.press_key(at, Key::Enter, Modifiers::NONE),
                    1 => self.press_key(at, Key::Tab, Modifiers::NONE),
                    2 => self.press_key(at, Key::Escape, Modifiers::NONE),
                    _ => {}
                }
            }
            Habit::Keys => {
                for _ in 0..1 + self.dice.below(6) {
                    let key = *self.dice.pick(&KEYS);
                    let mods = *self.dice.pick(&[
                        Modifiers::NONE,
                        Modifiers::NONE,
                        Modifiers::SHIFT,
                        Modifiers::COMMAND,
                    ]);
                    self.press_key(at, key, mods);
                }
                if self.dice.chance(5) {
                    let e = if self.dice.chance(2) {
                        Event::Copy
                    } else {
                        Event::Cut
                    };
                    self.frame(at, vec![e]);
                }
            }
            Habit::Scroll => {
                let pos = self.aim(at, false);
                let delta = vec2(
                    self.dice.between(-60.0, 60.0),
                    self.dice.between(-900.0, 900.0),
                );
                self.frame(at, vec![Event::PointerMoved(pos)]);
                for _ in 0..4 {
                    self.frame(
                        at,
                        vec![Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: delta / 4.0,
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            modifiers: Modifiers::NONE,
                        }],
                    );
                }
            }
            Habit::Resize => {
                let least = least(self.screens[at].kind);
                self.screens[at].size = match self.dice.below(5) {
                    0 => least,
                    // On a screen that's smaller than that.
                    4 => (least * self.dice.between(0.6, 1.0)).round(),
                    1 => vec2(3840.0, 2080.0),
                    2 => vec2(least.x, 2000.0),
                    _ => {
                        least
                            + vec2(
                                self.dice.between(0.0, 1200.0),
                                self.dice.between(0.0, 700.0),
                            )
                            .round()
                    }
                };
                self.frame(at, vec![]);
            }
            Habit::Zoom => {
                self.screens[at].scale = *self.dice.pick(&[1.0, 1.25, 1.5, 1.75, 2.0, 3.0]);
                self.frame(at, vec![]);
            }
            Habit::Wander => {
                for _ in 0..5 {
                    let pos = self.aim(at, false);
                    self.frame(at, vec![Event::PointerMoved(pos)]);
                }
                self.frame(at, vec![Event::PointerGone]);
            }
            Habit::Wait => {
                self.screens[at].time += f64::from(self.dice.between(0.1, 5000.0));
                self.frame(at, vec![]);
            }
            Habit::Theme => {
                self.theme = if self.theme == Theme::Dark {
                    Theme::Light
                } else {
                    Theme::Dark
                };
                self.restyle();
            }
            Habit::World => self.world(),
        }
        self.frame(at, vec![]);
        self.frame(at, vec![]);
    }

    fn press_key(&mut self, at: usize, key: Key, modifiers: Modifiers) {
        let e = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let arrow = matches!(
            key,
            Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
        );
        let (focus, chosen) = (self.focus(at), self.chosen(at));
        self.frame(at, vec![Event::ModifiersChanged(modifiers), e(true)]);
        self.frame(at, vec![e(false), Event::ModifiersChanged(Modifiers::NONE)]);
        // An arrow moves the focus or changes something, never both.
        if arrow && focus.is_some() && self.focus(at) != focus {
            let now = self.chosen(at);
            if now != chosen {
                self.wrong(at, format!("{key:?} moved the focus and changed something"));
            }
        }
    }

    fn focus(&self, at: usize) -> Option<egui::Id> {
        self.screens[at].ctx.memory(|m| m.focused())
    }

    /// What is chosen in a window: what arrows can change.
    fn chosen(&self, at: usize) -> String {
        let s = &self.screens[at];
        format!(
            "{:?} {:?} {:?} {:?} {:?}",
            s.library.selected,
            s.archive.selected,
            s.timeline.selected,
            s.ascii.config,
            self.settings
        )
    }

    fn world(&mut self) {
        match self.dice.below(8) {
            0 => {
                self.items.pop();
            }
            1 if !self.entries.is_empty() => {
                self.entries.remove(0);
            }
            2 => self.status.busy = !self.status.busy,
            3 => self.plug_monitors(),
            4 => {
                self.status.note = Some(names(&mut self.dice));
                self.status.installing =
                    self.dice.chance(2).then(|| "Downloading 9.9.9: 40%".into());
                self.status.update_note = self
                    .dice
                    .chance(2)
                    .then(|| "Clairlune 9.9.9 is out.".into());
                self.status.update_url = self.dice.chance(2).then(|| "https://example.com".into());
            }
            5 => {
                self.status.seed = self.dice.chance(2).then(|| self.dice.next());
                self.status.is_photo = self.dice.chance(3);
                self.status.live_active = self.dice.chance(2);
                self.status.live = [
                    None,
                    Some("Playing on 2 monitors at 30 fps.".into()),
                    Some("Live isn't available here (system call failed: no Progman window: The system cannot find the file specified. (0x80070002)); the still frame is the wallpaper.".into()),
                ][self.dice.below(3)]
                .clone();
                self.status.next_in_minutes = *self.dice.pick(&[
                    None,
                    Some(0),
                    Some(1),
                    Some(59),
                    Some(1440),
                    Some(u64::MAX),
                ]);
            }
            6 => {
                // Another copy of the files, edited by hand.
                self.timeline.week = Default::default();
                self.saved_timeline = self.timeline.clone();
            }
            _ => self.current = None,
        }
        self.recount();
    }
}

/// One frame of a window's content, as `UiWindow::paint` has it.
fn show(
    ui: &mut egui::Ui,
    kind: Kind,
    theme: Theme,
    view: &mut ViewState,
    (library, timeline, archive, ascii): (
        &mut library_view::LibraryState,
        &mut timeline_view::TimelineState,
        &mut archive_view::ArchiveState,
        &mut ascii_view::AsciiState,
    ),
    model: &mut Model,
    actions: &mut Vec<UiAction>,
) {
    match kind {
        Kind::Settings => view::show(ui, theme, view, model.settings, model.status, actions),
        Kind::Library => library_view::show(ui, theme, library, model, actions),
        Kind::Timeline => timeline_view::show(ui, theme, timeline, model, actions),
        Kind::Archive => archive_view::show(
            ui,
            theme,
            archive,
            &archive_view::ArchiveModel {
                entries: model.archive,
                dir: model.archive_dir,
                current: model.current_entry,
                keep_days: model.settings.archive.keep_days,
                max_mb: model.settings.archive.max_mb,
                buddy: model.settings.buddy.show,
                status: model.status,
            },
            actions,
        ),
        Kind::Ascii => ascii_view::show(ui, theme, ascii, model, actions),
    }
}

/// The controls of the frame before, as egui knows them.
fn widgets(ctx: &egui::Context) -> Vec<egui::WidgetRect> {
    ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, ws)| ws.iter().copied())
            .filter(|w| w.enabled && w.sense.interactive())
            .collect()
    })
}

/// Every text on screen: what it says, where it is, and where it may show.
fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect, Rect)> {
    fn walk(s: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect, Rect)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
            egui::Shape::Text(t) if t.angle == 0.0 && t.opacity_factor > 0.0 => {
                let r = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                if r.is_positive() {
                    out.push((t.galley.text().to_string(), r, clip));
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in shapes {
        walk(&c.shape, c.clip_rect, &mut out);
    }
    out
}

fn first_difference(a: &Settings, b: &Settings) -> String {
    let (a, b) = (
        toml::to_string(a).unwrap_or_default(),
        toml::to_string(b).unwrap_or_default(),
    );
    a.lines()
        .zip(b.lines())
        .find(|(a, b)| a != b)
        .map_or("a list".into(), |(a, b)| format!("{a} -> {b}"))
}

/// What the windows may leave in the settings.
fn bad_settings(s: &Settings) -> Vec<String> {
    let mut out = Vec::new();
    match toml::to_string_pretty(s).map(|t| toml::from_str::<Settings>(&t)) {
        Ok(Ok(back)) if back == *s => {}
        Ok(Ok(back)) => out.push(format!(
            "settings come back different: {}",
            first_difference(s, &back)
        )),
        Ok(Err(e)) => out.push(format!("settings can't be read back: {e}")),
        Err(e) => out.push(format!("settings can't be written: {e}")),
    }
    if ![6, 12, 24, 30, 60].contains(&s.live.smoothness_fps) {
        out.push(format!("{} frames a second", s.live.smoothness_fps));
    }
    for clock in [&s.theme.dark_from, &s.theme.light_from] {
        if crate::settings::parse_clock(clock).is_none() {
            out.push(format!("{clock:?} is no time of day"));
        }
    }
    if ![1, 7, 14, 30].contains(&s.general.check_updates_every_days) {
        out.push("an update check that isn't on the list".into());
    }
    let own = s.display.monitors.iter().filter_map(|m| m.content.as_ref());
    for c in own.chain([&s.content]) {
        let known = |list: &[String], all: &dyn Fn(&str) -> bool| list.iter().all(|id| all(id));
        let catalog = clairlune_scene::activity::builtin_catalog();
        if !known(&c.archetypes, &|id| {
            clairlune_scene::archetype::archetype(id).is_some()
        }) || !known(&c.activities, &|id| catalog.get(id).is_some())
            || !known(&c.weather, &|id| {
                clairlune_scene::archetype::WEATHERS.contains(&id)
            })
        {
            out.push("content that doesn't exist".into());
        }
        for list in [
            &c.archetypes,
            &c.activities,
            &c.weather,
            &c.looks,
            &c.zooms,
            &c.palettes,
            &c.letters,
        ] {
            let mut once = list.clone();
            once.sort();
            once.dedup();
            if once.len() != list.len() {
                out.push("the same choice twice".into());
            }
        }
    }
    for m in &s.display.monitors {
        if m.span_at
            .is_some_and(|[x, y]| x.abs().max(y.abs()) > 100_000)
        {
            out.push("a monitor miles away from the others".into());
        }
    }
    let mut ids: Vec<&String> = s.display.monitors.iter().map(|m| &m.id).collect();
    ids.sort();
    ids.dedup();
    if ids.len() != s.display.monitors.len() {
        out.push("a monitor twice".into());
    }
    out
}

fn bad_timeline(t: &Timeline) -> Vec<String> {
    let mut out = Vec::new();
    for day in std::iter::once(&t.single).chain(&t.week) {
        if !day.windows(2).all(|p| p[0].start < p[1].start) {
            out.push("slots out of order or at the same time".into());
        }
        if day.iter().any(|s| s.start >= 1440) {
            out.push("a slot past midnight".into());
        }
    }
    match Timeline::from_toml(&t.to_toml()) {
        Ok(back) if back == *t => {}
        Ok(_) => out.push("the timeline comes back different from its file".into()),
        Err(e) => out.push(format!("the timeline can't be read back: {e}")),
    }
    let _ = timeline::resolve(t, &jiff::tz::TimeZone::UTC, jiff::Timestamp::UNIX_EPOCH);
    out
}

/// One person's sitting. Returns what they found, with what they did, and
/// what they reached.
fn sit_down(number: u64, steps: usize) -> (BTreeMap<String, String>, BTreeMap<String, u64>) {
    let mut desk = Desk::new(number);
    let mut habits: Vec<Habit> = HABITS
        .iter()
        .copied()
        .filter(|_| desk.dice.chance(3))
        .collect();
    habits.push(*desk.dice.pick(&[Habit::Click, Habit::Drag, Habit::Click]));
    let did = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = did.clone();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut at = desk.dice.below(5);
        for _ in 0..steps {
            if desk.dice.chance(12) {
                at = desk.dice.below(5);
            }
            if at == 0 && desk.dice.chance(12) {
                desk.screens[0].view.section = *desk.dice.pick(&view::Section::ALL);
            }
            let habit = *desk.dice.pick(&habits);
            desk.act(at, habit);
            *seen.lock().unwrap() = desk.did.iter().rev().take(8).rev().cloned().collect();
        }
        std::mem::take(&mut desk.problems)
    }));
    let reached = std::mem::take(&mut desk.reached);
    for s in &desk.screens {
        s.ctx.tex_manager().write().take_delta().clear();
    }
    let found = result.unwrap_or_else(|e| {
        let what = e
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
        BTreeMap::from([(
            format!("panicked: {}", what.unwrap_or_default()),
            did.lock().unwrap().join("; "),
        )])
    });
    (found, reached)
}

/// Seats people from `first` on until the time or the number of them is up.
fn crowd(first: u64, users: u64, steps: usize, time: Duration, threads: usize) {
    let next = std::sync::atomic::AtomicU64::new(first);
    let found = std::sync::Mutex::new(BTreeMap::<String, (u64, u64, String)>::new());
    let reached = std::sync::Mutex::new(BTreeMap::<String, u64>::new());
    let end = Instant::now() + time;
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while Instant::now() < end {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if n >= first.saturating_add(users) {
                        break;
                    }
                    let (problems, got) = sit_down(n, steps);
                    for (what, times) in got {
                        *reached.lock().unwrap().entry(what).or_default() += times;
                    }
                    for (what, how) in problems {
                        found.lock().unwrap().entry(what).or_insert((0, n, how)).0 += 1;
                    }
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let sat = next.into_inner().min(first.saturating_add(users)) - first;
    println!("{sat} fake users, {} kinds of problems", found.len());
    let reached = reached.into_inner().unwrap();
    println!("they reached: {reached:?}");
    // (In a small crowd nobody may happen to.)
    if sat >= 400 {
        for must in [
            "(a text box)",
            "DeleteLibrary",
            "UpdateLibrary",
            "SettingsChanged",
        ] {
            assert!(reached.contains_key(must), "nobody got to {must}");
        }
    }
    let list: Vec<String> = found
        .iter()
        .map(|(what, (n, who, how))| format!("{what}\n    x{n}, first by user {who}: {how}"))
        .collect();
    assert!(
        found.is_empty(),
        "{sat} fake users found:\n{}",
        list.join("\n")
    );
}

/// A tidy desk: the first few items have plain names and nothing is open.
#[cfg(test)]
fn tidy() -> Desk {
    let mut desk = (1..).map(Desk::new).find(|d| d.items.len() > 3).unwrap();
    for (i, item) in desk.items.iter_mut().enumerate() {
        (item.name, item.tags) = (format!("Item {i}"), Vec::new());
    }
    desk.status.busy = false;
    desk.screens[1].size = vec2(1200.0, 800.0);
    desk
}

/// The middle of a control, found by what a screen reader calls it.
fn find(s: &Screen, role: egui::Role, label: &str) -> Pos2 {
    widgets(&s.ctx)
        .into_iter()
        .find(|w| {
            s.name(w.id)
                .is_some_and(|n| n.role == role && n.label == label)
        })
        .unwrap_or_else(|| panic!("no {role:?} {label:?} in {:?}", s.names.values()))
        .rect
        .center()
}

/// The box that holds this text.
fn find_box(s: &Screen, holds: &str) -> Pos2 {
    s.boxes()
        .into_iter()
        .find(|(_, v)| v == holds)
        .unwrap_or_else(|| panic!("no box with {holds:?} in {:?}", s.boxes()))
        .0
        .center()
}

/// Clicks an item in the library window and then the box with its name.
fn start_renaming(desk: &mut Desk, name: &str) {
    settle(desk);
    let tile = find(&desk.screens[1], egui::Role::Button, name);
    desk.click(1, tile, PointerButton::Primary, 1);
    settle(desk);
    let name = find_box(&desk.screens[1], name);
    desk.click(1, name, PointerButton::Primary, 1);
    assert!(desk.screens[1].ctx.text_edit_focused());
}

/// Nobody clicks between two frames; what opened has its place by then.
fn settle(desk: &mut Desk) {
    for _ in 0..4 {
        desk.frame(1, vec![]);
    }
}

#[test]
fn a_name_being_typed_is_kept_when_another_wallpaper_is_clicked() {
    let mut desk = tidy();
    start_renaming(&mut desk, "Item 0");
    desk.press_key(1, Key::A, Modifiers::COMMAND);
    desk.frame(1, vec![Event::Text("Harbour".into())]);
    let other = find(&desk.screens[1], egui::Role::Button, "Item 1");
    desk.click(1, other, PointerButton::Primary, 1);
    settle(&mut desk);
    assert_eq!(desk.items[0].name, "Harbour");
    assert_eq!(desk.items[1].name, "Item 1");
}

#[test]
fn enter_in_a_text_box_only_ends_the_typing() {
    let mut desk = tidy();
    start_renaming(&mut desk, "Item 0");
    desk.frame(1, vec![Event::Text("!".into())]);
    desk.press_key(1, Key::Enter, Modifiers::NONE);
    assert!(desk.problems.is_empty(), "{:?}", desk.problems);
    assert!(desk.items[0].name.contains('!'));
    assert!(!desk.reached.contains_key("ApplyLibrary"));
}

/// Tabs to a control in a window.
fn tab_to(desk: &mut Desk, at: usize, role: egui::Role, label: &str) {
    for _ in 0..80 {
        desk.press_key(at, Key::Tab, Modifiers::NONE);
        let s = &desk.screens[at];
        if desk
            .focus(at)
            .and_then(|id| s.name(id))
            .is_some_and(|n| n.role == role && n.label == label)
        {
            return;
        }
    }
    panic!("Tab never gets to {role:?} {label:?}");
}

#[test]
fn arrows_on_a_slider_move_it_and_stay_there() {
    let mut desk = tidy();
    desk.screens[4].size = vec2(1200.0, 800.0);
    desk.screens[4].ascii.config.columns = 110;
    for _ in 0..4 {
        desk.frame(4, vec![]);
    }
    tab_to(&mut desk, 4, egui::Role::Slider, "Columns");
    for _ in 0..3 {
        desk.press_key(4, Key::ArrowRight, Modifiers::NONE);
    }
    desk.press_key(4, Key::ArrowDown, Modifiers::NONE);
    assert_eq!(desk.screens[4].ascii.config.columns, 112);
    assert!(desk.problems.is_empty(), "{:?}", desk.problems);
}

#[test]
fn arrows_on_a_focused_button_leave_the_chosen_wallpaper_alone() {
    let mut desk = tidy();
    settle(&mut desk);
    let tile = find(&desk.screens[1], egui::Role::Button, "Item 0");
    desk.click(1, tile, PointerButton::Primary, 1);
    settle(&mut desk);
    // Nothing has the focus yet: arrows choose.
    desk.press_key(1, Key::ArrowRight, Modifiers::NONE);
    let chosen = desk.screens[1].library.selected.clone();
    assert_eq!(chosen.as_ref(), Some(&desk.items[1].id));
    tab_to(&mut desk, 1, egui::Role::Button, "Item 0");
    desk.press_key(1, Key::ArrowRight, Modifiers::NONE);
    assert_eq!(desk.screens[1].library.selected, chosen);
    assert!(desk.problems.is_empty(), "{:?}", desk.problems);
}

#[test]
fn live_starting_leaves_the_rows_where_they_are() {
    let mut desk = tidy();
    let settings = desk.screens.iter().position(|s| s.kind == Kind::Settings);
    let settings = settings.unwrap();
    desk.screens[settings].size = vec2(1200.0, 900.0);
    desk.screens[settings].view.section = view::Section::Display;
    desk.settings.display.mode = crate::settings::WallpaperMode::Live;
    let mut row = |live: Option<&str>| {
        desk.status.live = live.map(Into::into);
        for _ in 0..4 {
            desk.frame(settings, vec![]);
        }
        find(
            &desk.screens[settings],
            egui::Role::RadioButton,
            "Spread across",
        )
    };
    let before = row(None);
    assert_eq!(before, row(Some("Playing on 2 monitors at 30 fps.")));
}

#[test]
fn a_few_fake_users_at_every_window() {
    crowd(1, 12, 25, Duration::from_secs(20), 4);
}

/// The long run: `CLAIRLUNE_SWARM_SECONDS`, `_SEED` and `_USERS` change it.
#[test]
#[ignore = "a minute of fake users; run by hand and by the fake users workflow"]
fn a_crowd_at_every_window() {
    let var = |name: &str, or: u64| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(or)
    };
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get() / 2)
        .max(2);
    crowd(
        var("CLAIRLUNE_SWARM_SEED", 1000),
        var("CLAIRLUNE_SWARM_USERS", u64::MAX),
        120,
        Duration::from_secs(var("CLAIRLUNE_SWARM_SECONDS", 45)),
        threads,
    );
}
