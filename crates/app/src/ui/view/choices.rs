//! Choices from a list, as chips or as tiles with pictures: clicked one by
//! one, or many at once by holding the button down and dragging over them.
//! A long list comes in groups that open and close.

use super::*;

/// Dragging over a list's things turns them all on, or all off, with the
/// one it started on.
struct Sweep {
    id: egui::Id,
    /// Where the list starts (it scrolls), and where its things show.
    origin: Pos2,
    clip: Rect,
    /// What they turn to, and the pointer's way since the last frame.
    now: Option<(Held, Pos2)>,
}

#[derive(Clone, Copy)]
struct Held {
    on: bool,
    /// What it started on, and where the pointer was, from the list's start.
    thing: egui::Id,
    at: egui::Vec2,
}

/// How near the edge of the page a sweep scrolls it, and how fast at most
/// (points, points a second).
const EDGE: f32 = 44.0;
const EDGE_SPEED: f32 = 900.0;

impl Sweep {
    /// The sweep over the list that starts here.
    fn here(ui: &Ui, salt: &str) -> Sweep {
        let id = ui.scope_id().with(("sweep", salt));
        let origin = ui.cursor().min;
        let clip = ui.clip_rect();
        let held = ui.data(|d| d.get_temp::<Held>(id));
        let (pointer, let_go) =
            ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_released()));
        // (Escape, or the window losing the pointer, ends the drag.)
        let now = held
            .filter(|h| let_go || ui.ctx().dragged_id() == Some(h.thing))
            .zip(pointer)
            .map(|(h, p)| (h, pos2(p.x, p.y.clamp(clip.top(), clip.bottom()))));
        Sweep {
            id,
            origin,
            clip,
            now,
        }
    }

    /// What the thing at `rect` turns to, when the pointer went over it.
    fn over(&self, rect: Rect) -> Option<bool> {
        let (held, to) = self.now?;
        crosses(rect.intersect(self.clip), self.origin + held.at, to).then_some(held.on)
    }

    /// Starts on a thing when a drag does; true when it turns to `on`. (A
    /// finger scrolls the page instead.)
    fn starts(&mut self, ui: &Ui, resp: &egui::Response, on: bool) -> bool {
        if ui.input(|i| i.any_touches()) {
            if resp.dragged() {
                ui.scroll_with_delta_animation(
                    resp.drag_delta(),
                    egui::style::ScrollAnimation::none(),
                );
            }
            return false;
        }
        if !resp.drag_started_by(egui::PointerButton::Primary) {
            return false;
        }
        let from = ui.input(|i| i.pointer.press_origin());
        let from = from.unwrap_or(resp.rect.center());
        let held = Held {
            on,
            thing: resp.id,
            at: from - self.origin,
        };
        self.now = Some((held, from));
        true
    }

    /// Once the list is drawn: on to the next frame, the page scrolling when
    /// the pointer is at its edge.
    fn done(self, ui: &Ui) {
        let Some((mut held, at)) = self.now.filter(|_| ui.input(|i| i.pointer.primary_down()))
        else {
            ui.data_mut(|d| d.remove::<Held>(self.id));
            return;
        };
        held.at = at - self.origin;
        ui.data_mut(|d| d.insert_temp(self.id, held));
        let near = |gap: f32| ((EDGE - gap) / EDGE).clamp(0.0, 1.0);
        let pull = near(at.y - self.clip.top()) - near(self.clip.bottom() - at.y);
        if pull != 0.0 {
            let dt = ui.input(|i| i.stable_dt).min(0.05);
            ui.scroll_with_delta_animation(
                vec2(0.0, pull * EDGE_SPEED * dt),
                egui::style::ScrollAnimation::none(),
            );
            ui.ctx().request_repaint();
        }
    }
}

/// Whether the way from `a` to `b` touches `r`.
fn crosses(r: Rect, a: Pos2, b: Pos2) -> bool {
    if !r.is_positive() {
        return false;
    }
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for (a, d, lo, hi) in [
        (a.x, b.x - a.x, r.left(), r.right()),
        (a.y, b.y - a.y, r.top(), r.bottom()),
    ] {
        if d == 0.0 {
            if a < lo || a > hi {
                return false;
            }
        } else {
            let (t0, t1) = ((lo - a) / d, (hi - a) / d);
            from = from.max(t0.min(t1));
            to = to.min(t0.max(t1));
        }
    }
    from <= to
}

/// What an empty list of choices stands for.
#[derive(Clone, Copy)]
pub(crate) enum Empty {
    /// Every one.
    All,
    /// This one alone (the default).
    Only(&'static str),
}

/// A list of choices while it's on screen. At least one stays on.
struct Choices<'a> {
    items: &'a [Item],
    empty: Empty,
    on: Vec<bool>,
    changed: bool,
}

impl<'a> Choices<'a> {
    fn of(items: &'a [Item], list: &[String], empty: Empty) -> Self {
        let on = items
            .iter()
            .map(|(id, _, _)| match (list.is_empty(), empty) {
                (true, Empty::All) => true,
                (true, Empty::Only(only)) => *id == only,
                (false, _) => list.iter().any(|x| x == id),
            })
            .collect();
        Choices {
            items,
            empty,
            on,
            changed: false,
        }
    }

    /// The one that's on when nothing was chosen, where that's just one.
    fn usual(&self) -> Option<usize> {
        match self.empty {
            Empty::All => None,
            Empty::Only(only) => self.items.iter().position(|(id, _, _)| *id == only),
        }
    }

    fn count(&self) -> usize {
        self.on.iter().filter(|x| **x).count()
    }

    /// The only one that's on: it stays on.
    fn last(&self, i: usize) -> bool {
        self.on[i] && self.count() == 1
    }

    fn set(&mut self, i: usize, on: bool) {
        if self.on[i] != on && !self.last(i) {
            self.on[i] = on;
            self.changed = true;
        }
    }

    /// A thing's answer to the pointer: a click, or a sweep over it.
    fn answer(&mut self, ui: &Ui, sweep: &mut Sweep, i: usize, resp: &egui::Response) {
        // Dragging from the last one on adds to it.
        let other = self.last(i) || !self.on[i];
        if resp.clicked() || sweep.starts(ui, resp, other) {
            self.set(i, other);
        } else if let Some(on) = sweep.over(resp.rect) {
            self.set(i, on);
        }
    }

    /// "All", a link turning everything back on, when something is off.
    fn all_link(&mut self, ui: &mut Ui) {
        if self.on.iter().all(|o| *o) {
            return;
        }
        let text = RichText::new("All").font(style::body());
        if text_link(ui, text.color(ui.visuals().hyperlink_color)).clicked() {
            self.on.fill(true);
            self.changed = true;
        }
    }

    /// Writes the choices back: an empty list when they are what it stands
    /// for. `always` goes with any list that isn't.
    fn save(self, list: &mut Vec<String>, always: &[&str]) {
        if !self.changed {
            return;
        }
        let chosen: Vec<&str> = self
            .items
            .iter()
            .zip(&self.on)
            .filter(|(_, o)| **o)
            .map(|((id, _, _), _)| *id)
            .collect();
        let plain = match self.empty {
            Empty::All => chosen.len() == self.items.len(),
            Empty::Only(only) => chosen == [only],
        };
        *list = if plain {
            Vec::new()
        } else {
            always
                .iter()
                .copied()
                .chain(chosen)
                .map(str::to_string)
                .collect()
        };
    }
}

/// What a chip or tile senses: the last one on can't be turned off, but a
/// sweep may start on it.
fn senses(last: bool) -> Sense {
    if last {
        Sense::DRAG
    } else {
        Sense::click_and_drag()
    }
}

/// Choices as chips.
pub(crate) fn filter_checks(ui: &mut Ui, list: &mut Vec<String>, items: &[Item], always: &[&str]) {
    filter_chips(ui, list, items, always, |_| None);
}

/// [`filter_checks`] with a glyph before each chip's name where `glyph`
/// gives one (weather: what the scene draws for it).
pub(crate) fn filter_chips(
    ui: &mut Ui,
    list: &mut Vec<String>,
    items: &[Item],
    always: &[&str],
    glyph: fn(&str) -> Option<&'static str>,
) {
    let mut ch = Choices::of(items, list, Empty::All);
    let mut sweep = Sweep::here(ui, items[0].0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::S2, space::S2);
        for i in 0..items.len() {
            chip_of(ui, &mut ch, &mut sweep, i, glyph);
        }
        ch.all_link(ui);
    });
    sweep.done(ui);
    ch.save(list, always);
}

fn chip_of(
    ui: &mut Ui,
    ch: &mut Choices,
    sweep: &mut Sweep,
    i: usize,
    glyph: fn(&str) -> Option<&'static str>,
) {
    let (id, label, hint) = ch.items[i];
    let mut r = chip(ui, ch.on[i], glyph(id), label, ch.last(i));
    if !hint.is_empty() {
        r = r.on_hover_text(hint);
    }
    ch.answer(ui, sweep, i, &r);
}

/// [`filter_checks`] in groups that open and close (`open`), for a narrow
/// panel: a row for each, its chips under it.
pub(crate) fn filter_groups(
    ui: &mut Ui,
    theme: Theme,
    list: &mut Vec<String>,
    items: &[Item],
    groups: &[Group],
    open: &mut [bool],
) {
    let mut ch = Choices::of(items, list, Empty::All);
    let mut sweep = Sweep::here(ui, items[0].0);
    let mut ticks = Sweep::here(ui, "groups");
    for ((name, ids), open) in groups.iter().zip(open) {
        let members = members(items, ids);
        group_row(ui, theme, name, open, &mut ch, &members, &mut ticks, None);
        if *open {
            ui.add_space(space::S2);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(space::S2, space::S2);
                for &i in &members {
                    chip_of(ui, &mut ch, &mut sweep, i, |_| None);
                }
            });
        }
        ui.add_space(space::S2);
    }
    ch.all_link(ui);
    sweep.done(ui);
    ticks.done(ui);
    ch.save(list, &[]);
}

/// Choices as tiles under a row that opens and closes them (`open`): a small
/// scene of each (drawn once by the app, as `<key><id>.png`; a quiet
/// placeholder until it's there), its name, and a tick when on. One that's
/// off stays in view, dimmed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pic_section(
    ui: &mut Ui,
    theme: Theme,
    list: &mut Vec<String>,
    items: &[Item],
    empty: Empty,
    (name, open): (&str, &mut bool),
    key: &str,
    lands: &mut LandThumbs,
) {
    let mut ch = Choices::of(items, list, empty);
    let mut sweep = Sweep::here(ui, items[0].0);
    let mut ticks = Sweep::here(ui, name);
    let every: Vec<usize> = (0..items.len()).collect();
    let pics = Some((key, &mut *lands));
    group_row(ui, theme, name, open, &mut ch, &every, &mut ticks, pics);
    if *open {
        ui.add_space(space::S2 + space::S1);
        tiles(ui, theme, &mut ch, &every, &mut sweep, key, lands);
    }
    sweep.done(ui);
    ticks.done(ui);
    ch.save(list, &[]);
}

/// The tiles of [`pic_section`] in several groups: a row for each, a few of
/// its pictures in it while it's closed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pic_groups(
    ui: &mut Ui,
    theme: Theme,
    list: &mut Vec<String>,
    items: &[Item],
    groups: &[Group],
    open: &mut [bool],
    key: &str,
    lands: &mut LandThumbs,
) {
    let mut ch = Choices::of(items, list, Empty::All);
    let mut sweep = Sweep::here(ui, items[0].0);
    let mut ticks = Sweep::here(ui, "groups");
    for ((name, ids), open) in groups.iter().zip(open) {
        let members = members(items, ids);
        let pics = Some((key, &mut *lands));
        group_row(ui, theme, name, open, &mut ch, &members, &mut ticks, pics);
        ui.add_space(space::S2);
        if *open {
            ui.add_space(space::S1);
            tiles(ui, theme, &mut ch, &members, &mut sweep, key, lands);
        }
    }
    ch.all_link(ui);
    sweep.done(ui);
    ticks.done(ui);
    ch.save(list, &[]);
}

/// Where a group's things are in the list.
fn members(items: &[Item], ids: &[&str]) -> Vec<usize> {
    ids.iter()
        .filter_map(|id| items.iter().position(|(x, _, _)| x == id))
        .collect()
}

/// A group's row: open or closed, its name, how many are on, and a tick for
/// all of them at once (a dash when it's only some).
#[allow(clippy::too_many_arguments)]
fn group_row(
    ui: &mut Ui,
    theme: Theme,
    name: &str,
    open: &mut bool,
    ch: &mut Choices,
    members: &[usize],
    ticks: &mut Sweep,
    pics: Option<(&str, &mut LandThumbs)>,
) {
    let t = colors(theme);
    let g = &t.glass;
    let h = if pics.is_some() { 44.0 } else { 34.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, true, *open, name)
    });
    if resp.clicked() {
        *open = !*open;
    }
    let on = members.iter().filter(|&&i| ch.on[i]).count();
    let usual = ch.usual().filter(|i| members.contains(i));
    let (all, others) = (on == members.len(), ch.count() > on || usual.is_some());
    let spot = Rect::from_center_size(pos2(rect.max.x - 20.0, rect.center().y), vec2(36.0, h));
    let sense = senses(all && !others);
    let tick = ui.interact(spot, resp.id.with("all"), sense);
    tick.widget_info(|| {
        let what = format!("All of {name}");
        egui::WidgetInfo::selected(egui::Role::CheckBox, !all || others, all, what)
    });
    // (With nothing else on, turning it off leaves one of them on: the usual
    // one.)
    let other = !all || !others;
    let to = if tick.clicked() || ticks.starts(ui, &tick, other) {
        Some(other)
    } else {
        ticks.over(spot)
    };
    if let Some(to) = to {
        if let Some(i) = usual {
            ch.set(i, true);
        }
        for &i in members.iter().filter(|&&i| to || Some(i) != usual) {
            ch.set(i, to);
        }
    }
    let on = members.iter().filter(|&&i| ch.on[i]).count();

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let fill = g.card_alpha * if resp.hovered() { 2.0 } else { 1.3 };
        p.rect_filled(rect, radius::CONTROL + 2.0, alpha(g.card, fill));
        p.rect_stroke(
            rect,
            radius::CONTROL + 2.0,
            Stroke::new(1.0, alpha(t.border_control, 0.3)),
            egui::StrokeKind::Inside,
        );
        // The chevron: right when closed, down when open.
        let turn = ui.ctx().animate_bool(resp.id.with("open"), *open);
        let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
        let at = pos2(rect.min.x + 18.0, rect.center().y);
        let way = |x: f32, y: f32| at + vec2(x * cos - y * sin, x * sin + y * cos);
        let ink = c(t.text_secondary);
        p.add(egui::Shape::line(
            vec![way(-2.0, -4.5), way(2.5, 0.0), way(-2.0, 4.5)],
            Stroke::new(1.6, ink),
        ));
        let title = p.layout_no_wrap(name.to_string(), style::body_strong(), c(t.text));
        let mid = |g: &std::sync::Arc<egui::Galley>| rect.center().y - g.size().y / 2.0;
        let mut x = rect.min.x + 34.0;
        p.galley(pos2(x, mid(&title)), title.clone(), c(t.text));
        x += title.size().x + 10.0;
        let count = if on == members.len() {
            on.to_string()
        } else {
            format!("{on} of {}", members.len())
        };
        let count = p.layout_no_wrap(count, style::body(), ink);
        p.galley(pos2(x, mid(&count)), count.clone(), ink);
        x += count.size().x + space::S4;
        tick_mark(ui, theme, spot.center(), on > 0, on == members.len());
        if let Some((key, lands)) = pics.filter(|_| turn < 1.0) {
            // As many of its pictures as fit, from the right: the ones that
            // are on before the others.
            let (w, h) = (48.0, 27.0);
            let room = spot.min.x - 4.0 - x;
            let fit = ((room + 6.0) / (w + 6.0)).floor().clamp(0.0, 6.0) as usize;
            let shown = fit.min(members.len());
            let (mut first, rest): (Vec<usize>, Vec<usize>) =
                members.iter().partition(|&&i| ch.on[i]);
            first.extend(rest);
            for (k, &i) in first[..shown].iter().enumerate() {
                let from_right = (shown - k) as f32;
                let corner = pos2(
                    spot.min.x + 2.0 - from_right * (w + 6.0),
                    rect.center().y - h / 2.0,
                );
                let pic = Rect::from_min_size(corner, vec2(w, h));
                picture(ui, theme, pic, 4, key, ch, i, lands, 1.0 - turn);
            }
        }
    }
    if resp.has_focus() {
        focus_ring(ui, theme, rect, radius::CONTROL + 2.0);
    }
    if tick.has_focus() {
        focus_ring(ui, theme, spot.shrink2(vec2(6.0, h / 2.0 - 12.0)), 12.0);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    tick.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// A tick in a circle: filled when on, a dash in it when only `some` are.
fn tick_mark(ui: &Ui, theme: Theme, at: Pos2, some: bool, all: bool) {
    let t = colors(theme);
    let p = ui.painter();
    if !some {
        p.circle_stroke(at, 8.5, Stroke::new(1.5, alpha(t.border_control, 0.8)));
        return;
    }
    p.circle_filled(at, 9.0, c(t.accent_deep));
    let way = if all {
        vec![
            at + vec2(-4.0, 0.2),
            at + vec2(-1.2, 3.0),
            at + vec2(4.0, -3.2),
        ]
    } else {
        vec![at - vec2(4.0, 0.0), at + vec2(4.0, 0.0)]
    };
    p.add(egui::Shape::line(way, Stroke::new(1.8, c(t.on_accent))));
}

/// A choice's picture in `pic`, dimmed when it's off; true once there is one.
#[allow(clippy::too_many_arguments)]
fn picture(
    ui: &Ui,
    theme: Theme,
    pic: Rect,
    round: u8,
    key: &str,
    ch: &Choices,
    i: usize,
    lands: &mut LandThumbs,
    shown: f32,
) -> bool {
    let g = &colors(theme).glass;
    let id = ch.items[i].0;
    let Some(tex) = lands.get(ui.ctx(), &format!("{key}{id}")) else {
        let fill = alpha(g.card, g.card_alpha * 2.0 * shown);
        ui.painter().rect_filled(pic, round, fill);
        return false;
    };
    // Off is dimmed; less so where the tile is a colour.
    let tint = match (ch.on[i], ch.empty) {
        (true, _) => Color32::WHITE,
        (false, Empty::All) => Color32::from_rgba_unmultiplied(120, 120, 120, 150),
        (false, Empty::Only(_)) => Color32::from_rgba_unmultiplied(190, 190, 190, 215),
    };
    egui::Image::new(tex)
        .uv(cover_uv(tex.size_vec2(), pic.size()))
        .corner_radius(round)
        .tint(tint.gamma_multiply(shown))
        .paint_at(ui, pic);
    true
}

/// The tiles of `which` of the choices, in rows.
fn tiles(
    ui: &mut Ui,
    theme: Theme,
    ch: &mut Choices,
    which: &[usize],
    sweep: &mut Sweep,
    key: &str,
    lands: &mut LandThumbs,
) {
    let t = colors(theme);
    let g = &t.glass;
    let gap = space::S3;
    let width = ui.available_width();
    let cols = if width >= 560.0 { 4 } else { 3 };
    let tile_w = ((width - gap * (cols - 1) as f32) / cols as f32).floor();
    let pic_h = (tile_w - 12.0) * 9.0 / 16.0;
    let tile_h = 6.0 + pic_h + 32.0;
    for row in which.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &i in row {
                let (_, label, hint) = ch.items[i];
                let last = ch.last(i);
                let (rect, resp) = ui.allocate_exact_size(vec2(tile_w, tile_h), senses(last));
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, !last, ch.on[i], label)
                });
                ch.answer(ui, sweep, i, &resp);
                let on = ch.on[i];
                let lift = if resp.hovered() && !last { 2.0 } else { 0.0 };
                let r = rect.translate(vec2(0.0, -lift));
                let p = ui.painter();
                p.rect_filled(r, radius::CONTROL + 2.0, alpha(g.card, g.card_alpha * 1.3));
                p.rect_stroke(
                    r,
                    radius::CONTROL + 2.0,
                    Stroke::new(1.0, alpha(t.border_control, if on { 0.35 } else { 0.2 })),
                    egui::StrokeKind::Inside,
                );
                let pic = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(tile_w - 12.0, pic_h));
                if !picture(ui, theme, pic, 7, key, ch, i, lands, 1.0) {
                    ui.painter().text(
                        pic.center(),
                        Align2::CENTER_CENTER,
                        "drawing…",
                        style::mono(),
                        alpha(t.text_secondary, 0.7),
                    );
                }
                let p = ui.painter();
                let ink = if on { c(t.text) } else { c(t.text_secondary) };
                let name = p.layout_job(one_line(label, style::body(), ink, tile_w - 44.0));
                p.galley(pos2(r.min.x + 9.0, pic.max.y + 8.0), name, ink);
                let tick = pos2(r.max.x - 16.0, pic.max.y + 16.0);
                tick_mark(ui, theme, tick, on, true);
                if resp.has_focus() {
                    focus_ring(ui, theme, r, radius::CONTROL + 2.0);
                }
                if !hint.is_empty() {
                    resp.on_hover_text(hint);
                }
            }
        });
        ui.add_space(gap);
    }
}

/// The glyph each weather draws on the wallpaper.
pub(crate) fn weather_glyph(id: &str) -> Option<&'static str> {
    Some(match id {
        "snow" | "blizzard" => "*",
        "rain" => "/",
        "fireflies" => "·",
        "leaves" => ",",
        "dust" | "ash" => ".",
        "petals" => "'",
        "fog" => "~",
        "sparkle" => "+",
        "confetti" => "%",
        "birds" => "v",
        "butterflies" => "x",
        "seeds" => "*",
        "shooting_stars" => "\\",
        "spray" => ".",
        "sandstorm" => "=",
        "tumbleweed" => "@",
        "cinders" => "*",
        "sky_lanterns" => "o",
        "fireworks" => "*",
        "spores" => "'",
        "wisps" => "o",
        "bats" => "^",
        "spindrift" => "-",
        "dragonflies" => "+",
        "clouds" => "%",
        "distant_storm" => "/",
        "rainbow" => ")",
        "aurora" => "|",
        "dust_devil" => "@",
        "hail" => "o",
        "downpour" => "/",
        "gusts" => "~",
        "geese" => "v",
        "starlings" => ":",
        "bees" => "%",
        "moths" => "x",
        "balloons" => "O",
        "sunbeams" => "/",
        "searchlights" => "|",
        _ => return None,
    })
}

/// A chip: its tick or `glyph`, its name. The `last` one on stays on.
fn chip(ui: &mut Ui, on: bool, glyph: Option<&str>, label: &str, last: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let t = if dark {
        &crate::tokens::DARK
    } else {
        &crate::tokens::LIGHT
    };
    let g = &t.glass;
    let text = if on { c(t.text) } else { c(t.text_secondary) };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), style::body(), text);
    let lead = match glyph {
        Some(_) => 16.0,
        None if on => 15.0,
        None => 0.0,
    };
    let pad = space::S3 + 1.0;
    let h = 30.0;
    let w = galley.size().x + 2.0 * pad + lead;
    let enabled = !last;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), senses(last));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, on, label));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let round = egui::CornerRadius::same((h / 2.0) as u8);
        let hovered = resp.hovered() && enabled;
        if on {
            let fill = if dark {
                alpha(g.card, g.chosen * if hovered { 1.4 } else { 1.0 })
            } else {
                Color32::from_white_alpha(if hovered { 255 } else { 215 })
            };
            p.rect_filled(rect, round, fill);
            p.rect_stroke(
                rect,
                round,
                Stroke::new(1.0, alpha(t.text, if dark { 0.22 } else { 0.16 })),
                egui::StrokeKind::Inside,
            );
            p.hline(
                rect.x_range().shrink(h / 2.0),
                rect.min.y + 0.5,
                Stroke::new(
                    1.0,
                    highlight(if dark { Theme::Dark } else { Theme::Light }),
                ),
            );
        } else {
            if hovered {
                p.rect_filled(rect, round, alpha(g.card, g.chosen * 0.6));
            }
            p.rect_stroke(
                rect,
                round,
                Stroke::new(1.0, alpha(t.text, 0.12)),
                egui::StrokeKind::Inside,
            );
        }
        let mut x = rect.left() + pad;
        let cy = rect.center().y;
        match glyph {
            Some(gl) => {
                let ink = if on {
                    c(t.accent_text)
                } else {
                    c(t.text_disabled)
                };
                p.text(
                    pos2(x + 4.0, cy),
                    Align2::CENTER_CENTER,
                    gl,
                    style::mono(),
                    ink,
                );
                x += lead;
            }
            None if on => {
                // A small check mark, drawn (no font has to have one).
                let pts = vec![
                    pos2(x, cy),
                    pos2(x + 3.5, cy + 3.5),
                    pos2(x + 9.0, cy - 3.5),
                ];
                p.add(egui::Shape::line(pts, Stroke::new(1.6, c(t.accent_text))));
                x += lead;
            }
            None => {}
        }
        p.galley(pos2(x, cy - galley.size().y / 2.0), galley, text);
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, RawInput};

    const ITEMS: [Item; 6] = [
        ("a", "One", ""),
        ("b", "Two", ""),
        ("c", "Three", ""),
        ("d", "Four", ""),
        ("e", "Five", ""),
        ("f", "Six", ""),
    ];
    const GROUPS: [Group; 2] = [("First", &["a", "b", "c", "d"]), ("Second", &["e", "f"])];

    /// A page with one list on it, and a mouse.
    #[derive(Default)]
    struct Page {
        ctx: egui::Context,
        list: Vec<String>,
        open: [bool; 2],
        /// In groups, or one section: of everything, or of "b" usually.
        grouped: bool,
        only: bool,
        lands: LandThumbs,
        rects: Vec<Rect>,
    }

    impl Page {
        fn new(grouped: bool) -> Page {
            Page::with(Page {
                grouped,
                open: [!grouped, false],
                ..Default::default()
            })
        }

        fn with(page: Page) -> Page {
            let ctx = egui::Context::default();
            ctx.set_fonts(style::fonts());
            style::apply(&ctx, Theme::Dark);
            let mut page = Page { ctx, ..page };
            page.frame(vec![]);
            page
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 900.0))),
                events,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            ctx.run_ui(input, |ui| {
                let (list, lands) = (&mut self.list, &mut self.lands);
                if self.grouped {
                    let open = &mut self.open;
                    pic_groups(ui, Theme::Dark, list, &ITEMS, &GROUPS, open, "", lands);
                } else {
                    let empty = [Empty::All, Empty::Only("b")][usize::from(self.only)];
                    let row = ("All of it", &mut self.open[0]);
                    pic_section(ui, Theme::Dark, list, &ITEMS, empty, row, "", lands);
                }
            })
            .drop_without_applying_deltas();
            self.rects = ctx.viewport(|v| {
                let ws = &v.prev_pass.widgets;
                ws.layers()
                    .flat_map(|(_, ws)| ws.iter())
                    .filter(|w| w.sense.senses_drag())
                    .map(|w| w.rect)
                    .collect()
            });
        }

        fn press(&mut self, at: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        /// The middle of each tile of an open section.
        fn tiles(&self) -> Vec<Pos2> {
            self.rects[1..].iter().map(|r| r.center()).collect()
        }

        /// Holds the button down over these spots, one after the other.
        fn drag(&mut self, way: &[Pos2]) {
            self.frame(vec![Event::PointerMoved(way[0])]);
            self.press(way[0], true);
            for p in &way[1..] {
                self.frame(vec![Event::PointerMoved(*p)]);
            }
            self.press(way[way.len() - 1], false);
            self.frame(vec![]);
        }
    }

    #[test]
    fn dragging_over_tiles_turns_them_off_and_back_on() {
        let mut page = Page::new(false);
        let at = page.tiles();
        assert_eq!(at.len(), ITEMS.len());
        // Across the first row in one quick move, then down.
        page.drag(&[at[0], at[3]]);
        assert_eq!(page.list, ["e", "f"]);
        // Back over two of them: on again.
        page.drag(&[at[1], at[1] + vec2(10.0, 0.0), at[2]]);
        assert_eq!(page.list, ["b", "c", "e", "f"]);
        // All of it off but one, whichever the sweep got to last.
        page.drag(&[at[5], at[4], at[0], at[3]]);
        assert_eq!(page.list.len(), 1);
        // From the last one on, dragging adds.
        let last = ITEMS.iter().position(|(id, ..)| page.list[0] == *id);
        let last = last.unwrap();
        page.drag(&[at[last], at[last] + vec2(8.0, 0.0), at[5], at[0]]);
        assert!(page.list.len() > 2, "{:?}", page.list);
    }

    #[test]
    fn a_click_is_one_tile_and_escape_ends_a_drag() {
        let mut page = Page::new(false);
        let at = page.tiles();
        page.drag(&[at[1]]);
        assert_eq!(page.list, ["a", "c", "d", "e", "f"]);
        page.drag(&[at[1]]);
        assert!(page.list.is_empty());
        page.frame(vec![Event::PointerMoved(at[0])]);
        page.press(at[0], true);
        page.frame(vec![Event::PointerMoved(at[0] + vec2(12.0, 0.0))]);
        assert_eq!(page.list, ["b", "c", "d", "e", "f"]);
        page.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        page.frame(vec![Event::PointerMoved(at[3])]);
        page.press(at[3], false);
        assert_eq!(page.list, ["b", "c", "d", "e", "f"]);
    }

    #[test]
    fn groups_open_and_their_ticks_take_all_of_them() {
        let mut page = Page::new(true);
        // Closed: a tick for each group and no tiles.
        assert_eq!(page.rects.len(), 2);
        let ticks: Vec<Pos2> = page.rects.iter().map(|r| r.center()).collect();
        page.drag(&[ticks[0]]);
        assert_eq!(page.list, ["e", "f"]);
        // The other one is all that's left: it stays.
        page.drag(&[ticks[1]]);
        assert_eq!(page.list, ["e", "f"]);
        page.drag(&[ticks[1], ticks[1] - vec2(0.0, 10.0), ticks[0]]);
        assert!(page.list.is_empty());
        // Down both: one thing is left on.
        page.drag(&[ticks[0], ticks[1]]);
        assert_eq!(page.list, ["f"]);
        // Its name opens it.
        page.drag(&[pos2(60.0, ticks[0].y)]);
        assert_eq!(page.open, [true, false]);
        assert_eq!(page.rects.len(), 2 + 4);
    }

    #[test]
    fn a_section_folds_and_its_tick_goes_from_the_usual_one_to_all_and_back() {
        let mut page = Page::with(Page {
            only: true,
            ..Default::default()
        });
        // Folded: its tick alone.
        assert_eq!(page.rects.len(), 1);
        let tick = page.rects[0].center();
        page.drag(&[tick]);
        assert_eq!(page.list.len(), ITEMS.len());
        page.drag(&[tick]);
        assert!(page.list.is_empty());
        // Its name unfolds it, and folds it again.
        let name = pos2(60.0, tick.y);
        page.drag(&[name]);
        assert_eq!(page.tiles().len(), ITEMS.len());
        let first = page.tiles()[0];
        page.drag(&[first]);
        assert_eq!(page.list, ["a", "b"]);
        page.drag(&[name]);
        assert_eq!(page.rects.len(), 1);
        assert_eq!(page.list, ["a", "b"]);
    }

    #[test]
    fn a_way_crosses_what_it_touches() {
        let r = Rect::from_min_max(pos2(10.0, 10.0), pos2(20.0, 20.0));
        for (a, b, hit) in [
            ((0.0, 15.0), (30.0, 15.0), true),
            ((15.0, 0.0), (15.0, 30.0), true),
            ((12.0, 12.0), (12.0, 12.0), true),
            ((0.0, 0.0), (30.0, 30.0), true),
            ((0.0, 15.0), (5.0, 15.0), false),
            ((0.0, 25.0), (30.0, 25.0), false),
            ((0.0, 12.0), (12.0, 0.0), false),
        ] {
            assert_eq!(crosses(r, a.into(), b.into()), hit, "{a:?} {b:?}");
        }
        assert!(!crosses(Rect::NOTHING, pos2(0.0, 0.0), pos2(9.0, 9.0)));
    }
}
