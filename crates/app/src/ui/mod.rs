//! UI windows on the app's single event loop. A window
//! and everything it needs (egui context, GPU device, surface) are created
//! when it opens and dropped when it closes, so nothing of the UI is held
//! while the app sits in the tray.

pub mod archive_view;
pub mod ascii_view;
pub mod glass;
pub mod library_view;
mod place;
pub mod style;
#[cfg(test)]
mod swarm;
pub mod timeline_view;
pub mod view;

use crate::library::Item;
use crate::settings::Settings;
use clairlune_scene::{APP_NAME, Theme};
use egui::ViewportId;
use egui_winit::accesskit_winit;
use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use view::{Status, UiAction, ViewState};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

/// Which window this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Settings,
    Library,
    Timeline,
    Archive,
    Ascii,
}

/// A window's place (see [`place`]) and its size inside, in points.
#[derive(Clone, Copy, Debug)]
pub struct WindowBounds {
    pub pos: Option<(f64, f64)>,
    pub size: (f64, f64),
}

/// What the windows show, borrowed from the app for one frame.
pub struct Model<'a> {
    pub settings: &'a mut Settings,
    pub status: &'a Status,
    pub library: &'a [Item],
    pub library_dir: &'a Path,
    /// Where the timeline uses each library item ("Monday 07:00").
    pub uses: &'a std::collections::BTreeMap<String, Vec<String>>,
    /// The daily timeline, edited in place by the Timeline window.
    pub timeline: &'a mut crate::timeline::Timeline,
    /// The archive's entries (oldest first), its folder, and the entry on
    /// screen.
    pub archive: &'a [crate::archive::Entry],
    pub archive_dir: &'a Path,
    pub current_entry: Option<&'a str>,
}

/// Library thumbnails as textures, each loaded once per window.
#[derive(Default)]
pub struct Thumbs(std::collections::HashMap<String, Option<egui::TextureHandle>>);

impl Thumbs {
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        library_dir: &Path,
        id: &str,
    ) -> Option<&egui::TextureHandle> {
        self.0
            .entry(id.to_string())
            .or_insert_with(|| {
                let bytes = std::fs::read(library_dir.join(id).join("thumb.png")).ok()?;
                let (size, rgba) = decode_png_rgba(&bytes)?;
                let img = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                Some(ctx.load_texture(id, img, egui::TextureOptions::LINEAR))
            })
            .as_ref()
    }
}

pub struct UiWindow {
    kind: Kind,
    library: library_view::LibraryState,
    timeline: timeline_view::TimelineState,
    archive: archive_view::ArchiveState,
    ascii: ascii_view::AsciiState,
    window: Arc<Window>,
    /// Its size and scale when it was last drawn.
    drawn: (winit::dpi::PhysicalSize<u32>, f64),
    /// How much bigger or smaller everything was made with the keys.
    zoom: f32,
    /// The least size it was given.
    least: Cell<(f64, f64)>,
    /// Maximized while the screens changed: `fit_screen` when it no longer is.
    unfit: bool,
    /// Where the pointer last was in it.
    pointer: Option<winit::dpi::PhysicalPosition<f64>>,
    state: egui_winit::State,
    painter: egui_wgpu::winit::Painter,
    view: ViewState,
    theme: Theme,
    /// Save the next frame to this PNG (UI review screenshots).
    pub screenshot_to: Option<std::path::PathBuf>,
    /// When egui wants its next frame (an animation running), if not now.
    repaint_at: Option<Instant>,
    /// Hidden behind other windows or on another Space.
    occluded: bool,
    /// Pictures and letters the painter had no surface to put up or take
    /// down for (the window was hidden): they go with the next frame, or
    /// they'd be missing from then on, or never given back.
    textures: egui::TexturesDelta,
    /// What the fake user does next, a frame at a time.
    #[cfg(feature = "fake-users")]
    fake: std::collections::VecDeque<Vec<egui::Event>>,
}

/// The graphics API the system is built around.
fn native_backends() -> wgpu::Backends {
    if cfg!(windows) {
        wgpu::Backends::DX12
    } else if cfg!(target_os = "macos") {
        wgpu::Backends::METAL
    } else {
        wgpu::Backends::VULKAN | wgpu::Backends::GL
    }
}

/// The PCI ids of the GPU driving the primary monitor (Windows).
fn display_gpu() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        let host = clairlune_platform::detect().ok()?;
        let monitors = host.monitors().ok()?;
        let primary: Vec<_> = monitors.into_iter().filter(|m| m.primary).collect();
        clairlune_platform::windows_live::display_adapters(&primary)
            .into_iter()
            .flatten()
            .next()
            .map(|a| (a.vendor, a.device))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The smallest inner size at which every page of a window still fits without
/// anything cut off (the sidebar, a row's label and its controls).
fn least_size(kind: Kind) -> (f64, f64) {
    match kind {
        Kind::Settings => (f64::from(view::SETTINGS_MIN_WIDTH), 640.0),
        Kind::Library | Kind::Archive => (820.0, 540.0),
        Kind::Timeline => (980.0, 560.0),
        Kind::Ascii => (940.0, 580.0),
    }
}

/// A window's egui context, as every window has it.
fn context(theme: Theme) -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(style::fonts());
    style::apply(&ctx, theme);
    // `zoom_keys` does it, knowing how much room there is.
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        // A button held for long still counts when it's let go, as everywhere
        // else. egui goes by the frames, so a slow one lost quick clicks too.
        o.input_options.max_click_duration = f64::INFINITY;
    });
    ctx
}

/// Zooms a window this big (in points before any zoom) as asked for, but never
/// past what its controls fit in, which it returns. That's less than 1 where
/// a screen is too small for the window's least size.
fn zoom_to_fit(ctx: &egui::Context, kind: Kind, size: egui::Vec2, zoom: f32) -> f32 {
    let (w, h) = least_size(kind);
    let room = (size.x / w as f32).min(size.y / h as f32);
    // (A window at its least size may be rounded down.)
    let room = if room > 0.99 { room.max(1.0) } else { room };
    let to = zoom.min(room).max(0.3);
    if ctx.zoom_factor() != to {
        ctx.options_mut(|o| o.zoom_factor = to);
    }
    room
}

/// Cmd/Ctrl with +, - and 0 make everything bigger, smaller, and as it was.
fn zoom_keys(ctx: &egui::Context, zoom: &mut f32, room: f32) {
    use egui::gui_zoom::kb_shortcuts::{ZOOM_IN, ZOOM_IN_SECONDARY, ZOOM_OUT, ZOOM_RESET};
    let now = zoom.min(room);
    let step = |by: f32| ((now + by) * 10.0).round() / 10.0;
    let to = ctx.input_mut(|i| {
        if i.consume_shortcut(&ZOOM_RESET) {
            1.0
        } else if i.consume_shortcut(&ZOOM_IN) || i.consume_shortcut(&ZOOM_IN_SECONDARY) {
            if now < room {
                step(0.1).min(room)
            } else {
                *zoom
            }
        } else if i.consume_shortcut(&ZOOM_OUT) {
            step(-0.1).max(0.5)
        } else {
            *zoom
        }
    });
    if to != *zoom {
        *zoom = to;
        ctx.request_repaint();
    }
}

/// How long a window that's to be in front is seen to, and how often.
const FRONT_WITHIN: Duration = Duration::from_secs(2);
const FRONT_EVERY: Duration = Duration::from_millis(50);

thread_local! {
    /// The window last brought forward, if the app wasn't in front then: which,
    /// when, and when to look at it again.
    static WANTED: Cell<Option<(WindowId, Instant, Instant)>> = const { Cell::new(None) };
}

/// Brings a window to the front. macOS brings the app there a moment later,
/// and then gives the keyboard to the window of ours it likes best, with
/// several screens often another one: see [`UiWindow::front_due`].
fn come_forward(window: &Window) {
    let now = Instant::now();
    let wanted = !clairlune_platform::is_active();
    WANTED.set(wanted.then(|| (window.id(), now, now + FRONT_EVERY)));
    window.focus_window();
}

/// What a window event means for the app.
pub enum Outcome {
    Nothing,
    Close,
}

impl UiWindow {
    pub fn open<T: From<accesskit_winit::Event> + Send + 'static>(
        event_loop: &ActiveEventLoop,
        kind: Kind,
        theme: Theme,
        section: view::Section,
        saved: Option<WindowBounds>,
        proxy: EventLoopProxy<T>,
    ) -> Result<UiWindow, String> {
        let min = least_size(kind);
        let (title, default_w, default_h): (String, f64, f64) = match kind {
            Kind::Settings => (settings_title(section), min.0.max(1000.0), 720.0),
            Kind::Library => (format!("{APP_NAME} Library"), 980.0, 660.0),
            Kind::Archive => (format!("{APP_NAME} Archive"), 980.0, 660.0),
            Kind::Timeline => (format!("{APP_NAME} Timeline"), 1280.0, 720.0),
            Kind::Ascii => (format!("{APP_NAME} Image to ASCII"), 1220.0, 760.0),
        };
        let screens = place::screens(event_loop);
        let min = place::least(saved, min, &screens);
        // (Settings draws its own.)
        let frame = match kind {
            Kind::Settings => (0.0, 0.0),
            _ => place::FRAME,
        };
        let ((w, h), at) = place::place(saved, (default_w, default_h), min, frame, &screens);
        let mut attrs = Window::default_attributes()
            .with_title(title)
            .with_inner_size(winit::dpi::LogicalSize::new(w, h))
            .with_min_inner_size(winit::dpi::LogicalSize::new(min.0, min.1))
            // In the title bar and the taskbar button.
            .with_window_icon(
                winit::window::Icon::from_rgba(crate::icon::app_icon_rgba(32), 32, 32).ok(),
            )
            .with_theme(Some(match theme {
                Theme::Light => winit::window::Theme::Light,
                Theme::Dark => winit::window::Theme::Dark,
            }))
            .with_visible(false);
        if let Some(at) = at {
            attrs = attrs.with_position(place::to_winit(at));
        }
        if kind == Kind::Settings {
            attrs = attrs.with_enabled_buttons(winit::window::WindowButtons::CLOSE);
            attrs = glass_frame(attrs);
        }
        let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
        match at {
            None => place::tuck_in(&window),
            Some(at) => place::keep_at(&window, at),
        }
        let ctx = context(theme);
        let mut config = egui_wgpu::WgpuConfiguration::default();
        if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
            // Only the system's own graphics API: probing every API on every
            // GPU loads each driver into the process (~370 MB that closing
            // the window never gave back).
            setup.instance_descriptor.backends = native_backends();
            // The GPU the monitors are plugged into, which live playback
            // already uses, so no second driver loads; else a low-power one.
            setup.power_preference = wgpu::PowerPreference::LowPower;
            if let Some((vendor, device)) = display_gpu() {
                setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
                    adapters
                        .iter()
                        .find(|a| {
                            let i = a.get_info();
                            i.vendor == vendor
                                && i.device == device
                                && surface.is_none_or(|s| a.is_surface_supported(s))
                        })
                        .or_else(|| adapters.first())
                        .cloned()
                        .ok_or_else(|| "no graphics adapter".to_string())
                }));
            }
            setup.device_descriptor = Arc::new(|adapter| wgpu::DeviceDescriptor {
                label: Some("clairlune-ui"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            });
        }
        let mut painter = pollster::block_on(egui_wgpu::winit::Painter::new(
            ctx.clone(),
            config,
            false,
            egui_wgpu::RendererOptions::default(),
        ));
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone())))
            .map_err(|e| e.to_string())?;
        let mut state = egui_winit::State::new(
            ctx,
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            painter.max_texture_side(),
        );
        // For screen readers. (Before the window shows, or Windows won't have it.)
        state.init_accesskit(event_loop, &window, proxy);
        window.set_visible(true);
        if let Some(at) = at {
            place::keep_at(&window, at);
        }
        come_forward(&window);
        Ok(UiWindow {
            kind,
            library: library_view::LibraryState::default(),
            timeline: timeline_view::TimelineState::default(),
            archive: archive_view::ArchiveState::default(),
            ascii: ascii_view::AsciiState::default(),
            drawn: (window.inner_size(), window.scale_factor()),
            zoom: 1.0,
            least: Cell::new(min),
            unfit: false,
            pointer: None,
            window,
            state,
            painter,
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
            theme,
            screenshot_to: None,
            repaint_at: None,
            occluded: false,
            textures: Default::default(),
            #[cfg(feature = "fake-users")]
            fake: Default::default(),
        })
    }

    #[cfg(feature = "fake-users")]
    pub fn fake_input(&mut self, frames: Vec<Vec<egui::Event>>) {
        // (A minimized window isn't painted: they don't pile up.)
        if self.fake.len() < 20 {
            self.fake.extend(frames);
        }
        self.window.request_redraw();
    }

    #[cfg(feature = "fake-users")]
    pub fn fake_context(&self) -> &egui::Context {
        self.state.egui_ctx()
    }

    #[cfg(feature = "fake-users")]
    pub fn fake_size(&self) -> egui::Vec2 {
        self.state.egui_ctx().content_rect().size()
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn theme(&self) -> Theme {
        self.theme
    }

    /// Selects a library item in the Library window.
    pub fn select_item(&mut self, item: &Item) {
        self.library.select(item);
        self.window.request_redraw();
    }

    /// Selects an entry in the Archive window.
    pub fn select_entry(&mut self, name: &str) {
        self.archive.select(name);
        self.window.request_redraw();
    }

    /// Selects a slot in the Timeline window.
    pub fn select_slot(&mut self, day: usize, index: usize) {
        self.timeline.select(day, index);
        self.window.request_redraw();
    }

    /// Loads a decoded image into the Image to ASCII studio window.
    pub fn set_ascii_image(&mut self, name: String, image: clairlune_render::img2ascii::RgbaImage) {
        self.ascii.set_image(name, image);
        self.window.request_redraw();
    }

    /// Restyles for a theme change while open.
    pub fn set_theme(&mut self, theme: Theme) {
        if theme != self.theme {
            self.theme = theme;
            self.ascii.on_theme_changed();
            style::apply(self.state.egui_ctx(), theme);
            self.window.request_redraw();
        }
    }

    /// Shows the current wallpaper's thumbnail (RGBA).
    pub fn set_thumb(&mut self, size: [usize; 2], rgba: &[u8]) {
        let img = egui::ColorImage::from_rgba_unmultiplied(size, rgba);
        self.view.thumb = Some(self.state.egui_ctx().load_texture(
            "current-wallpaper",
            img,
            egui::TextureOptions::LINEAR,
        ));
        self.window.request_redraw();
    }

    /// Lays the glass over this image of the wallpaper on screen (RGBA).
    pub fn set_backdrop(&mut self, size: [usize; 2], rgba: &[u8]) {
        self.view.backdrop = glass::Backdrop::new(self.state.egui_ctx(), size, rgba);
        self.window.request_redraw();
    }

    /// Where Content's landscape tiles are drawn to.
    pub fn set_land_dir(&mut self, dir: std::path::PathBuf) {
        self.view.lands.dir = Some(dir);
        self.view.lands.refresh();
        self.window.request_redraw();
    }

    /// More landscape tiles have been drawn: show them.
    pub fn refresh_lands(&mut self) {
        self.view.lands.refresh();
        self.window.request_redraw();
    }

    pub fn set_section(&mut self, section: view::Section) {
        self.view.section = section;
        self.window.set_title(&settings_title(section));
        self.window.request_redraw();
    }

    /// Asks for the frame egui wanted by now; returns when the next one is
    /// due, for the event loop to wake then.
    pub fn redraw_due(&mut self, now: Instant) -> Option<Instant> {
        if self.occluded && self.screenshot_to.is_none() {
            return None;
        }
        match self.repaint_at {
            Some(at) if at <= now => {
                self.repaint_at = None;
                self.window.request_redraw();
                None
            }
            later => later,
        }
    }

    /// The window itself (a dialog's parent).
    pub fn window(&self) -> &winit::window::Window {
        &self.window
    }

    /// Brings the window forward (restoring it when minimized).
    pub fn focus(&self) {
        self.window.set_minimized(false);
        come_forward(&self.window);
    }

    /// Sees to it that the window last brought forward gets there (see
    /// [`come_forward`]). Returns when to look again.
    pub fn front_due(&self, now: Instant) -> Option<Instant> {
        let (id, asked, look) = WANTED.get()?;
        if id != self.id() {
            return None;
        }
        if now < look {
            return Some(look);
        }
        let active = clairlune_platform::is_active();
        if (active && self.window.has_focus()) || now > asked + FRONT_WITHIN {
            WANTED.set(None);
            return None;
        }
        if active {
            self.window.focus_window();
        }
        let look = now + FRONT_EVERY;
        WANTED.set(Some((id, asked, look)));
        Some(look)
    }

    /// Moves the window along with the mouse that pressed its top edge at
    /// `from` and let go at `to` if it did already (points, `scale` pixels
    /// each). A busy app gets to the press late, and a drag only starts from
    /// where the mouse is by then: what it went before, the window goes first.
    #[cfg(not(feature = "fake-users"))]
    fn drag(&self, scale: f32, from: egui::Pos2, to: Option<egui::Pos2>) {
        let (at, held) = clairlune_platform::mouse().unzip();
        if !self.window.is_maximized() {
            let gone = match (to, at, self.window.inner_position()) {
                (Some(to), ..) => (to - from) * scale,
                (None, Some((x, y)), Ok(corner)) => {
                    egui::vec2((x - corner.x) as f32, (y - corner.y) as f32)
                        - from.to_vec2() * scale
                }
                _ => egui::Vec2::ZERO,
            };
            let (x, y) = (gone.x.round() as i32, gone.y.round() as i32);
            if (x, y) != (0, 0)
                && let Ok(was) = self.window.outer_position()
            {
                let to = winit::dpi::PhysicalPosition::new(was.x + x, was.y + y);
                self.window.set_outer_position(to);
            }
        }
        if to.is_none() && held != Some(false) {
            let _ = self.window.drag_window();
        }
    }

    /// Lets it be as small as a screen that's smaller than its least size.
    fn least_here(&self) -> Option<((f64, f64), place::Screen)> {
        let screen = place::screen_of(&self.window)?;
        let least = place::least_on(least_size(self.kind), &screen);
        // (Only when it's another one: this sets the window's size too, and it
        // may be in the middle of being dragged.)
        if self.least.replace(least) != least {
            let to = winit::dpi::LogicalSize::new(least.0, least.1);
            self.window.set_min_inner_size(Some(to));
        }
        Some((least, screen))
    }

    /// The screens changed: it's never bigger than the one it's on. (Later,
    /// if it's maximized or minimized: this would restore it.)
    pub fn fit_screen(&mut self) {
        self.unfit = self.window.is_minimized() == Some(true) || self.window.is_maximized();
        if self.unfit {
            return;
        }
        let Some((least, screen)) = self.least_here() else {
            return;
        };
        let now = self.window.inner_size();
        let now = now.to_logical::<f64>(self.window.scale_factor());
        let (w, h) = place::fits((now.width, now.height), least, &screen);
        if w < now.width || h < now.height {
            let to = winit::dpi::LogicalSize::new(w, h);
            let _ = self.window.request_inner_size(to);
            place::tuck_in(&self.window);
        }
    }

    /// Its place and size, unless minimized or maximized.
    pub fn bounds(&self) -> Option<WindowBounds> {
        if self.window.is_minimized() == Some(true) || self.window.is_maximized() {
            return None;
        }
        let logical = self
            .window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor());
        if logical.width < 100.0 || logical.height < 100.0 {
            return None;
        }
        Some(WindowBounds {
            pos: place::position(&self.window),
            size: (logical.width, logical.height),
        })
    }

    /// The page's own state (UI test: a monitor picked, details shown,
    /// scrolled down).
    pub fn page_state(&mut self) -> &mut view::PageState {
        self.window.request_redraw();
        &mut self.view.page
    }

    pub fn section(&self) -> view::Section {
        self.view.section
    }

    pub fn open_groups(&self) -> view::OpenGroups {
        self.view.page.open_groups
    }

    pub fn clear_thumb(&mut self) {
        self.view.thumb = None;
        self.window.request_redraw();
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// A screen reader (or another assistive tool) started or stopped
    /// reading the window, or acts for the user.
    pub fn on_accessibility(&mut self, event: accesskit_winit::WindowEvent) {
        use accesskit_winit::WindowEvent;
        match event {
            WindowEvent::InitialTreeRequested => self.state.egui_ctx().enable_accesskit(),
            WindowEvent::ActionRequested(request) => {
                self.state.on_accesskit_action_request(request);
            }
            WindowEvent::AccessibilityDeactivated => self.state.egui_ctx().disable_accesskit(),
        }
        self.window.request_redraw();
    }

    /// Handles one window event; paints on redraw and collects the user's actions.
    pub fn on_event(
        &mut self,
        event: &WindowEvent,
        model: &mut Model,
        actions: &mut Vec<UiAction>,
    ) -> Outcome {
        match event {
            WindowEvent::CloseRequested => return Outcome::Close,
            WindowEvent::HoveredFile(_) if self.kind == Kind::Ascii => {
                self.ascii.hovering_file = true;
                self.window.request_redraw();
                return Outcome::Nothing;
            }
            WindowEvent::HoveredFileCancelled if self.kind == Kind::Ascii => {
                self.ascii.hovering_file = false;
                self.window.request_redraw();
                return Outcome::Nothing;
            }
            WindowEvent::DroppedFile(path) if self.kind == Kind::Ascii => {
                self.ascii.hovering_file = false;
                actions.push(UiAction::LoadAsciiFile(path.clone()));
                self.window.request_redraw();
                return Outcome::Nothing;
            }
            WindowEvent::Occluded(occluded) => {
                self.occluded = *occluded;
                if !occluded && self.repaint_at.is_some() {
                    self.repaint_at = None;
                    self.window.request_redraw();
                }
                return Outcome::Nothing;
            }
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) = (
                    std::num::NonZeroU32::new(size.width),
                    std::num::NonZeroU32::new(size.height),
                ) {
                    self.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
                if self.unfit {
                    self.fit_screen();
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.pointer = Some(*position),
            // Back where it left (a dialog over it closed): winit says it's in,
            // but not where on Windows, and egui drops a click from nowhere.
            WindowEvent::CursorEntered { device_id } if cfg!(windows) => {
                if let Some(position) = self.pointer {
                    let back = WindowEvent::CursorMoved {
                        device_id: *device_id,
                        position,
                    };
                    let _ = self.state.on_window_event(&self.window, &back);
                }
            }
            WindowEvent::ScaleFactorChanged {
                scale_factor,
                inner_size_writer,
            } => {
                let (now, (before, was)) = (self.window.inner_size(), self.drawn);
                let done = place::already_scaled(before.into(), was, now.into(), *scale_factor);
                let points = now.to_logical::<f64>(if done { *scale_factor } else { was });
                if self.window.is_maximized() {
                    self.unfit = true;
                } else if let Some((least, screen)) = self.least_here() {
                    let (w, h) = place::fits((points.width, points.height), least, &screen);
                    if done || w < points.width || h < points.height {
                        let to = winit::dpi::LogicalSize::new(w, h).to_physical(*scale_factor);
                        let _ = inner_size_writer.clone().request_inner_size(to);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                return if self.paint(model, actions) {
                    Outcome::Close
                } else {
                    Outcome::Nothing
                };
            }
            _ => {}
        }
        let resp = self.state.on_window_event(&self.window, event);
        if resp.repaint {
            self.window.request_redraw();
        }
        Outcome::Nothing
    }

    /// Paints a frame; true when the window's own close button was pressed.
    fn paint(&mut self, model: &mut Model, actions: &mut Vec<UiAction>) -> bool {
        let ctx = self.state.egui_ctx().clone();
        self.drawn = (self.window.inner_size(), self.window.scale_factor());
        let size = self.drawn.0.to_logical::<f32>(self.drawn.1);
        let size = egui::vec2(size.width, size.height);
        let room = zoom_to_fit(&ctx, self.kind, size, self.zoom);
        #[allow(unused_mut)]
        let mut input = self.state.take_egui_input(&self.window);
        #[cfg(feature = "fake-users")]
        if let Some(events) = self.fake.pop_front() {
            input.focused = true;
            input.events.extend(events);
            if !self.fake.is_empty() {
                self.window.request_redraw();
            }
        }
        let zoom = &mut self.zoom;
        let shown = self.view.section;
        let theme = self.theme;
        let kind = self.kind;
        let view = &mut self.view;
        let library = &mut self.library;
        let timeline = &mut self.timeline;
        let archive = &mut self.archive;
        let ascii = &mut self.ascii;
        let mut full = ctx.run_ui(input, |ui| {
            zoom_keys(ui.ctx(), zoom, room);
            match kind {
                Kind::Settings => {
                    view::show(ui, theme, view, model.settings, model.status, actions);
                }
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
        });
        // What the window's own frame asked for (Windows), or Cmd/Ctrl+W.
        let mut close = !ctx.text_edit_focused()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::W));
        match self.view.chrome.take() {
            // (Those two wait for a real mouse button to be let go.)
            #[cfg(feature = "fake-users")]
            Some(view::Chrome::Drag { .. } | view::Chrome::Resize(_)) => {}
            #[cfg(not(feature = "fake-users"))]
            Some(view::Chrome::Drag { from, to }) => {
                self.drag(ctx.pixels_per_point(), from, to);
            }
            #[cfg(not(feature = "fake-users"))]
            Some(view::Chrome::Resize(d)) => {
                let _ = self.window.drag_resize_window(d);
            }
            Some(view::Chrome::Minimize) => self.window.set_minimized(true),
            Some(view::Chrome::Close) => close = true,
            None => {}
        }
        if kind == Kind::Settings && self.view.section != shown {
            // The title names the page (macOS HIG; harmless elsewhere).
            self.window.set_title(&settings_title(self.view.section));
        }
        self.state
            .handle_platform_output(&self.window, std::mem::take(&mut full.platform_output));
        let prims = ctx.tessellate(std::mem::take(&mut full.shapes), full.pixels_per_point);
        let mut capture = Vec::new();
        if let Some(path) = self.screenshot_to.take() {
            capture.push(egui::ScreenshotCallback::new(move |img| {
                if let Err(e) = save_png(&path, &img) {
                    tracing::warn!(target: "clairlune", error = %e, "screenshot");
                }
            }));
        }
        let bg = style::colors(theme).bg;
        let clear = [
            f32::from(bg.0) / 255.0,
            f32::from(bg.1) / 255.0,
            f32::from(bg.2) / 255.0,
            1.0,
        ];
        self.textures
            .append(std::mem::take(&mut full.textures_delta));
        self.painter.paint_and_update_textures(
            ViewportId::ROOT,
            full.pixels_per_point,
            clear,
            &prims,
            &mut self.textures,
            capture,
            &self.window,
        );
        // A frame now, or one later (embers, a drifting name): the event
        // loop wakes for it (`redraw_due`), or animations would only move
        // while the pointer does.
        let delay = full
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        self.repaint_at = None;
        match delay {
            Some(d) if d.is_zero() => {
                if self.occluded && self.screenshot_to.is_none() {
                    self.repaint_at = Some(Instant::now() + Duration::from_millis(250));
                } else {
                    self.window.request_redraw();
                }
            }
            Some(d) if d < Duration::from_secs(3600) => {
                self.repaint_at = Some(Instant::now() + d);
            }
            _ => {}
        }
        close
    }
}

fn settings_title(section: view::Section) -> String {
    format!("{APP_NAME} Settings: {}", section.name())
}

/// Settings' window as glass: on Windows without the system's frame (the
/// view draws its own buttons), keeping the shadow and the rounded corners;
/// on macOS the title bar turns see-through over the glass, its buttons
/// staying where they are.
fn glass_frame(attrs: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    #[cfg(windows)]
    {
        use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
        attrs
            .with_decorations(false)
            .with_undecorated_shadow(true)
            .with_corner_preference(CornerPreference::Round)
    }
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::WindowAttributesExtMacOS;
        attrs
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        attrs
    }
}

impl Drop for UiWindow {
    fn drop(&mut self) {
        self.textures.clear();
        self.painter.destroy();
    }
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) -> std::io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(std::io::Error::other)?;
    w.write_image_data(img.as_raw())
        .map_err(std::io::Error::other)?;
    w.finish().map_err(std::io::Error::other)
}

/// Decodes a PNG (indexed or not) to RGBA for a texture.
pub fn decode_png_rgba(bytes: &[u8]) -> Option<([usize; 2], Vec<u8>)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(([info.width as usize, info.height as usize], rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_held_for_long_is_still_clicked() {
        let ctx = context(Theme::Dark);
        let mut at = egui::Pos2::ZERO;
        let mut clicked = false;
        let mut frame = |time: f64, down: Option<bool>| {
            let mut events = vec![egui::Event::PointerMoved(at)];
            events.extend(down.map(|pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }));
            let input = egui::RawInput {
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let button = ui.button("Save");
                at = button.rect.center();
                clicked |= button.clicked();
            });
            out.textures_delta.clear();
        };
        frame(0.0, None);
        frame(0.1, None);
        frame(0.2, Some(true));
        frame(3.0, Some(false));
        assert!(clicked);
    }
}
