//! The top of the window: the mark, the name, and the buttons that move and close it. There is no title bar.

use super::parts::{chip, hint, press, press_on, put, ring, round, size_of, warmth};
use super::{edge_of, Face};
use crate::app::{App, Panel, Wish};
use crate::icons::Icon;
use crate::theme::{film, mix_light, voice, BODY, LABEL, SOFT, WHITE};
use crate::{MAC, WEB};
use egui::epaint::{ColorMode, PathStroke, StrokeKind};
use egui::{pos2, vec2, Align2, Color32, PointerButton, Pos2, Rect, Sense, Shape, Ui, Vec2, ViewportCommand};
use std::f32::consts::TAU;
use std::sync::Arc;

const STEPS: usize = 96;
/// How far below the top of the window the name stands, and everything beside it.
pub const LINE: f32 = 38.0;

/// The planet's edge, lit from behind. It never stands still: at rest it turns slowly, and with music it gives way to the sound.
pub struct Mark {
    swell: f32,
    turn: f32,
}

impl Default for Mark {
    fn default() -> Self {
        Self { swell: 1.0, turn: 0.0 }
    }
}

impl Mark {
    fn show(&mut self, app: &App, ui: &Ui, area: Rect) {
        let frame = &app.frame;
        let (dt, level, kick) = (frame.dt as f32, frame.level as f32, frame.kick as f32);
        let aim = if frame.signal { 0.7 + level * 1.1 + kick * 0.7 } else { 1.0 };
        self.swell += (aim - self.swell) * if aim > self.swell { 0.3 } else { 0.07 };
        self.turn += dt * if frame.signal { 0.6 + level * 1.8 } else { 0.5 };
        let points: Vec<Pos2> = (0..STEPS)
            .map(|i| {
                let a = i as f32 / STEPS as f32 * TAU;
                let turn = self.turn;
                let bend = (a * 3.0 + turn).sin() * 0.5 + (a * 2.0 - 1.1 + turn * 0.7).sin() * 0.35 + (a * 5.0 + 2.0 - turn * 0.5).sin() * 0.18;
                let push = if frame.signal { frame.spectrum[((1.0 - (a / 2.0).cos().abs()) * 50.0) as usize] * 0.09 } else { 0.0 };
                let r = 33.0 / 80.0 * area.width() * (1.0 + 0.13 * self.swell * bend + push);
                area.center() + Vec2::angled(a) * r
            })
            .collect();
        let unit = area.width() / 80.0;
        for (wide, strength) in [(15.0, 0.1), (11.0, 0.14), (7.5, 0.24), (4.6, 1.0)] {
            let turn = self.turn;
            let light = move |_: Rect, at: Pos2| {
                // The light goes round as well, half as fast.
                let way = Vec2::angled(1.026 + turn * 0.5) * 77.0 * unit;
                let from = area.center() - way / 2.0;
                mix_light(((at - from).dot(way) / way.length_sq()).clamp(0.0, 1.0)).gamma_multiply(strength)
            };
            ui.painter()
                .add(Shape::closed_line(points.clone(), PathStroke { width: wide * unit, color: ColorMode::UV(Arc::new(light)), kind: StrokeKind::Middle }));
        }
    }
}

pub fn show(face: &mut Face, app: &mut App, ui: &mut Ui, screen: Rect) {
    let edge = edge_of(screen);
    let bar = Rect::from_min_size(screen.min, vec2(screen.width(), 64.0));
    if !WEB {
        // Everything between the buttons moves the window.
        let hold = ui.interact(bar, ui.scope_id().with("bar"), Sense::CLICK | Sense::DRAG);
        if hold.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if hold.double_clicked() {
            if MAC {
                app.wishes.push(Wish::Bar);
            } else {
                maximize(ui);
            }
        }
    }
    // The three buttons a Mac puts on a window come first, and the mark keeps clear of them.
    let left = (screen.left() + edge).max(app.home.lights + 12.0);
    let mark = Rect::from_center_size(pos2(left + 24.0, LINE), Vec2::splat(54.0));
    face.mark.show(app, ui, mark);
    // A page has no window, and a Mac brings the buttons for one itself.
    let own = !WEB && !MAC;
    // Where the buttons of the window stand on the right, the narrowest window has no room for the name beside
    // Settings. The mark stays.
    let mut name = mark;
    if !own || screen.width() >= 420.0 {
        name = mark.union(put(ui, pos2(mark.right() + 10.0, LINE), Align2::LEFT_CENTER, voice(25.0, 640.0, 112.0, -0.02).job("Waveline", WHITE)));
    }
    // The name leads back to the start, as it does on every other page. While nobody sees it, a tap only brings it back.
    if WEB && app.is_on() {
        let response = press(ui, name, "home", "Main menu");
        ring(ui, &response, 16.0);
        hint(ui, &response, "Main menu");
        if response.clicked() && (face.awake() > 0.5 || !response.clicked_by(PointerButton::Primary)) {
            app.wishes.push(Wish::Home);
        }
    }

    let mut x = screen.right();
    let buttons = [(Icon::Close, "Close"), (Icon::Maximize, "Maximize or restore"), (Icon::Minimize, "Minimize")];
    if !own {
        x += 36.0 - edge - 22.0;
    }
    for (icon, name) in buttons.into_iter().filter(|_| own) {
        let area = Rect::from_min_size(pos2(x - 46.0, screen.top()), vec2(46.0, 38.0));
        let response = press(ui, area, name, name);
        let warm = warmth(ui, &response);
        let behind = if icon == Icon::Close { Color32::from_rgb(196, 43, 28).gamma_multiply(warm) } else { film(0.1 * warm) };
        ui.painter().rect_filled(area, 0.0, behind);
        icon.paint(ui.painter(), area.center(), 17.0, super::parts::mix(SOFT, WHITE, warm));
        if response.clicked() {
            match icon {
                Icon::Close => app.wishes.push(Wish::Close),
                Icon::Minimize => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                _ => maximize(ui),
            }
        }
        x -= 46.0;
    }
    let open = matches!(app.panel, Panel::Settings | Panel::Keys);
    // Written out where there is room. Beside the start of the page there are other buttons.
    let pressed = if screen.width() >= 760.0 && (!WEB || app.is_on()) {
        let words = LABEL.job("Settings", WHITE);
        let area = Rect::from_min_size(pos2(x - 14.0 - 52.0 - size_of(ui, words).x, 18.0), vec2(size_of(ui, LABEL.job("Settings", WHITE)).x + 52.0, 40.0));
        let response = press_on(ui, area, "settings", "Settings", open);
        let warm = warmth(ui, &response).max(if open { 1.0 } else { 0.0 });
        ui.painter().rect_filled(area, 20.0, film(0.1 * warm));
        let colour = super::parts::mix(SOFT, WHITE, warm);
        Icon::Settings.paint(ui.painter(), pos2(area.left() + 22.0, area.center().y), 21.0, colour);
        put(ui, pos2(area.left() + 38.0, area.center().y), Align2::LEFT_CENTER, LABEL.job("Settings", colour));
        super::parts::edge(ui, area, 20.0, face.now);
        ring(ui, &response, 20.0);
        response.clicked()
    } else {
        round(ui, pos2(x - 36.0, LINE), 44.0, Icon::Settings, "Settings", open).clicked()
    };
    if pressed {
        app.panel = if open { Panel::None } else { Panel::Settings };
    }
}

fn maximize(ui: &Ui) {
    let large = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!large));
}

/// What was just picked in TV mode, large enough for a couch and gone again soon. It stands under the keys.
pub fn named(app: &App, ui: &mut Ui, screen: Rect) {
    const STAYS: f32 = 2.4;
    let Some((name, since)) = &app.named else { return };
    let age = since.elapsed().as_secs_f32();
    if age > STAYS {
        return;
    }
    let size = (screen.width() * 0.028).clamp(24.0, 76.0);
    super::faded(ui, (age / 0.25).min((STAYS - age) / 0.6).clamp(0.0, 1.0), |ui| {
        put(ui, pos2(screen.left() + edge_of(screen), screen.top() + 84.0), Align2::LEFT_TOP, crate::theme::voice(size, 600.0, 110.0, -0.02).job(name, WHITE));
    });
}

/// In TV mode the picture is alone. A nudge of the mouse shows the way out for a moment.
pub fn tv(app: &mut App, ui: &Ui, screen: Rect, now: Color32) {
    let edge = edge_of(screen);
    let y = screen.top() + 42.0;
    let mut words = "← → scene     ↑ ↓ skin     Enter play or pause".to_string();
    if let Some(left) = app.show.trip() {
        words = format!("{words}     {left} min of the trip left");
    }
    let size = (screen.width() * 0.016).clamp(16.0, 44.0);
    let voice = crate::theme::Voice { size, ..BODY };
    let wide = super::parts::size_of(ui, crate::theme::LABEL.job("Leave TV mode", WHITE)).x + 26.0;
    // Where there is no room beside the way out, the keys stand under it.
    let left = screen.left() + edge;
    if super::parts::size_of(ui, voice.job(&words, SOFT)).x + 24.0 <= screen.width() - edge * 2.0 - wide {
        put(ui, pos2(left, y), Align2::LEFT_CENTER, voice.job(&words, SOFT));
    } else {
        put(ui, pos2(left, y + 34.0), Align2::LEFT_TOP, voice.line(1.5).wrapped(&words, SOFT, screen.width() - edge * 2.0));
    }
    if chip(ui, pos2(screen.right() - edge - wide, y - 18.0), None, "Leave TV mode", false, now).clicked() {
        app.go_light();
        app.wishes.push(Wish::FullScreen(false));
    }
}
