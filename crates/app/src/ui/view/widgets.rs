//! The controls every page uses: rows, switches, segmented controls,
//! chips, tiles, buttons and the drawn icons.

use super::*;

/// The small drawn icons.
#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Section(Section),
    Previous,
    Keep,
}

/// Draws an icon in `r` (laid out on a 16 x 16 grid), in strokes.
pub(crate) fn icon(p: &Painter, icon: Icon, r: Rect, ink: Color32) {
    let k = r.width() / 16.0;
    let at = |x: f32, y: f32| pos2(r.min.x + x * k, r.min.y + y * k);
    let st = Stroke::new(1.4 * k, ink);
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            st,
        ));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::closed_line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            st,
        ));
    };
    let arc = |cx: f32, cy: f32, rad: f32, a0: f32, a1: f32| -> Vec<Pos2> {
        (0..=12)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / 12.0).to_radians();
                at(cx + rad * a.cos(), cy + rad * a.sin())
            })
            .collect()
    };
    match icon {
        Icon::Section(Section::Rotation) => {
            p.add(egui::Shape::line(arc(8.0, 8.0, 5.3, 200.0, 330.0), st));
            line(&[(10.6, 2.9), (12.6, 5.4), (9.6, 5.9)]);
            p.add(egui::Shape::line(arc(8.0, 8.0, 5.3, 20.0, 150.0), st));
            line(&[(5.4, 13.1), (3.4, 10.6), (6.4, 10.1)]);
        }
        Icon::Section(Section::Display) => {
            p.rect_stroke(
                Rect::from_min_max(at(1.8, 2.8), at(14.2, 11.2)),
                1.6 * k,
                st,
                egui::StrokeKind::Middle,
            );
            line(&[(5.8, 14.0), (10.2, 14.0)]);
            line(&[(8.0, 11.2), (8.0, 14.0)]);
        }
        Icon::Section(Section::Live) => {
            line(&[
                (1.5, 8.5),
                (4.3, 8.5),
                (5.9, 4.3),
                (8.9, 12.5),
                (10.6, 8.5),
                (14.5, 8.5),
            ]);
        }
        Icon::Section(Section::Content) => {
            closed(&[
                (1.2, 13.2),
                (5.6, 6.6),
                (8.7, 10.8),
                (10.7, 8.2),
                (14.8, 13.2),
            ]);
            p.circle_stroke(at(11.6, 4.2), 1.5 * k, st);
        }
        Icon::Section(Section::Archive) => {
            p.rect_stroke(
                Rect::from_min_max(at(1.8, 2.6), at(14.2, 5.8)),
                1.0 * k,
                st,
                egui::StrokeKind::Middle,
            );
            line(&[(3.0, 5.8), (3.0, 13.2), (13.0, 13.2), (13.0, 5.8)]);
            line(&[(6.4, 8.8), (9.6, 8.8)]);
        }
        Icon::Section(Section::Export) => {
            line(&[(8.0, 1.8), (8.0, 10.2)]);
            line(&[(4.8, 5.0), (8.0, 1.8), (11.2, 5.0)]);
            line(&[(2.6, 10.2), (2.6, 13.8), (13.4, 13.8), (13.4, 10.2)]);
        }
        Icon::Section(Section::General) => {
            line(&[(2.4, 4.0), (8.6, 4.0)]);
            line(&[(12.4, 4.0), (13.6, 4.0)]);
            line(&[(2.4, 8.0), (3.8, 8.0)]);
            line(&[(7.4, 8.0), (13.6, 8.0)]);
            line(&[(2.4, 12.0), (9.6, 12.0)]);
            for (x, y) in [(10.5, 4.0), (5.6, 8.0), (11.4, 12.0)] {
                p.circle_stroke(at(x, y), 1.6 * k, st);
            }
        }
        Icon::Section(Section::About) => {
            p.circle_stroke(at(8.0, 8.0), 6.2 * k, st);
            line(&[(8.0, 7.2), (8.0, 11.6)]);
            p.circle_filled(at(8.0, 4.8), 0.95 * k, ink);
        }
        Icon::Previous => {
            line(&[(5.5, 3.5), (2.5, 6.5), (5.5, 9.5)]);
            let mut back = vec![at(2.5, 6.5), at(9.5, 6.5)];
            back.extend(arc(9.5, 10.5, 4.0, -90.0, 90.0));
            back.push(at(7.0, 14.5));
            p.add(egui::Shape::line(back, st));
        }
        Icon::Keep => closed(&[
            (4.0, 2.5),
            (12.0, 2.5),
            (12.0, 13.5),
            (8.0, 10.8),
            (4.0, 13.5),
        ]),
    }
}

/// The app's mark (crate::icon): a square over a circle, its lower left corner
/// the circle's centre.
pub(crate) fn mark(p: &Painter, r: Rect, circle: Color32, square: Color32) {
    let k = r.width() / 32.0;
    let ppp = p.pixels_per_point();
    let px = |v: f32| (v * ppp).round() / ppp;
    let at = pos2(px(r.min.x + 14.0 * k), px(r.min.y + 18.0 * k));
    let side = px(16.0 * k);
    p.circle_filled(at, 12.0 * k, circle);
    p.rect_filled(
        Rect::from_min_max(at - vec2(0.0, side), at + vec2(side, 0.0)),
        2.0 * k,
        square,
    );
}

/// A page with nothing on it yet: pixel-art Clawd (when Buddy is on) or the
/// mark (docs/dev/design.md section 5), and what will be here.
pub(crate) fn empty_page(ui: &mut Ui, theme: Theme, buddy: bool, title: &str, what: &str) {
    let t = colors(theme);
    ui.add_space(space::S7);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(72.0, 64.0), Sense::hover());
        if buddy {
            draw_empty_clawd(ui, theme, rect);
        } else {
            let sq = Rect::from_center_size(rect.center(), vec2(64.0, 64.0));
            mark(ui.painter(), sq, c(t.text_secondary), c(t.accent_deep));
        }
        ui.add_space(space::S3);
        ui.label(RichText::new(title).font(style::body_strong()));
        ui.label(RichText::new(what).color(c(t.text_secondary)));
    });
}

/// Draws the 15x9 pixel-art Clawd in token colours, blinking quietly while the
/// window is focused.
fn draw_empty_clawd(ui: &Ui, theme: Theme, rect: Rect) {
    let t = colors(theme);
    let map = &clairlune_scene::placeholder::CLAWD_PLACEHOLDER;
    let px = 4.0;
    let w = map.width as f32 * px;
    let h = map.height as f32 * px;
    let x0 = (rect.center().x - w * 0.5).round();
    let y0 = (rect.center().y - h * 0.5).round();
    let focused = ui.input(|i| i.focused);
    let phase = (ui.input(|i| i.time) as f32) % 4.8;
    let blinking = focused && phase > 4.64;
    let p = ui.painter();
    for (ry, row) in map.rows.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            let col = match ch {
                b'.' => continue,
                b'E' if blinking => c(t.accent_deep),
                b'E' => c(t.bg),
                _ if ry >= 7 => c(t.accent_deep),
                _ => c(t.accent),
            };
            let cell =
                Rect::from_min_size(pos2(x0 + rx as f32 * px, y0 + ry as f32 * px), vec2(px, px));
            p.rect_filled(cell, 0.5, col);
        }
    }
    let ground_y = y0 + h + 2.0;
    p.hline(
        (x0 - 6.0)..=(x0 + w + 6.0),
        ground_y,
        Stroke::new(1.0, alpha(t.border_control, 0.35)),
    );
    if focused {
        let next = if blinking {
            std::time::Duration::from_millis(90)
        } else {
            std::time::Duration::from_secs_f32((4.65 - phase).max(0.1))
        };
        ui.ctx().request_repaint_after(next);
    }
}

/// A square button with a drawn icon.
pub(crate) fn icon_button(ui: &mut Ui, theme: Theme, which: Icon, label: &str) -> egui::Response {
    let t = colors(theme);
    let side = size::BUTTON_PRIMARY;
    let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let enabled = ui.is_enabled();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let g = &t.glass;
    let fill = if pressed {
        g.card_alpha * 3.4
    } else if resp.hovered() && enabled {
        g.card_alpha * 3.0
    } else {
        g.card_alpha * 1.8
    };
    let p = ui.painter();
    p.rect_filled(rect, radius::CONTROL, alpha(g.card, fill));
    p.rect_stroke(
        rect,
        radius::CONTROL,
        Stroke::new(1.0, alpha(t.border_control, 0.45)),
        egui::StrokeKind::Inside,
    );
    let ink = if enabled {
        c(t.text)
    } else {
        c(t.text_disabled)
    };
    let offset = if pressed {
        vec2(0.0, 1.0)
    } else {
        egui::Vec2::ZERO
    };
    icon(
        p,
        which,
        Rect::from_center_size(rect.center() + offset, vec2(16.0, 16.0)),
        ink,
    );
    if resp.has_focus() {
        focus_ring(ui, theme, rect, radius::CONTROL);
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
    .on_hover_text(label)
}

pub(crate) fn focus_ring(ui: &Ui, theme: Theme, rect: Rect, r: f32) {
    ui.painter().rect_stroke(
        rect.expand(size::FOCUS_OFFSET),
        r + size::FOCUS_OFFSET,
        Stroke::new(size::FOCUS_RING, c(colors(theme).accent_text)),
        egui::StrokeKind::Outside,
    );
}

pub(crate) fn primary_button(ui: &mut Ui, theme: Theme, label: &str) -> egui::Response {
    primary_button_wide(ui, theme, label, 0.0)
}

/// The primary action: ember glass, at least `min_width` wide.
pub(crate) fn primary_button_wide(
    ui: &mut Ui,
    theme: Theme,
    label: &str,
    min_width: f32,
) -> egui::Response {
    let t = colors(theme);
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), style::body_strong(), c(t.on_accent));
    let w = (galley.size().x + 2.0 * space::S4).max(min_width);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, size::BUTTON_PRIMARY), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let enabled = ui.is_enabled();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let fade = |col: Color32| {
        if enabled {
            col
        } else {
            col.gamma_multiply(0.45)
        }
    };
    let p = ui.painter();
    let fill = if (resp.hovered() || pressed) && enabled {
        t.accent_deep
    } else {
        t.accent
    };
    p.rect_filled(rect, radius::CONTROL, fade(c(fill)));
    // Glass: light along the top edge, the deeper ember along the bottom.
    if !pressed {
        p.hline(
            rect.x_range().shrink(radius::CONTROL),
            rect.min.y + 0.5,
            Stroke::new(1.0, fade(Color32::from_white_alpha(90))),
        );
    }
    p.hline(
        rect.x_range().shrink(radius::CONTROL),
        rect.max.y - 0.5,
        Stroke::new(1.0, fade(c(t.accent_deep))),
    );
    let shift = if pressed {
        vec2(0.0, 1.0)
    } else {
        egui::Vec2::ZERO
    };
    let pos = rect.center() - galley.size() / 2.0 + shift;
    p.galley(pos, galley, c(t.on_accent));
    if resp.has_focus() {
        focus_ring(ui, theme, rect, radius::CONTROL);
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

/// A kiwi slice in `r`: brown skin, green flesh, a pale core and a ring of
/// seeds (the website's support button draws the same one).
pub(crate) fn kiwi(p: &Painter, r: Rect) {
    let k = r.width() / 16.0;
    let o = r.center();
    let disc = |rad: f32, rgb: [u8; 3]| {
        p.circle_filled(o, rad * k, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    };
    disc(7.2, [0x7A, 0x5A, 0x35]);
    disc(6.3, [0x8D, 0xC0, 0x4A]);
    disc(4.6, [0xA8, 0xD0, 0x65]);
    p.add(egui::Shape::ellipse_filled(
        o,
        vec2(2.0 * k, 1.55 * k),
        Color32::from_rgb(0xF1, 0xF4, 0xD2),
    ));
    for i in 0..10 {
        let a = i as f32 * std::f32::consts::TAU / 10.0;
        let at = o + vec2(a.cos(), a.sin()) * 3.3 * k;
        p.circle_filled(at, 0.55 * k, Color32::from_rgb(0x2A, 0x26, 0x20));
    }
}

/// A button like the others with a kiwi before its label.
pub(crate) fn kiwi_button(ui: &mut Ui, label: &str) -> egui::Response {
    let icon_side = 16.0;
    let gap = space::S2;
    let pad = ui.spacing().button_padding;
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::TextStyle::Button.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let inner = vec2(
        icon_side + gap + galley.size().x,
        galley.size().y.max(icon_side),
    );
    let size = (inner + 2.0 * pad).max(vec2(0.0, ui.spacing().interact_size.y));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let v = ui.style().interact(&resp);
        let p = ui.painter();
        p.rect(
            rect.expand(v.expansion),
            v.corner_radius,
            v.weak_bg_fill,
            v.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let x = rect.min.x + pad.x;
        kiwi(
            p,
            Rect::from_min_size(
                pos2(x, rect.center().y - icon_side / 2.0),
                vec2(icon_side, icon_side),
            ),
        );
        let text_at = pos2(x + icon_side + gap, rect.center().y - galley.size().y / 2.0);
        p.galley(text_at, galley, v.text_color());
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Borderless secondary action button that stays quiet at rest and surfaces a
/// subtle glass pill on hover/press (reduces box-in-box clutter in action bars).
pub(crate) fn quiet_button(ui: &mut Ui, theme: Theme, label: &str) -> egui::Response {
    let t = colors(theme);
    let g = &t.glass;
    let enabled = ui.is_enabled();
    let tmp_galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), style::body(), c(t.text));
    let w = tmp_galley.size().x + 2.0 * space::S3;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, size::CONTROL), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let p = ui.painter();
    if pressed {
        p.rect_filled(rect, radius::CONTROL, alpha(g.card, g.chosen * 1.25));
    } else if hovered {
        p.rect_filled(rect, radius::CONTROL, alpha(g.card, g.chosen * 0.85));
        p.rect_stroke(
            rect,
            radius::CONTROL,
            Stroke::new(1.0, alpha(t.border_control, 0.25)),
            egui::StrokeKind::Inside,
        );
    }
    let ink = if !enabled {
        c(t.text_disabled)
    } else if hovered || pressed {
        c(t.text)
    } else {
        c(t.text_secondary)
    };
    let galley = p.layout_no_wrap(label.to_string(), style::body(), ink);
    let shift = if pressed {
        vec2(0.0, 1.0)
    } else {
        egui::Vec2::ZERO
    };
    p.galley(rect.center() - galley.size() / 2.0 + shift, galley, ink);
    if resp.has_focus() {
        focus_ring(ui, theme, rect, radius::CONTROL);
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

/// Shows `status.note` and, when `status.note_saved` matches it, an inline
/// "Show in folder" link that reveals the saved file in Explorer or Finder.
pub(crate) fn status_note(
    ui: &mut Ui,
    theme: Theme,
    status: &Status,
    actions: &mut Vec<UiAction>,
    wrap_small: bool,
) {
    let Some(note) = status.note.as_deref() else {
        return;
    };
    let t = colors(theme);
    let saved_path = status
        .note_saved
        .as_ref()
        .filter(|(for_note, _)| for_note == note)
        .map(|(_, p)| p);
    if wrap_small {
        let font = egui::TextStyle::Small.resolve(ui.style());
        let mut job = egui::text::LayoutJob::simple(
            note.to_string(),
            font,
            c(t.text_secondary),
            ui.available_width(),
        );
        // Three lines with the link: the sections are above it.
        job.wrap.max_rows = if saved_path.is_some() { 2 } else { 3 };
        ui.label(job).on_hover_text(note);
        if let Some(path) = saved_path {
            let text = RichText::new("Show in folder").small();
            let link = text_link(ui, text.color(c(t.accent_text)))
                .on_hover_text(path.display().to_string());
            if link.clicked() {
                actions.push(UiAction::RevealPath(path.clone()));
            }
        }
    } else {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(note).color(c(t.text_secondary))).truncate())
                .on_hover_text(note);
            if let Some(path) = saved_path {
                let text = RichText::new("Show in folder").color(c(t.accent_text));
                let link = text_link(ui, text).on_hover_text(path.display().to_string());
                if link.clicked() {
                    actions.push(UiAction::RevealPath(path.clone()));
                }
            }
        });
    }
}

/// Text to click, which a screen reader calls a link. (In one piece: each
/// line of a wrapped one would be a stop of its own.)
pub(crate) fn text_link(ui: &mut Ui, text: RichText) -> egui::Response {
    let name = text.text().to_string();
    let resp = ui.add(egui::Label::new(text).sense(Sense::click()).extend());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn hairline(ui: &mut Ui, color: crate::tokens::Rgb) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, c(color));
}

pub(crate) fn group(ui: &mut Ui, title: &str) {
    ui.add_space(space::S3);
    let ink = ui.visuals().widgets.noninteractive.fg_stroke.color;
    ui.label(
        RichText::new(title.to_uppercase())
            .font(style::label())
            .extra_letter_spacing(style::LABEL_SPACING)
            .color(ink),
    );
    ui.add_space(space::S2);
}

/// A time field's width: all of "00:00" with the field's margins.
pub(crate) const CLOCK_W: f32 = 76.0;

/// A text field whose text reaches the settings once it's done (focus
/// leaves, or Enter) and `valid` takes it: a half-typed value doesn't
/// change the settings, and the wallpaper, on every key. Returns the text
/// shown, which may still be wrong.
pub(crate) fn settled_text(
    ui: &mut Ui,
    name: &str,
    label: &str,
    value: &mut String,
    hint: &str,
    width: f32,
    valid: impl Fn(&str) -> bool,
) -> String {
    let id = egui::Id::unique(("settled-text", name));
    let mut text = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| value.clone());
    let r = ui
        .add(
            egui::TextEdit::singleline(&mut text)
                .id(id.with("edit"))
                .hint_text(hint)
                .desired_width(width),
        )
        .accessible_name(label);
    if r.lost_focus() && valid(&text) {
        value.clone_from(&text);
        ui.data_mut(|d| d.remove::<String>(id));
    } else if r.has_focus() || r.lost_focus() {
        // Being typed, or left wrong: kept here until it's right.
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    text
}

pub(crate) fn row(
    ui: &mut Ui,
    theme: Theme,
    name: &str,
    description: &str,
    control: impl FnOnce(&mut Ui),
) {
    let t = colors(theme);
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(name).font(style::body_medium())).id;
        // To a screen reader the row is a group by that name (one of several
        // "Open", a choice of "Light"), and a list or field in it has it too.
        ui.label_inputs_by(label, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.ctx().accesskit_node_builder(ui.unique_id(), |n| {
                    n.set_role(egui::accesskit::Role::Group);
                    n.push_labelled_by(label.accesskit_id());
                });
                control(ui);
            });
        });
    });
    // A setting that says it all in its name has no line under it.
    if !description.is_empty() {
        ui.label(RichText::new(description).color(c(t.text_secondary)));
    }
    ui.add_space(space::S4);
}

pub(crate) fn toggle(ui: &mut Ui, theme: Theme, on: &mut bool, label: &str) -> egui::Response {
    let t = colors(theme);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label));
    let k = ui.ctx().animate_bool_responsive(resp.id, *on);
    let enabled = ui.is_enabled();
    let fade = |col: Color32| {
        if enabled {
            col
        } else {
            col.gamma_multiply(0.4)
        }
    };
    let p = ui.painter();
    let off_fill = alpha(t.border_control, 0.28);
    let track = if *on { c(t.accent_deep) } else { off_fill };
    p.rect_filled(rect, 12.0, fade(track));
    if !*on {
        p.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0, fade(alpha(t.border_control, 0.9))),
            egui::StrokeKind::Inside,
        );
    }
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, k);
    let at = pos2(x, rect.center().y);
    p.circle_filled(
        at + vec2(0.0, 1.0),
        9.0,
        fade(Color32::from_black_alpha(50)),
    );
    p.circle_filled(at, 9.0, fade(Color32::WHITE));
    if resp.has_focus() {
        focus_ring(ui, theme, rect, 12.0);
    }
    resp
}

/// How many tiles `wide` fit side by side here, beside the scroll bar.
pub(crate) fn tile_columns(ui: &Ui, wide: f32) -> usize {
    let room = ui.available_width() - ui.spacing().scroll.allocated_width();
    ((room + space::S5) / (wide + space::S5)).floor().max(1.0) as usize
}

/// Tiles in whole columns. (A wrapped row would start one in whatever is
/// left at the end of a line, and it would hang off the window.)
pub(crate) fn tile_rows<T>(
    ui: &mut Ui,
    items: &[T],
    columns: usize,
    mut tile: impl FnMut(&mut Ui, &T),
) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::S5, space::S5);
        for row in items.chunks(columns) {
            ui.horizontal_top(|ui| row.iter().for_each(|item| tile(ui, item)));
        }
    });
}

/// Whether the keyboard is some control's, asked as a frame starts. A text
/// box that Enter ends, or a button it presses, has let go of the key's
/// meaning by the time the rest of the window looks: asked then, the same
/// Enter would also use the chosen wallpaper.
pub(crate) fn keys_taken(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some()
}

/// [`segmented`], or a drop-down list where the options don't fit beside
/// each other (four monitors, each with its size).
pub(crate) fn segmented_or_list<T: PartialEq + Copy>(
    ui: &mut Ui,
    theme: Theme,
    value: &mut T,
    options: &[(T, &str, bool)],
    id: &str,
) {
    let wide: f32 = options
        .iter()
        .map(|(_, label, _)| {
            let text = (*label).to_string();
            let g = ui
                .painter()
                .layout_no_wrap(text, style::body(), Color32::WHITE);
            g.size().x + 2.0 * space::S3
        })
        .sum();
    if wide + 6.0 <= ui.available_width() {
        segmented(ui, theme, value, options);
        return;
    }
    let shown = options.iter().find(|(v, _, _)| v == value);
    egui::ComboBox::from_id_salt(id)
        .selected_text(shown.map_or("", |(_, label, _)| label))
        .show_ui(ui, |ui| {
            for (v, label, _) in options.iter().filter(|(_, _, on)| *on) {
                ui.selectable_value(value, *v, *label);
            }
        });
}

pub(crate) fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    theme: Theme,
    value: &mut T,
    options: &[(T, &str, bool)],
) -> bool {
    let t = colors(theme);
    let g = &t.glass;
    let pad = space::S3;
    let galleys: Vec<_> = options
        .iter()
        .map(|(v, label, enabled)| {
            let ink = if *value == *v {
                t.text
            } else if *enabled {
                t.text_secondary
            } else {
                t.text_disabled
            };
            ui.painter()
                .layout_no_wrap((*label).to_string(), style::body(), c(ink))
        })
        .collect();
    let inner: f32 = galleys.iter().map(|g| g.size().x + 2.0 * pad).sum();
    // This control's own ids, whatever its labels: rows that read the same
    // (Live / Still frame, a monitor each) mustn't answer each other's clicks.
    let base = ui.next_auto_id();
    let (track, _) = ui.allocate_exact_size(vec2(inner + 6.0, size::CONTROL + 2.0), Sense::hover());
    let groove = match theme {
        Theme::Dark => Color32::from_black_alpha(80),
        Theme::Light => alpha(t.text, 0.06),
    };
    ui.painter()
        .rect_filled(track, radius::CONTROL + 1.0, groove);
    ui.painter().rect_stroke(
        track,
        radius::CONTROL + 1.0,
        Stroke::new(1.0, alpha(t.border_control, 0.35)),
        egui::StrokeKind::Inside,
    );
    let mut seg_spans = Vec::with_capacity(options.len());
    let mut rel_x = 3.0_f32;
    let mut active_span = None;
    for ((v, _, _), galley) in options.iter().zip(&galleys) {
        let w = galley.size().x + 2.0 * pad;
        if *value == *v {
            active_span = Some((rel_x, w));
        }
        seg_spans.push((rel_x, w));
        rel_x += w;
    }
    if let Some((target_rx, target_w)) = active_span {
        let anim_t = ui.style().animation_time;
        let rx = ui
            .ctx()
            .animate_value_with_time(base.with("seg-rx"), target_rx, anim_t);
        let rw = ui
            .ctx()
            .animate_value_with_time(base.with("seg-rw"), target_w, anim_t);
        let bead_rect = Rect::from_min_size(
            pos2(track.min.x + rx, track.min.y + 3.0),
            vec2(rw, track.height() - 6.0),
        );
        let bead = match theme {
            Theme::Dark => alpha(g.card, g.chosen * 1.2),
            Theme::Light => Color32::from_white_alpha(235),
        };
        let p = ui.painter();
        p.rect_filled(bead_rect, radius::CONTROL - 2.0, bead);
        p.hline(
            bead_rect.x_range().shrink(radius::CONTROL - 2.0),
            bead_rect.min.y + 0.5,
            Stroke::new(1.0, highlight(theme)),
        );
    }
    let mut changed = false;
    for (i, (((v, label, enabled), galley), (sx, sw))) in
        options.iter().zip(galleys).zip(seg_spans).enumerate()
    {
        let seg = Rect::from_min_size(
            pos2(track.min.x + sx, track.min.y + 3.0),
            vec2(sw, track.height() - 6.0),
        );
        let on = *value == *v;
        let sense = if *enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(seg, base.with(("segment", i, *label)), sense);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, *enabled, on, *label)
        });
        let p = ui.painter();
        if !on && resp.hovered() && *enabled {
            p.rect_filled(seg, radius::CONTROL - 2.0, alpha(g.card, g.chosen * 0.6));
        }
        p.galley(seg.center() - galley.size() / 2.0, galley, c(t.text));
        if resp.has_focus() {
            focus_ring(ui, theme, seg, radius::CONTROL - 2.0);
        }
        if resp.clicked() && !on && *enabled {
            *value = *v;
            changed = true;
        }
        if *enabled && !on {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
    changed
}
