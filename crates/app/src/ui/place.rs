//! Where a window opens: where it was, if that is still on a screen, and
//! never bigger than the screen or behind the taskbar.
//!
//! Places are in the desktop's own units: pixels on Windows, points on
//! macOS (where a position in pixels means something else on each screen).

use super::WindowBounds;
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::Window;

/// A screen, or the part of it the taskbar leaves (Windows).
#[derive(Clone, Copy, Debug)]
pub(super) struct Screen {
    pub at: (f64, f64),
    pub size: (f64, f64),
    /// Desktop units in a point of a window's size.
    pub scale: f64,
}

/// What a new window leaves free of its screen, in points: its title bar,
/// and the menu bar on macOS.
const FREE: (f64, f64) = (40.0, if cfg!(windows) { 40.0 } else { 76.0 });

/// The invisible edges Windows puts around a window.
const EDGES: f64 = if cfg!(windows) { 16.0 } else { 0.0 };

/// The screens, the main one first.
pub(super) fn screens(event_loop: &ActiveEventLoop) -> Vec<Screen> {
    let main = event_loop.primary_monitor();
    let others = event_loop
        .available_monitors()
        .filter(|m| Some(m) != main.as_ref());
    main.iter()
        .cloned()
        .chain(others)
        .map(|m| screen(&m))
        .collect()
}

/// The screen most of a window is on.
pub(super) fn screen_of(window: &Window) -> Option<Screen> {
    window.current_monitor().map(|m| screen(&m))
}

fn screen(m: &MonitorHandle) -> Screen {
    let (p, s, scale) = (m.position(), m.size(), m.scale_factor());
    if cfg!(target_os = "macos") {
        let (p, s) = (p.to_logical::<f64>(scale), s.to_logical::<f64>(scale));
        return Screen {
            at: (p.x, p.y),
            size: (s.width, s.height),
            scale: 1.0,
        };
    }
    let (x, y, w, h) =
        work_area(p.x, p.y, s.width, s.height).unwrap_or((p.x, p.y, s.width, s.height));
    Screen {
        at: (f64::from(x), f64::from(y)),
        size: (f64::from(w), f64::from(h)),
        scale,
    }
}

#[cfg(windows)]
fn work_area(x: i32, y: i32, w: u32, h: u32) -> Option<(i32, i32, u32, u32)> {
    clairlune_platform::windows_live::work_area(x, y, w, h)
}

#[cfg(not(windows))]
fn work_area(_: i32, _: i32, _: u32, _: u32) -> Option<(i32, i32, u32, u32)> {
    None
}

/// Where a window was, and the screen that's on, if it still is on one: its
/// top left corner, with enough to take hold of.
fn back(saved: Option<WindowBounds>, screens: &[Screen]) -> Option<(&Screen, (f64, f64))> {
    let (x, y) = saved?.pos?;
    let on = screens.iter().find(|s| {
        x + 120.0 > s.at.0
            && x < s.at.0 + s.size.0 - 80.0
            && y >= s.at.1 - 16.0
            && y < s.at.1 + s.size.1 - 80.0
    })?;
    Some((on, (x, y)))
}

/// The least size (in points) of a window that opens, on the screen it'll be.
pub(super) fn least(
    saved: Option<WindowBounds>,
    min: (f64, f64),
    screens: &[Screen],
) -> (f64, f64) {
    back(saved, screens)
        .map(|(s, _)| s)
        .or(screens.first())
        .map_or(min, |s| least_on(min, s))
}

/// The least size of a window on a screen: `min`, or all there is.
pub(super) fn least_on(min: (f64, f64), screen: &Screen) -> (f64, f64) {
    (
        min.0.min((screen.size.0 / screen.scale - EDGES).max(200.0)),
        min.1
            .min((screen.size.1 / screen.scale - FREE.1).max(200.0)),
    )
}

/// A window's size made to fit a screen, with its title bar.
pub(super) fn fits(size: (f64, f64), least: (f64, f64), screen: &Screen) -> (f64, f64) {
    let one = |size: f64, room: f64, free: f64, least: f64| {
        if size > room {
            (room - free).max(least)
        } else {
            size.max(least)
        }
    };
    (
        one(size.0, screen.size.0 / screen.scale, EDGES, least.0),
        one(size.1, screen.size.1 / screen.scale, FREE.1, least.1),
    )
}

/// What the system puts around a window's inside: its edges and title bar.
pub(super) const FRAME: (f64, f64) = (EDGES, if cfg!(windows) { 39.0 } else { 28.0 });

/// The size (in points) and the place of a window that opens. No place: the
/// system finds one.
pub(super) fn place(
    saved: Option<WindowBounds>,
    default: (f64, f64),
    min: (f64, f64),
    frame: (f64, f64),
    screens: &[Screen],
) -> ((f64, f64), Option<(f64, f64)>) {
    let back = back(saved, screens);
    let want = saved.map_or(default, |b| b.size);
    let Some(screen) = back.map(|(s, _)| s).or(screens.first()) else {
        return ((want.0.max(min.0), want.1.max(min.1)), None);
    };
    let size = if back.is_some() {
        fits(want, min, screen)
    } else {
        let fit = |want: f64, room: f64, free: f64, min: f64| {
            want.min(room / screen.scale - free).max(min)
        };
        (
            fit(want.0, screen.size.0, FREE.0, min.0),
            fit(want.1, screen.size.1, FREE.1, min.1),
        )
    };
    // It opens where all of it shows: the screen it was on may be smaller now,
    // or the one beside it gone.
    let at = back.map(|(s, (x, y))| {
        let (w, h) = ((size.0 + frame.0) * s.scale, (size.1 + frame.1) * s.scale);
        let edge = frame.0 / 2.0 * s.scale;
        let seen: f64 = screens
            .iter()
            .map(|s| {
                let across = (x + w - edge).min(s.at.0 + s.size.0) - (x + edge).max(s.at.0);
                let down = (y + h - edge).min(s.at.1 + s.size.1) - y.max(s.at.1);
                across.max(0.0) * down.max(0.0)
            })
            .sum();
        if seen >= 0.99 * (w - 2.0 * edge) * (h - edge) {
            return (x, y);
        }
        let into = |at: f64, from: f64, room: f64, size: f64| at.min(from + room - size).max(from);
        (into(x, s.at.0, s.size.0, w), into(y, s.at.1, s.size.1, h))
    });
    (size, at)
}

/// Where a window is.
pub(super) fn position(window: &Window) -> Option<(f64, f64)> {
    let p = window.outer_position().ok()?;
    if cfg!(target_os = "macos") {
        let p = p.to_logical::<f64>(window.scale_factor());
        return Some((p.x, p.y));
    }
    Some((f64::from(p.x), f64::from(p.y)))
}

/// A place for the window builder.
pub(super) fn to_winit((x, y): (f64, f64)) -> winit::dpi::Position {
    if cfg!(target_os = "macos") {
        winit::dpi::LogicalPosition::new(x, y).into()
    } else {
        winit::dpi::PhysicalPosition::new(x as i32, y as i32).into()
    }
}

/// macOS brings a new window to the main screen, wherever it was asked for;
/// one that's there already goes where it's put.
pub(super) fn keep_at(window: &Window, at: (f64, f64)) {
    let there = |p: (f64, f64)| (p.0 - at.0).abs() < 1.0 && (p.1 - at.1).abs() < 1.0;
    if cfg!(target_os = "macos") && !position(window).is_some_and(there) {
        window.set_outer_position(to_winit(at));
    }
}

/// Windows puts a new window a little further down and right each time,
/// also where its lower edge ends up behind the taskbar.
pub(super) fn tuck_in(window: &Window) {
    let (Ok(p), s) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    if let Some(area) = work_area(p.x, p.y, s.width, s.height) {
        let to = inside((p.x, p.y), (s.width, s.height), area);
        if to != (p.x, p.y) {
            window.set_outer_position(winit::dpi::PhysicalPosition::new(to.0, to.1));
        }
    }
}

/// The nearest place where all of it shows, or else its top left does.
fn inside(at: (i32, i32), size: (u32, u32), area: (i32, i32, u32, u32)) -> (i32, i32) {
    let one = |at: i32, size: u32, from: i32, room: u32| {
        at.min(from + room as i32 - size as i32).max(from)
    };
    (
        one(at.0, size.0, area.0, area.2),
        one(at.1, size.1, area.1, area.3),
    )
}

/// Whether a window has the size its new scale asks for already: `before` and
/// `was` are its size and scale when it was last drawn. Windows 11 gives a
/// window dropped on a screen of another scale its new size first and tells
/// after, and winit would scale it a second time.
pub(super) fn already_scaled(before: (u32, u32), was: f64, now: (u32, u32), scale: f64) -> bool {
    let close =
        |before: u32, now: u32| (f64::from(before) * scale / was - f64::from(now)).abs() <= 2.0;
    was != scale && close(before.0, now.0) && close(before.1, now.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_scaled_once_on_another_screen() {
        // Dropped on a screen at 125%, and back.
        assert!(already_scaled((984, 680), 1.0, (1230, 850), 1.25));
        assert!(already_scaled((1230, 850), 1.25, (984, 680), 1.0));
        assert!(already_scaled((985, 681), 1.0, (1477, 1022), 1.5));
        // Told first (Windows 10, or the scale changed in Windows' settings):
        // winit does it.
        assert!(!already_scaled((984, 680), 1.0, (984, 680), 1.25));
        assert!(!already_scaled((1230, 850), 1.25, (1230, 850), 1.0));
        assert!(!already_scaled((984, 680), 1.0, (984, 680), 1.0));
    }

    const MIN: (f64, f64) = (940.0, 580.0);

    fn screen(x: f64, y: f64, w: f64, h: f64, scale: f64) -> Screen {
        Screen {
            at: (x, y),
            size: (w, h),
            scale,
        }
    }

    fn was(pos: (f64, f64), size: (f64, f64)) -> Option<WindowBounds> {
        Some(WindowBounds {
            pos: Some(pos),
            size,
        })
    }

    #[test]
    fn a_window_comes_back_to_the_screen_it_was_on_as_big_as_it_was() {
        // A laptop, and a big monitor beside it.
        let two = [
            screen(0.0, 0.0, 1366.0, 728.0, 1.0),
            screen(1366.0, 0.0, 3840.0, 2112.0, 1.5),
        ];
        let b = was((1500.0, 80.0), (2000.0, 1300.0));
        assert_eq!(
            place(b, (1000.0, 720.0), MIN, FRAME, &two),
            ((2000.0, 1300.0), Some((1500.0, 80.0)))
        );
        // The monitor is gone: the system finds a place, and it fits.
        let (size, at) = place(b, (1000.0, 720.0), MIN, FRAME, &two[..1]);
        assert_eq!(at, None);
        assert!(size.0 <= 1326.0 && size.1 <= 688.0, "{size:?}");
        // Filling the screen it is on, it stays that big each time.
        let b = was((0.0, 0.0), (1366.0, 700.0));
        assert_eq!(
            place(b, (1000.0, 720.0), MIN, FRAME, &two).0,
            (1366.0, 700.0)
        );
    }

    #[test]
    fn a_window_opens_where_all_of_it_shows() {
        // Stretched past the edge of a small screen.
        let small = [screen(0.0, 0.0, 1024.0, 720.0, 1.0)];
        let b = was((40.0, 40.0), (1074.0, 720.0));
        assert_eq!(
            place(b, (1000.0, 720.0), MIN, FRAME, &small),
            ((1024.0 - EDGES, 720.0), Some((0.0, 0.0)))
        );
        // Small enough, but the screen was bigger when it was left there.
        const BARE: (f64, f64) = (0.0, 0.0);
        let b = was((460.0, 94.0), (1000.0, 700.0));
        assert_eq!(
            place(b, (1000.0, 720.0), MIN, BARE, &small),
            ((1000.0, 700.0), Some((24.0, 20.0)))
        );
        // Over two screens all of it shows; and not once one of them is gone.
        let two = [
            screen(0.0, 0.0, 1920.0, 1040.0, 1.0),
            screen(1920.0, 0.0, 1920.0, 1040.0, 1.0),
        ];
        let b = was((1400.0, 94.0), (1000.0, 700.0));
        let on = |screens| place(b, (1000.0, 720.0), MIN, BARE, screens).1;
        assert_eq!(on(&two), Some((1400.0, 94.0)));
        assert_eq!(on(&two[..1]), Some((920.0, 94.0)));
        // The scale counts, on the monitor beside it.
        let beside = [screen(1000.0, 0.0, 2000.0, 1500.0, 1.5)];
        let b = was((1200.0, 100.0), (1000.0, 1100.0));
        let (size, at) = place(b, (1000.0, 720.0), MIN, FRAME, &beside);
        assert_eq!(size, (1000.0, 1000.0 - FREE.1));
        assert_eq!(at.unwrap().0, 1200.0);
        assert!(at.unwrap().1 + (size.1 + FRAME.1) * 1.5 <= 1500.1);
    }

    #[test]
    fn a_new_window_fits_the_main_screen() {
        let small = [screen(0.0, 0.0, 1024.0, 720.0, 1.0)];
        let ((w, h), at) = place(None, (1000.0, 720.0), MIN, FRAME, &small);
        assert_eq!(at, None);
        assert!(w <= 1000.0 && h <= 700.0, "{w} {h}");
        assert_eq!(
            place(None, (1000.0, 720.0), MIN, FRAME, &[]).0,
            (1000.0, 720.0)
        );
    }

    #[test]
    fn a_window_is_as_small_as_a_tiny_screen() {
        // 1024x768 at 125%, less the taskbar.
        let tiny = [screen(0.0, 0.0, 1024.0, 708.0, 1.25)];
        let all = (819.2 - EDGES, 566.4 - FREE.1);
        let least = least(None, MIN, &tiny);
        assert_eq!(least, all);
        assert_eq!(
            place(None, (1000.0, 720.0), least, FRAME, &tiny),
            (all, None)
        );
        let b = was((20.0, 20.0), (1000.0, 720.0));
        let (size, at) = place(b, (1000.0, 720.0), least, FRAME, &tiny);
        let (x, y) = at.unwrap();
        assert_eq!(size, all);
        assert!(x.abs() < 0.1 && y >= 0.0, "{x} {y}");
        assert!(y + (size.1 + FRAME.1) * 1.25 <= 708.1, "{y}");
        // Dropped on it, or the scale was changed while it was open.
        assert_eq!(fits((984.0, 640.0), least, &tiny[0]), all);
        // Where there is room it's never smaller than its least size.
        let big = screen(0.0, 0.0, 1920.0, 1040.0, 1.0);
        assert_eq!(least_on(MIN, &big), MIN);
        assert_eq!(fits((1920.0, 1040.0), MIN, &big), (1920.0, 1040.0));
        assert_eq!(fits((700.0, 500.0), MIN, &big), MIN);
    }

    #[test]
    fn a_window_is_moved_out_from_behind_the_taskbar() {
        let area = (0, 0, 1024, 720);
        assert_eq!(inside((78, 78), (984, 692), area), (40, 28));
        assert_eq!(inside((20, 10), (900, 600), area), (20, 10));
        // Too big for it: the title bar shows.
        assert_eq!(inside((78, 78), (984, 900), area), (40, 0));
        // A screen on the left of the main one.
        assert_eq!(
            inside((-100, 900), (900, 600), (-1920, 0, 1920, 1040)),
            (-900, 440)
        );
    }
}
