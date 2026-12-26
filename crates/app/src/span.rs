//! One scene spread across every monitor: where each monitor sits, which
//! one the scene centres on, and the part of the scene each shows.
//!
//! Monitors are placed in the system's display arrangement, in its own
//! units (points on macOS, pixels on Windows), and moved where Settings has
//! put them. The scene is drawn at the lowest density among the monitors
//! (physical pixels per unit): a 1x monitor shows its part pixel for pixel,
//! a Retina one beside it shows its part pixel-doubled, and the picture
//! lines up across them. A gap left between two monitors stays in the scene,
//! as the frames between real screens do.

use crate::settings::DisplaySettings;
use clairlune_platform::Monitor;
use clairlune_render::PixelRect;

/// A monitor where it sits for the spread, in arrangement units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// Physical pixels per unit (2 on a Retina screen).
    pub scale: u32,
    /// The scene centres on it.
    pub main: bool,
}

impl Placed {
    fn right(&self) -> i32 {
        self.x + self.w as i32
    }

    fn bottom(&self) -> i32 {
        self.y + self.h as i32
    }
}

/// The monitors placed: where Settings has put them, else where the system
/// does. The main one is Settings' pick while it's connected, else the
/// system's main monitor.
pub fn arrange(monitors: &[Monitor], display: &DisplaySettings) -> Vec<Placed> {
    let chosen = display
        .span_main
        .as_deref()
        .filter(|id| monitors.iter().any(|m| m.id == *id));
    let mut placed: Vec<Placed> = monitors
        .iter()
        .map(|m| {
            let (w, h) = m.arranged_size();
            let [x, y] = display
                .monitors
                .iter()
                .find(|s| s.id == m.id)
                .and_then(|s| s.span_at)
                .unwrap_or([m.x, m.y])
                // (Typed into the file, it can be any number.)
                .map(|at| at.clamp(-FAR, FAR));
            Placed {
                id: m.id.clone(),
                x,
                y,
                w,
                h,
                scale: m.scale.max(1),
                main: match chosen {
                    Some(id) => m.id == id,
                    None => m.primary,
                },
            }
        })
        .collect();
    if !placed.iter().any(|p| p.main)
        && let Some(first) = placed.first_mut()
    {
        first.main = true;
    }
    let main = placed.iter().position(|p| p.main).unwrap_or(0);
    close_up(&mut placed, main);
    placed
}

/// No desk is this wide.
const FAR: i32 = 1_000_000;

/// Brings monitors left far from the others back to within half a monitor of
/// them (`stays` is the one that isn't moved). The scene is as big as all of
/// them with the gaps between, so one dropped a long way off would make it
/// too big to draw.
pub fn close_up(placed: &mut [Placed], stays: usize) {
    let Some(first) = placed.get(stays) else {
        return;
    };
    let most = (first.w.max(first.h) / 2) as i32;
    // From the edges (a, b) of those in place to one at `at`, `len` long:
    // how far it is beyond them, with the side it's on.
    let beyond = |at: i32, len: u32, a: i32, b: i32| {
        if at > b {
            at - b
        } else {
            (at + len as i32 - a).min(0)
        }
    };
    let mut kept = (first.x, first.y, first.right(), first.bottom());
    let mut rest: Vec<usize> = (0..placed.len()).filter(|i| *i != stays).collect();
    while !rest.is_empty() {
        // The nearest first, so one between two others isn't passed over.
        let gap = |p: &Placed| {
            (
                beyond(p.x, p.w, kept.0, kept.2),
                beyond(p.y, p.h, kept.1, kept.3),
            )
        };
        let nearest = (0..rest.len())
            .min_by_key(|&n| {
                let (x, y) = gap(&placed[rest[n]]);
                x.abs().max(y.abs())
            })
            .unwrap_or(0);
        let p = &mut placed[rest.swap_remove(nearest)];
        let (x, y) = gap(p);
        p.x -= x - x.clamp(-most, most);
        p.y -= y - y.clamp(-most, most);
        kept = (
            kept.0.min(p.x),
            kept.1.min(p.y),
            kept.2.max(p.right()),
            kept.3.max(p.bottom()),
        );
    }
}

/// The scene the monitors share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spread {
    /// The scene's size in pixels: every monitor's place, gaps included.
    pub width: u32,
    pub height: u32,
    /// The part each monitor shows, in the order they were placed.
    pub views: Vec<PixelRect>,
    /// The main monitor's middle, in thousandths of the scene's width.
    pub focus_pm: u32,
    /// Scene pixels per arrangement unit: the lowest density of them all.
    pub density: u32,
}

/// The scene for monitors placed so.
pub fn spread(placed: &[Placed]) -> Spread {
    let density = placed.iter().map(|p| p.scale).min().unwrap_or(1).max(1);
    let x0 = placed.iter().map(|p| p.x).min().unwrap_or(0);
    let y0 = placed.iter().map(|p| p.y).min().unwrap_or(0);
    let x1 = placed.iter().map(Placed::right).max().unwrap_or(0);
    let y1 = placed.iter().map(Placed::bottom).max().unwrap_or(0);
    let views: Vec<PixelRect> = placed
        .iter()
        .map(|p| PixelRect {
            x: (p.x - x0) as u32 * density,
            y: (p.y - y0) as u32 * density,
            w: p.w * density,
            h: p.h * density,
        })
        .collect();
    let width = ((x1 - x0) as u32 * density).max(1);
    let height = ((y1 - y0) as u32 * density).max(1);
    let main = placed.iter().position(|p| p.main).unwrap_or(0);
    let focus_pm = views.get(main).map_or(500, |v| {
        (u64::from(v.x + v.w / 2) * 1000 / u64::from(width)) as u32
    });
    Spread {
        width,
        height,
        views,
        focus_pm,
        density,
    }
}

fn overlaps(a: (i32, i32, i32, i32), b: &Placed) -> bool {
    let (x, y, w, h) = a;
    x < b.right() && b.x < x + w && y < b.bottom() && b.y < y + h
}

/// Where monitor `i`, dragged to (`x`, `y`), lands: within `reach` units of
/// touching or lining up with another monitor's edge, it snaps there; and it
/// never ends up over another one (it's pushed out the shortest way).
pub fn snap(placed: &[Placed], i: usize, x: i32, y: i32, reach: i32) -> (i32, i32) {
    let me = &placed[i];
    let (w, h) = (me.w as i32, me.h as i32);
    let others: Vec<&Placed> = placed
        .iter()
        .enumerate()
        .filter(|(j, _)| *j != i)
        .map(|(_, p)| p)
        .collect();
    let nearest = |at: i32, candidates: &mut dyn Iterator<Item = i32>| {
        candidates
            .map(|c| ((c - at).abs(), c))
            .filter(|(d, _)| *d <= reach)
            .min()
            .map_or(at, |(_, c)| c)
    };
    // Beside another (touching), or lined up with its edges or middle.
    let mut xs = others.iter().flat_map(|o| {
        [
            o.x - w,
            o.right(),
            o.x,
            o.right() - w,
            o.x + (o.w as i32 - w) / 2,
        ]
    });
    let mut ys = others.iter().flat_map(|o| {
        [
            o.y - h,
            o.bottom(),
            o.y,
            o.bottom() - h,
            o.y + (o.h as i32 - h) / 2,
        ]
    });
    let (nx, ny) = (nearest(x, &mut xs), nearest(y, &mut ys));
    if !others.iter().any(|o| overlaps((nx, ny, w, h), o)) {
        return (nx, ny);
    }
    // Every closest non-overlapping placement in Manhattan distance aligns
    // each moved axis with an existing monitor's outer edge, even when
    // monitors touch at a seam or meet in an L-corner.
    let cand_x: Vec<i32> = std::iter::once(nx)
        .chain(others.iter().flat_map(|o| [o.x - w, o.right()]))
        .collect();
    let cand_y: Vec<i32> = std::iter::once(ny)
        .chain(others.iter().flat_map(|o| [o.y - h, o.bottom()]))
        .collect();
    cand_x
        .iter()
        .flat_map(|&ax| cand_y.iter().map(move |&ay| (ax, ay)))
        .filter(|&(ax, ay)| !others.iter().any(|o| overlaps((ax, ay, w, h), o)))
        .min_by_key(|&(ax, ay)| {
            let dist =
                (i64::from(ax) - i64::from(nx)).abs() + (i64::from(ay) - i64::from(ny)).abs();
            let axes = i64::from(ax != nx) + i64::from(ay != ny);
            (dist, axes)
        })
        .unwrap_or((nx, ny))
}

/// What the spread depends on in Settings, to tell when it changed.
pub fn settings_key(display: &DisplaySettings) -> String {
    let mut placed: Vec<String> = display
        .monitors
        .iter()
        .filter_map(|m| m.span_at.map(|[x, y]| format!("{}@{x},{y}", m.id)))
        .collect();
    placed.sort();
    format!(
        "{}|{}|{}",
        display.span,
        display.span_main.as_deref().unwrap_or(""),
        placed.join(";")
    )
}

/// Whether Settings has its own arrangement or main monitor.
pub fn customised(display: &DisplaySettings) -> bool {
    display.span_main.is_some() || display.monitors.iter().any(|m| m.span_at.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(id: &str, x: i32, y: i32, w: u32, h: u32, scale: u32, primary: bool) -> Monitor {
        Monitor {
            id: id.into(),
            x,
            y,
            width: w,
            height: h,
            primary,
            scale,
        }
    }

    /// An external main monitor, another to its right, and a Retina laptop
    /// under the main one (macOS: positions in points).
    fn desk() -> Vec<Monitor> {
        vec![
            mon("main", 0, 0, 2560, 1440, 1, true),
            mon("right", 2560, 0, 1920, 1080, 1, false),
            mon("laptop", 524, 1440, 3024, 1964, 2, false),
        ]
    }

    #[test]
    fn a_retina_laptop_beside_1x_monitors_lines_up() {
        let placed = arrange(&desk(), &DisplaySettings::default());
        let s = spread(&placed);
        // Drawn at the 1x monitors' density; the laptop's part is half its
        // pixels, shown doubled.
        assert_eq!(s.density, 1);
        assert_eq!((s.width, s.height), (4480, 1440 + 982));
        assert_eq!(
            s.views[0],
            PixelRect {
                x: 0,
                y: 0,
                w: 2560,
                h: 1440
            }
        );
        // The right monitor starts where the main one ends: no gap.
        assert_eq!(
            s.views[1],
            PixelRect {
                x: 2560,
                y: 0,
                w: 1920,
                h: 1080
            }
        );
        assert_eq!(
            s.views[2],
            PixelRect {
                x: 524,
                y: 1440,
                w: 1512,
                h: 982
            }
        );
        // The scene centres on the main monitor.
        assert_eq!(s.focus_pm, 1280 * 1000 / 4480);
    }

    #[test]
    fn retina_screens_alone_are_drawn_at_their_own_density() {
        let two = [
            mon("a", 0, 0, 3024, 1964, 2, true),
            mon("b", 1512, 0, 3840, 2160, 2, false),
        ];
        let s = spread(&arrange(&two, &DisplaySettings::default()));
        assert_eq!(s.density, 2);
        assert_eq!(
            s.views[0],
            PixelRect {
                x: 0,
                y: 0,
                w: 3024,
                h: 1964
            }
        );
        assert_eq!(
            s.views[1],
            PixelRect {
                x: 3024,
                y: 0,
                w: 3840,
                h: 2160
            }
        );
    }

    #[test]
    fn settings_move_monitors_and_pick_the_main_one() {
        let mut s = crate::settings::Settings::default();
        s.edit_monitor("laptop", "Laptop", |m| m.span_at = Some([2560, 1080]));
        let mut display = DisplaySettings {
            span_main: Some("right".into()),
            ..s.display
        };
        let placed = arrange(&desk(), &display);
        assert_eq!((placed[2].x, placed[2].y), (2560, 1080));
        assert!(placed[1].main && !placed[0].main);
        let sp = spread(&placed);
        assert_eq!(sp.focus_pm, (2560 + 960) * 1000 / sp.width);
        // A main monitor that isn't connected: the system's main again.
        display.span_main = Some("gone".into());
        assert!(arrange(&desk(), &display)[0].main);
    }

    #[test]
    fn a_dragged_monitor_snaps_to_edges_and_never_overlaps() {
        let placed = arrange(&desk(), &DisplaySettings::default());
        // Dropped a little off the main monitor's right edge, a little low:
        // it snaps to touch it and lines up with its top.
        assert_eq!(snap(&placed, 1, 2590, 25, 60), (2560, 0));
        // Far from everything: it stays where it was dropped (a gap, kept).
        assert_eq!(snap(&placed, 1, 2900, 600, 60), (2900, 600));
        // Dropped onto the main monitor: pushed out the shortest way.
        let (x, y) = snap(&placed, 2, 200, 1200, 10);
        let me = &placed[2];
        assert!(
            !placed
                .iter()
                .enumerate()
                .any(|(j, o)| j != 2 && overlaps((x, y, me.w as i32, me.h as i32), o)),
            "({x}, {y}) overlaps"
        );
        // Dropped across the seam between two touching monitors (`main` and
        // `right`): pushing horizontally into the neighbour must not ping-pong
        // back onto `main`.
        let (sx, sy) = snap(&placed, 2, 1900, 100, 10);
        assert!(
            !placed
                .iter()
                .enumerate()
                .any(|(j, o)| j != 2 && overlaps((sx, sy, me.w as i32, me.h as i32), o)),
            "seam drop ({sx}, {sy}) overlaps"
        );
    }

    #[test]
    fn the_key_changes_with_what_the_spread_depends_on() {
        let mut s = crate::settings::Settings::default();
        let a = settings_key(&s.display);
        s.display.span = true;
        let b = settings_key(&s.display);
        s.edit_monitor("x", "X", |m| m.span_at = Some([1, 2]));
        let c = settings_key(&s.display);
        assert!(a != b && b != c);
        assert!(customised(&s.display));
        // A monitor whose only setting is its place is kept.
        assert_eq!(s.display.monitors.len(), 1);
    }

    #[test]
    fn a_monitor_dropped_far_away_comes_back() {
        let screens = desk();
        let mut d = DisplaySettings::default();
        let mut state = 7u64;
        let mut roll = |n: i64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            ((state >> 33) as i64 % (2 * n + 1) - n) as i32
        };
        for reach in [500, 9000, 400_000, i64::from(i32::MAX)] {
            for _ in 0..500 {
                d.monitors = screens
                    .iter()
                    .map(|m| crate::settings::MonitorSettings {
                        id: m.id.clone(),
                        span_at: Some([roll(reach), roll(reach)]),
                        ..Default::default()
                    })
                    .collect();
                let placed = arrange(&screens, &d);
                let s = spread(&placed);
                assert!(s.width <= 4480 + 1512 + 2 * 1280, "{} wide", s.width);
                assert!(
                    s.height <= 1440 + 1080 + 982 + 2 * 1280,
                    "{} high",
                    s.height
                );
                // Again, nothing moves: what's shown is what's kept.
                let mut again = placed.clone();
                close_up(&mut again, 0);
                assert_eq!(again, placed);
            }
        }
        // Near enough: left where it was put.
        d.monitors[1].span_at = Some([2560 + 900, -300]);
        d.monitors[0].span_at = Some([0, 0]);
        d.monitors[2].span_at = None;
        assert_eq!(
            (arrange(&screens, &d)[1].x, arrange(&screens, &d)[1].y),
            (3460, -300)
        );
    }
}
