//! The small player: the picture, and what is needed most while the pointer is over it.

use super::faded;
use super::parts::{put, round, shade};
use crate::app::{App, Wish};
use crate::icons::Icon;
use crate::playing::Press;
use crate::theme::{voice, SOFT, WHITE};
use crate::MAC;
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui, ViewportCommand};

pub fn show(app: &mut App, ui: &mut Ui, screen: Rect, awake: f32, now: Color32) {
    // Everything that isn't a button moves it.
    let hold = ui.interact(screen, ui.scope_id().with("hold"), Sense::CLICK | Sense::DRAG);
    if hold.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if hold.double_clicked() {
        app.wishes.push(Wish::Small);
    }
    let heard = app.is_own() || app.is_on() && app.ear.has_volume();
    let turned = ui.input(|input| input.smooth_scroll_delta().y);
    if turned != 0.0 && heard {
        app.loud(app.show.settings.volume + f64::from(turned) / 600.0);
    }
    if awake <= 0.0 {
        return;
    }
    let on = app.on();
    faded(ui, awake, |ui| {
        shade(ui, screen, &[(0.0, 0.5), (0.3, 0.25), (0.55, 0.45), (1.0, 0.9)]);
        let edge = 14.0;
        for (i, (icon, name)) in [(Icon::Close, "Close"), (Icon::Out, "Large window")].into_iter().enumerate() {
            // The windows of a Mac are closed at their left.
            let from = 24.0 + i as f32 * 36.0;
            let x = if MAC { screen.left() + from } else { screen.right() - from };
            if round(ui, pos2(x, screen.top() + 24.0), 34.0, icon, name, false).clicked() {
                app.wishes.push(if i == 0 { Wish::Close } else { Wish::Small });
            }
        }
        let (title, detail) = on.as_ref().map_or(("Waveline", "Nothing is on"), |on| (on.title.as_str(), on.detail.as_str()));
        let room = screen.width() - edge * 2.0;
        let line = screen.bottom() - 30.0;
        put(ui, pos2(screen.left() + edge, line), Align2::LEFT_BOTTOM, voice(17.0, 620.0, 106.0, -0.01).cut(title, WHITE, room));
        put(ui, pos2(screen.left() + edge, line + 2.0), Align2::LEFT_TOP, voice(13.0, 440.0, 100.0, 0.0).cut(detail, SOFT, room));
        let song = on.as_ref().and_then(|on| on.song.as_ref());
        let middle = pos2(screen.center().x, screen.top() + (screen.height() - 40.0) / 2.0);
        if let Some(song) = song {
            let play = if song.playing { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
            for (i, ((icon, name), press)) in
                [((Icon::Back, "Previous song"), Press::Previous), (play, Press::Toggle), ((Icon::Next, "Next song"), Press::Next)].into_iter().enumerate()
            {
                if ![song.previous, song.toggles, song.next][i] {
                    continue;
                }
                let size = if i == 1 { 54.0 } else { 42.0 };
                if round(ui, middle + vec2((i as f32 - 1.0) * 58.0, 0.0), size, icon, name, false).clicked() {
                    app.press(press);
                }
            }
        }
        if heard && turned != 0.0 || ui.ctx().animate_bool_with_time(super::parts::id("louder"), turned != 0.0, 1.2) > 0.0 {
            let left = if MAC { screen.right() - edge - 90.0 } else { screen.left() + edge };
            let bar = Rect::from_min_size(pos2(left, screen.top() + 22.0), vec2(90.0, 4.0));
            ui.painter().rect_filled(bar, 2.0, crate::theme::film(0.25));
            ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * app.show.settings.volume as f32), 2.0, now);
        }
    });
}
