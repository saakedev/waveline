//! Messages, and the questions that have to be answered first.

use super::parts::{big, chip, press, put, ring, size_of, text, told, warmth};
use crate::app::{App, Ask, Offer, Panel};
use crate::theme::{film, voice, Voice, BODY, INK, LABEL, SOFT, WHITE};
use egui::epaint::StrokeKind;
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};

/// Shows the message there is, and says how far down it reaches.
pub fn note(app: &mut App, ui: &Ui, screen: Rect) -> Option<f32> {
    let note = app.note.as_ref()?;
    // Under the top bar, where it covers neither the name of the song nor what is open beside it.
    let open = app.panel != Panel::None && screen.width() >= 760.0;
    let room = if open { super::panel::place(app, screen).left() } else { screen.width() };
    let name = match &note.offer {
        Some(Offer::Undo) => "Undo",
        Some(Offer::Show(_)) => "Show in folder",
        Some(Offer::Renew) => "Restart",
        Some(Offer::News) => "What's new",
        Some(Offer::Allow(_)) => "Open Settings",
        None => "",
    };
    let button = LABEL.job(name, WHITE);
    let more = if note.offer.is_some() { size_of(ui, button.clone()).x + 28.0 + 12.0 } else { 0.0 };
    let job = Voice { weight: 540.0, ..BODY }.wrapped(&note.text, INK, (room - 72.0 - more).clamp(120.0, 560.0));
    let words = size_of(ui, job.clone());
    let size = vec2(words.x + 36.0 + more - if note.offer.is_some() { 10.0 } else { 0.0 }, words.y + 24.0);
    let area = Rect::from_min_size(pos2(screen.left() + (room - size.x) / 2.0, screen.top() + 84.0), size);
    told(ui, area, "note", &note.text);
    ui.painter().rect_filled(area, 22.0, WHITE);
    put(ui, pos2(area.left() + 18.0, area.center().y), Align2::LEFT_CENTER, job);
    if let Some(offer) = note.offer.clone() {
        let place = Rect::from_center_size(pos2(area.right() - 8.0 - (more - 12.0) / 2.0, area.center().y), vec2(more - 12.0, 30.0));
        let response = press(ui, place, "offer", name);
        ui.painter().rect_filled(place, 15.0, INK.gamma_multiply(0.86 + 0.14 * warmth(ui, &response)));
        put(ui, place.center(), Align2::CENTER_CENTER, button);
        ring(ui, &response, 15.0);
        if response.clicked() {
            match offer {
                Offer::Undo => app.songs.queue.restore(),
                Offer::Show(file) => crate::here::clip::reveal(&file),
                Offer::Renew => app.wishes.push(crate::app::Wish::Renew),
                Offer::News => crate::here::open(&format!("{}/releases/latest", crate::app::HUB)),
                Offer::Allow(place) => crate::here::open(place),
            };
            app.note = None;
        }
    }
    Some(area.bottom())
}

/// While files are held over the window.
pub fn drop_here(app: &App, ui: &Ui, screen: Rect, now: Color32) {
    let area = screen.shrink(14.0);
    ui.painter().rect_filled(area, 28.0, Color32::from_black_alpha(170));
    ui.painter().rect_stroke(area, 28.0, Stroke::new(3.0, now), StrokeKind::Inside);
    let words = if app.panel == Panel::Queue { "Drop to add" } else { "Drop to play" };
    let size = (screen.width() * 0.08).clamp(40.0, 120.0);
    put(ui, screen.center(), Align2::CENTER_CENTER, voice(size, 600.0, 120.0, -0.05).job(words, WHITE));
}

/// Nothing behind a question can be reached, from the moment it is asked.
pub fn behind(ui: &Ui, screen: Rect) {
    ui.interact(screen, ui.scope_id().with("behind"), Sense::click_and_drag());
}

pub fn show(app: &mut App, ui: &Ui, screen: Rect, ask: Ask, now: Color32) {
    behind(ui, screen);
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(150));
    let (title, first, second, yes, no) = match ask {
        Ask::Dark(_) | Ask::Wall | Ask::Backdrop | Ask::Away(_) => (
            "Flashing lights",
            "This moves and changes colour fast, and a dark room makes that stronger. Waveline holds back flashing across the screen, but that can’t rule out a seizure in someone with photosensitive epilepsy, even someone who has never had one.",
            "Check with everyone in the room. If anyone feels dizzy or strange, look away and turn a light on.",
            match ask {
                Ask::Wall => "Show on another screen",
                Ask::Backdrop => "Show it on the desktop",
                Ask::Away(_) => "Switch it on",
                Ask::Dark(Some(_)) => "Start the trip",
                _ => "Start TV mode",
            },
            "Not now",
        ),
        Ask::Strobe => (
            "Hard flashing ahead",
            "With the strobe on, the whole screen blinks about nine times a second when the music is at its loudest. That can cause seizures in people with photosensitive epilepsy, including people who have never had one.",
            "Ask everyone in the room first. Keep a lamp on and sit back from the screen. If anyone feels strange, look away and switch it off.",
            "Keep it off",
            "Everyone is fine with it, switch it on",
        ),
    };
    let wide = 480f32.min(screen.width() - 32.0);
    let room = wide - 56.0;
    let body = Voice { line: 1.5, ..BODY };
    let high =
        28.0 + 36.0 + 20.0 + size_of(ui, body.wrapped(first, SOFT, room)).y + 20.0 + size_of(ui, body.wrapped(second, SOFT, room)).y + 24.0 + 56.0 + 28.0;
    let two = size_of(ui, crate::theme::LABEL.job(no, WHITE)).x + 26.0;
    let beside = size_of(ui, voice(18.0, 660.0, 106.0, 0.0).job(yes, INK)).x + 52.0 + 8.0 + two <= room;
    let area = Rect::from_center_size(screen.center(), vec2(wide, if beside { high } else { high + 48.0 }));
    super::parts::glow(ui, area.shrink(30.0), 28.0, 150.0, now.gamma_multiply(0.4));
    ui.painter().rect_filled(area, 28.0, Color32::from_rgb(14, 13, 13));
    ui.painter().rect_stroke(area, 28.0, Stroke::new(1.0, film(0.15)), StrokeKind::Inside);
    told(ui, area, "ask", &format!("{title}. {first} {second}"));
    let left = area.left() + 28.0;
    put(ui, pos2(left, area.top() + 28.0), Align2::LEFT_TOP, voice(32.0, 640.0, 114.0, -0.035).line(1.1).job(title, WHITE));
    let y = text(ui, pos2(left, area.top() + 84.0), room, body, SOFT, first);
    let y = text(ui, pos2(left, y + 20.0), room, body, SOFT, second) + 24.0;
    let accepted = big(ui, pos2(left, y), yes, now);
    let at = if beside { pos2(accepted.rect.right() + 8.0, y + 10.0) } else { pos2(left, y + 68.0) };
    let refused = chip(ui, at, None, no, false, now);
    match (ask, accepted.clicked(), refused.clicked()) {
        (Ask::Dark(trip), true, _) => {
            app.show.settings.warned = true;
            app.ask = None;
            app.go_dark(trip);
        }
        (Ask::Wall, true, _) => {
            app.show.settings.warned = true;
            app.ask = None;
            app.toggle_wall();
        }
        (Ask::Backdrop, true, _) => {
            app.show.settings.warned = true;
            app.ask = None;
            app.toggle_backdrop();
        }
        (Ask::Away(minutes), true, _) => {
            app.show.settings.warned = true;
            app.ask = None;
            app.set_away(Some(minutes));
        }
        (Ask::Strobe, _, true) => {
            app.show.strobe = true;
            app.ask = None;
        }
        (_, false, false) => {}
        _ => app.ask = None,
    }
}
