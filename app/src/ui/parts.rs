//! The pieces every part of the window is made of. Places are worked out by hand, the way a poster is laid out.

use crate::icons::Icon;
use crate::theme::{self, film, sample, voice, Voice, BODY, FAINT, INK, LABEL, SOFT, WHITE};
use egui::epaint::{ColorMode, PathStroke, RectShape, StrokeKind};
use egui::text::LayoutJob;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Id, Mesh, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo};
use stage::lights::Stops;
use std::sync::Arc;
pub use studio::queue::clock;

/// Anything that can be pressed: with the pointer, or with Space and Enter once Tab has reached it.
pub fn press(ui: &Ui, area: Rect, id: impl egui::AsIdSalt, name: &str) -> Response {
    let response = ui.interact(area, ui.scope_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    response
}

/// Says for a screen reader what is drawn here.
pub fn told(ui: &Ui, area: Rect, id: impl egui::AsIdSalt, words: &str) {
    ui.interact(area, ui.scope_id().with(("told", id)), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
}

/// Says that a button is one of two states as well.
pub fn press_on(ui: &Ui, area: Rect, id: impl egui::AsIdSalt, name: &str, on: bool) -> Response {
    let response = ui.interact(area, ui.scope_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
    response
}

/// How far a pointer resting on it has lit it up, 0 to 1.
pub fn warmth(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(response.id, response.hovered(), 0.16)
}

/// What a sign without words means, for a pointer that rests on it or for Tab.
pub fn hint(ui: &Ui, response: &Response, name: &str) {
    let rests = response.hovered() && ui.input(|input| input.pointer.time_since_last_movement()) > 0.35;
    let shown = ui.ctx().animate_bool_with_time(response.id.with("hint"), rests || response.has_focus(), 0.12);
    if shown <= 0.0 {
        return;
    }
    let layer = egui::LayerId::new(egui::Order::Tooltip, response.id.with("hint"));
    let painter = ui.ctx().layer_painter(layer);
    let galley = painter.layout_job(voice(13.0, 520.0, 100.0, 0.0).job(name, INK));
    let (size, screen) = (galley.size() + vec2(20.0, 12.0), ui.ctx().content_rect());
    let (at, above) = (response.rect.center(), response.rect.top() - 8.0 - size.y);
    let top = if above > screen.top() + 4.0 { above } else { response.rect.bottom() + 8.0 };
    let left = (at.x - size.x / 2.0).clamp(screen.left() + 6.0, (screen.right() - 6.0 - size.x).max(screen.left() + 6.0));
    let area = Rect::from_min_size(pos2(left, top), size);
    painter.rect_filled(area, size.y / 2.0, WHITE.gamma_multiply(shown));
    painter.galley_with_override_text_color(area.min + vec2(10.0, 6.0), galley, INK.gamma_multiply(shown));
}

/// The ring around whatever Tab has reached.
pub fn ring(ui: &Ui, response: &Response, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect.expand(3.0), radius + 3.0, Stroke::new(2.0, WHITE), StrokeKind::Middle);
    }
}

/// The pointer carries a small light: the edges of nearby controls catch it.
pub fn edge(ui: &Ui, area: Rect, radius: f32, now: Color32) {
    let Some(pointer) = ui.ctx().pointer_hover_pos().filter(|pointer| area.distance_to_pos(*pointer) < 110.0) else { return };
    let inside = area.shrink(0.75);
    let points = rounded(inside, radius - 0.75);
    let light = move |_: Rect, at: Pos2| now.gamma_multiply((1.0 - at.distance(pointer) / 112.0).max(0.0));
    ui.painter().add(Shape::closed_line(points, PathStroke { width: 1.5, color: ColorMode::UV(Arc::new(light)), kind: StrokeKind::Middle }));
}

/// The outline of a rounded box in short pieces, so that a colour can change along it.
fn rounded(area: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(area.width() / 2.0).min(area.height() / 2.0);
    let corners = [
        (area.right_top(), vec2(-1.0, 1.0), -90f32),
        (area.right_bottom(), vec2(-1.0, -1.0), 0.0),
        (area.left_bottom(), vec2(1.0, -1.0), 90.0),
        (area.left_top(), vec2(1.0, 1.0), 180.0),
    ];
    let mut points: Vec<Pos2> = vec![];
    for (corner, inward, from) in corners {
        let middle = corner + inward * radius;
        for step in 0..=8 {
            let angle = (from + 90.0 * step as f32 / 8.0).to_radians();
            points.push(middle + Vec2::angled(angle) * radius);
        }
    }
    let mut fine = vec![];
    for (i, from) in points.iter().enumerate() {
        let to = points[(i + 1) % points.len()];
        let pieces = (from.distance(to) / 12.0).ceil().max(1.0) as usize;
        fine.extend((0..pieces).map(|piece| from.lerp(to, piece as f32 / pieces as f32)));
    }
    fine
}

/// Puts words somewhere and says how much room they took.
pub fn put(ui: &Ui, at: Pos2, hold: Align2, job: LayoutJob) -> Rect {
    let galley = ui.painter().layout_job(job);
    let area = hold.anchor_size(at, galley.size());
    ui.painter().galley(area.min, galley, WHITE);
    area
}

pub fn size_of(ui: &Ui, job: LayoutJob) -> Vec2 {
    ui.painter().layout_job(job).size()
}

/// A soft light around something, `reach` far.
pub fn glow(ui: &Ui, area: Rect, radius: f32, reach: f32, colour: Color32) {
    ui.painter().add(RectShape::filled(area, radius, colour).with_blur_width(reach));
}

/// From one strength of black to another, down a box.
pub fn shade(ui: &Ui, area: Rect, steps: &[(f32, f32)]) {
    let mut mesh = Mesh::default();
    for (at, dark) in steps {
        let y = area.top() + area.height() * at;
        let black = Color32::from_black_alpha((dark * 255.0) as u8);
        mesh.colored_vertex(pos2(area.left(), y), black);
        mesh.colored_vertex(pos2(area.right(), y), black);
    }
    for i in 0..steps.len() as u32 - 1 {
        let i = i * 2;
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    ui.painter().add(mesh);
}

/// A round button with a sign on it.
pub fn round(ui: &Ui, middle: Pos2, size: f32, icon: Icon, name: &str, on: bool) -> Response {
    let area = Rect::from_center_size(middle, Vec2::splat(size));
    let response = press_on(ui, area, ("round", name), name, on);
    let warm = warmth(ui, &response).max(if on { 1.0 } else { 0.0 });
    ui.painter().circle_filled(middle, size / 2.0, film(0.1 * warm));
    icon.paint(ui.painter(), middle, size * 0.545, mix(SOFT, WHITE, warm));
    ring(ui, &response, size / 2.0);
    hint(ui, &response, name);
    response
}

pub fn mix(from: Color32, to: Color32, part: f32) -> Color32 {
    from.lerp_to_gamma(to, part)
}

/// A small pill. `on` fills it with light. Says where it ended.
pub fn chip(ui: &Ui, at: Pos2, icon: Option<Icon>, text: &str, on: bool, now: Color32) -> Response {
    let words = LABEL.job(text, if on { INK } else { WHITE });
    let room = size_of(ui, words.clone());
    let sign = if icon.is_some() { 21.0 } else { 0.0 };
    let area = Rect::from_min_size(at, vec2(room.x + 26.0 + sign, 36.0));
    let response = press_on(ui, area, ("chip", text), text, on);
    let warm = warmth(ui, &response);
    ui.painter().rect_filled(area, 18.0, if on { WHITE } else { film(0.1 + 0.08 * warm) });
    if let Some(icon) = icon {
        icon.paint(ui.painter(), pos2(area.left() + 19.0, area.center().y), 18.0, if on { INK } else { WHITE });
    }
    put(ui, pos2(area.left() + 13.0 + sign, area.center().y), Align2::LEFT_CENTER, words);
    edge(ui, area, 18.0, now);
    ring(ui, &response, 18.0);
    response
}

/// Pills beside each other, on as many lines as they need. Says which was pressed and where the lines ended.
pub fn chips(ui: &Ui, area: Rect, all: &[(&str, bool)], now: Color32) -> (Option<usize>, f32) {
    let all: Vec<_> = all.iter().map(|(text, on)| (None, *text, *on)).collect();
    signs(ui, area, &all, now)
}

/// How many lines [`chips`] would take.
pub fn lines(ui: &Ui, room: f32, all: &[(&str, bool)]) -> usize {
    let (mut x, mut lines) = (0.0, 1);
    for (text, _) in all {
        let wide = size_of(ui, LABEL.job(text, WHITE)).x + 26.0;
        if x > 0.0 && x + wide > room {
            (x, lines) = (0.0, lines + 1);
        }
        x += wide + 8.0;
    }
    lines
}

/// The same, with a sign in front of the words of some.
pub fn signs(ui: &Ui, area: Rect, all: &[(Option<Icon>, &str, bool)], now: Color32) -> (Option<usize>, f32) {
    let (mut at, mut pressed) = (area.min, None);
    for (i, (icon, text, on)) in all.iter().enumerate() {
        let wide = size_of(ui, LABEL.job(text, WHITE)).x + 26.0 + if icon.is_some() { 21.0 } else { 0.0 };
        if at.x > area.left() && at.x + wide > area.right() {
            at = pos2(area.left(), at.y + 44.0);
        }
        if chip(ui, at, *icon, text, *on, now).clicked() {
            pressed = Some(i);
        }
        at.x += wide + 8.0;
    }
    (pressed, at.y + 36.0)
}

/// One of a few, in one long pill. Says which was pressed and where it begins.
pub fn choice(ui: &Ui, right: Pos2, name: &str, all: &[(&str, bool)]) -> (Option<usize>, f32) {
    let widths: Vec<f32> = all.iter().map(|(text, _)| size_of(ui, LABEL.job(text, WHITE)).x + 26.0).collect();
    let area = Rect::from_min_size(right - vec2(widths.iter().sum(), 17.0), vec2(widths.iter().sum(), 34.0));
    ui.painter().rect_filled(area, 17.0, film(0.1));
    let (mut x, mut pressed) = (area.left(), None);
    for (i, (text, on)) in all.iter().enumerate() {
        let part = Rect::from_min_size(pos2(x, area.top()), vec2(widths[i], 34.0));
        let response = press_on(ui, part, ("choice", name, text), &format!("{name}: {text}"), *on);
        if *on {
            ui.painter().rect_filled(part, 17.0, WHITE);
        }
        let colour = if *on { INK } else { mix(SOFT, WHITE, warmth(ui, &response)) };
        put(ui, part.center(), Align2::CENTER_CENTER, LABEL.job(text, colour));
        ring(ui, &response, 17.0);
        if response.clicked() {
            pressed = Some(i);
        }
        x += widths[i];
    }
    (pressed, area.left())
}

/// A line with a knob on it, 0 to 1. Gives the new place while somebody moves it.
pub fn slider(ui: &Ui, area: Rect, name: &str, value: f64) -> Option<f64> {
    let id = ui.scope_id().with(("slider", name));
    let response = ui.interact(area, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::slider(true, value, name));
    let line = Rect::from_center_size(area.center(), vec2(area.width() - 14.0, 3.0));
    let knob = pos2(line.left() + line.width() * value as f32, line.center().y);
    ui.painter().rect_filled(line, 1.5, film(0.15));
    ui.painter().rect_filled(Rect::from_min_max(line.min, pos2(knob.x, line.bottom())), 1.5, WHITE);
    ui.painter().circle_filled(knob, 7.0, WHITE);
    ring(ui, &response, 8.0);
    if response.has_focus() {
        // The arrows belong to it for as long as it is the one that is meant.
        ui.memory_mut(|memory| memory.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
        let by = ui.input(|input| {
            input.num_presses(egui::Key::ArrowRight) as i32 + input.num_presses(egui::Key::ArrowUp) as i32
                - input.num_presses(egui::Key::ArrowLeft) as i32
                - input.num_presses(egui::Key::ArrowDown) as i32
        });
        if by != 0 {
            return Some((value + f64::from(by) * 0.05).clamp(0.0, 1.0));
        }
    }
    let held = response.dragged() || response.clicked();
    response.interact_pointer_pos().filter(|_| held).map(|pointer| f64::from((pointer.x - line.left()) / line.width()).clamp(0.0, 1.0))
}

/// The light made for something: five colours running into each other.
pub fn rainbow(ui: &Ui, area: Rect, radius: f32, stops: &Stops) {
    // Rounded ends first, then the middle over them.
    let (first, last) = (sample(stops, 0.0), sample(stops, 1.0));
    let (left, right) =
        (Rect::from_min_size(area.min, vec2(radius * 2.0, area.height())), Rect::from_min_max(area.max - vec2(radius * 2.0, area.height()), area.max));
    let round = radius as u8;
    ui.painter().rect_filled(left, CornerRadius { nw: round, sw: round, ..CornerRadius::ZERO }, first);
    ui.painter().rect_filled(right, CornerRadius { ne: round, se: round, ..CornerRadius::ZERO }, last);
    let mut mesh = Mesh::default();
    let (from, to) = (area.left() + radius, area.right() - radius);
    for i in 0..=24u32 {
        let part = i as f32 / 24.0;
        let colour = sample(stops, f64::from(part));
        let x = from + (to - from) * part;
        mesh.colored_vertex(pos2(x, area.top()), colour);
        mesh.colored_vertex(pos2(x, area.bottom()), colour);
        if i > 0 {
            let at = i * 2;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    ui.painter().add(mesh);
}

/// One of the ways to begin, or a row in a list: a sign, a name and a word about it.
pub fn row(ui: &Ui, area: Rect, icon: Icon, name: &str, about: &str, on: bool, now: Color32) -> Response {
    row_as(ui, area, name, icon, name, about, on, now)
}

/// The same for a list in which two can have the same name.
#[allow(clippy::too_many_arguments)]
pub fn row_as(ui: &Ui, area: Rect, id: &str, icon: Icon, name: &str, about: &str, on: bool, now: Color32) -> Response {
    let response = press_on(ui, area, ("row", id), name, on);
    let warm = warmth(ui, &response);
    ui.painter().rect_filled(area, 14.0, if on { WHITE } else { film(0.07 * warm) });
    let (words, faint) = if on { (INK, INK.gamma_multiply(0.7)) } else { (mix(SOFT, WHITE, warm), FAINT) };
    icon.paint(ui.painter(), pos2(area.left() + 28.0, area.center().y), 24.0, words);
    let (left, room) = (area.left() + 54.0, area.width() - 68.0);
    let strong = voice(16.0, 560.0, 100.0, 0.0);
    if about.is_empty() {
        put(ui, pos2(left, area.center().y), Align2::LEFT_CENTER, strong.cut(name, words, room));
    } else {
        put(ui, pos2(left, area.center().y + 1.0), Align2::LEFT_BOTTOM, strong.line(1.25).cut(name, words, room));
        put(ui, pos2(left, area.center().y + 1.0), Align2::LEFT_TOP, voice(13.0, 420.0, 100.0, 0.0).line(1.3).cut(about, faint, room));
    }
    edge(ui, area, 14.0, now);
    ring(ui, &response, 14.0);
    response
}

/// What stands on [`big`], as large as the room lets it be.
fn big_words(ui: &Ui, text: &str, room: f32) -> LayoutJob {
    let words = |size: f32| voice(size, 660.0, 106.0, 0.0).job(text, INK);
    let wide = size_of(ui, words(18.0)).x;
    words(18.0 * ((room - 40.0) / wide).clamp(0.7, 1.0))
}

pub fn big_size(ui: &Ui, text: &str, room: f32) -> Vec2 {
    vec2((size_of(ui, big_words(ui, text, room)).x + 52.0).min(room), 56.0)
}

/// The one button that matters most in its place.
pub fn big(ui: &Ui, at: Pos2, text: &str, room: f32, now: Color32) -> Response {
    let area = Rect::from_min_size(at, big_size(ui, text, room));
    let response = press(ui, area, ("big", text), text);
    glow(ui, area.shrink(8.0), 28.0, 46.0, now.gamma_multiply(0.45 + 0.25 * warmth(ui, &response)));
    ui.painter().rect_filled(area, 28.0, WHITE);
    put(ui, area.center(), Align2::CENTER_CENTER, big_words(ui, text, room));
    ring(ui, &response, 28.0);
    response
}

pub fn long_chip_size(ui: &Ui, text: &str, room: f32) -> Vec2 {
    let words = size_of(ui, LABEL.wrapped(text, WHITE, room - 26.0));
    vec2(words.x + 26.0, (words.y + 16.0).max(36.0))
}

/// A pill for words that may need a second line.
pub fn long_chip(ui: &Ui, at: Pos2, text: &str, room: f32, now: Color32) -> Response {
    let area = Rect::from_min_size(at, long_chip_size(ui, text, room));
    let response = press(ui, area, ("chip", text), text);
    ui.painter().rect_filled(area, 18.0, film(0.1 + 0.08 * warmth(ui, &response)));
    put(ui, pos2(area.left() + 13.0, area.center().y), Align2::LEFT_CENTER, LABEL.wrapped(text, WHITE, room - 26.0));
    edge(ui, area, 18.0, now);
    ring(ui, &response, 18.0);
    response
}

/// Somewhere to read: paragraphs under each other. Says where they ended.
pub fn text(ui: &Ui, at: Pos2, room: f32, voice: Voice, colour: Color32, words: &str) -> f32 {
    put(ui, at, Align2::LEFT_TOP, voice.wrapped(words, colour, room)).bottom()
}

pub fn heading(ui: &Ui, at: Pos2, words: &str) -> f32 {
    put(ui, at, Align2::LEFT_TOP, Voice { size: 15.0, weight: 600.0, ..BODY }.job(words, WHITE)).bottom()
}

/// A tint of the music for whatever is on.
pub fn tint(stops: &Stops, centre: f64) -> Color32 {
    theme::sample(stops, centre)
}

pub fn id(name: &'static str) -> Id {
    Id::unique(name)
}
