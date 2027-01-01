//! Messages, and the questions that have to be answered first.

use super::parts::{big, big_size, long_chip, long_chip_size, press, put, ring, size_of, text, told, warmth};
use crate::app::{App, Ask, Offer, Panel};
use crate::theme::{film, voice, Voice, BODY, INK, LABEL, SOFT, WHITE};
use egui::epaint::StrokeKind;
use egui::{pos2, vec2, Align2, Color32, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder};

/// Where a message `high` begins. What is open under it in a narrow window keeps its name and its way out: the message
/// stands above that, and at the foot of the window when there is no room above.
fn note_top(screen: Rect, high: f32, under: Option<f32>) -> f32 {
    let usual = screen.top() + 84.0;
    let above = under.map_or(usual, |under| usual.min(under - 8.0 - high));
    if above >= screen.top() + 62.0 {
        above
    } else {
        screen.bottom() - 20.0 - high
    }
}

/// Shows the message there is, and says how far down it reaches.
pub fn note(app: &mut App, ui: &Ui, screen: Rect) -> Option<f32> {
    let note = app.note.as_ref()?;
    // Under the top bar, where it covers neither the name of the song nor what is open beside it.
    let open = app.panel != Panel::None && screen.width() >= 760.0;
    let room = if open { super::panel::place(app, screen).left() } else { screen.width() };
    let name = match &note.offer {
        Some(Offer::Undo) => "Undo",
        Some(Offer::Show(_)) => "Show in folder",
        Some(Offer::Renew) => "Restart now",
        Some(Offer::News) => "What's new",
        Some(Offer::Allow(_)) => "Open Settings",
        None => "",
    };
    let button = LABEL.job(name, WHITE);
    let more = if note.offer.is_some() { size_of(ui, button.clone()).x + 28.0 + 12.0 } else { 0.0 };
    let job = Voice { weight: 540.0, ..BODY }.wrapped(&note.text, INK, (room - 72.0 - more).clamp(120.0, 560.0));
    let words = size_of(ui, job.clone());
    let size = vec2(words.x + 36.0 + more - if note.offer.is_some() { 10.0 } else { 0.0 }, words.y + 24.0);
    let under = (app.panel != Panel::None && !open).then(|| super::panel::place(app, screen).top());
    let area = Rect::from_min_size(pos2(screen.left() + (room - size.x) / 2.0, note_top(screen, size.y, under)), size);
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
    let words = if app.panel == Panel::Queue && (!app.is_on() || app.is_own()) { "Drop to add" } else { "Drop to play" };
    let size = (screen.width() * 0.08).clamp(40.0, 120.0);
    put(ui, screen.center(), Align2::CENTER_CENTER, voice(size, 600.0, 120.0, -0.05).job(words, WHITE));
}

/// Nothing behind a question can be reached, from the moment it is asked.
pub fn behind(ui: &Ui, screen: Rect) {
    ui.interact(screen, ui.scope_id().with("behind"), Sense::click_and_drag());
}

/// Where a question lies, and where its words are in it. `head` and `foot` are what stands over and under the words, and
/// both stay whole: the words get what is left of a low window.
fn sheet(screen: Rect, wide: f32, read: f32, head: f32, foot: f32) -> (Rect, Rect) {
    let high = (head + read + foot).min(screen.height() - 16.0);
    let area = Rect::from_center_size(screen.center(), vec2(wide, high));
    (area, Rect::from_min_max(pos2(area.left(), area.top() + head), pos2(area.right(), area.bottom() - foot)))
}

pub fn show(app: &mut App, ui: &mut Ui, screen: Rect, ask: Ask, now: Color32) {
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
    let edge = if wide < 400.0 { 20.0 } else { 28.0 };
    let room = wide - edge * 2.0;
    let body = Voice { line: 1.5, ..BODY };
    let head = |size: f32| voice(size, 640.0, 114.0, -0.035).line(1.1).job(title, WHITE);
    let size = 32.0 * (room / size_of(ui, head(32.0)).x).min(1.0);
    let read = size_of(ui, body.wrapped(first, SOFT, room)).y + 20.0 + size_of(ui, body.wrapped(second, SOFT, room)).y;
    let answers = [big_size(ui, yes, room), long_chip_size(ui, no, room)];
    let beside = answers[0].x + 8.0 + answers[1].x <= room;
    let foot = if beside { answers[0].y } else { answers[0].y + 12.0 + answers[1].y } + edge;
    let (area, words) = sheet(screen, wide, read, edge + 56.0, foot + 24.0);
    super::parts::glow(ui, area.shrink(30.0), 28.0, 150.0, now.gamma_multiply(0.4));
    ui.painter().rect_filled(area, 28.0, Color32::from_rgb(14, 13, 13));
    ui.painter().rect_stroke(area, 28.0, Stroke::new(1.0, film(0.15)), StrokeKind::Inside);
    told(ui, area, "ask", &format!("{title}. {first} {second}"));
    let left = area.left() + edge;
    put(ui, pos2(left, area.top() + edge), Align2::LEFT_TOP, head(size));
    // In a low window the words move and the answers stay.
    let mut part = ui.new_child(UiBuilder::new().max_rect(words.with_max_x(area.right() - 6.0)));
    ScrollArea::vertical().id_salt("ask").auto_shrink(false).show(&mut part, |ui| {
        let top = ui.max_rect().top();
        let y = text(ui, pos2(left, top), room, body, SOFT, first);
        let end = text(ui, pos2(left, y + 20.0), room, body, SOFT, second);
        ui.allocate_rect(Rect::from_min_max(pos2(left, top), pos2(left + room, end)), Sense::hover());
    });
    if read > words.height() + 1.0 {
        ui.painter().hline(left..=left + room, words.bottom(), Stroke::new(1.0, film(0.15)));
    }
    let y = area.bottom() - foot;
    let accepted = big(ui, pos2(left, y), yes, room, now);
    let at = if beside { pos2(accepted.rect.right() + 8.0, y + (answers[0].y - answers[1].y) / 2.0) } else { pos2(left, accepted.rect.bottom() + 12.0) };
    let refused = long_chip(ui, at, no, room, now);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_never_leaves_the_window() {
        for size in [vec2(380.0, 480.0), vec2(320.0, 640.0), vec2(900.0, 480.0), vec2(1100.0, 700.0)] {
            let screen = Rect::from_min_size(pos2(0.0, 0.0), size);
            let (area, words) = sheet(screen, 480f32.min(size.x - 32.0), 420.0, 76.0, 150.0);
            assert!(screen.contains_rect(area), "{size:?}: {area:?}");
            // The answers stand under the words, and both are in it.
            assert_eq!(words.bottom() + 150.0, area.bottom());
            assert!(words.height() > 100.0, "{size:?}: {words:?}");
        }
    }

    #[test]
    fn a_message_leaves_the_head_of_a_panel_free() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(380.0, 480.0));
        assert_eq!(note_top(screen, 44.0, None), 84.0);
        assert_eq!(note_top(screen, 44.0, Some(115.0)), 63.0);
        // Three lines do not fit above it.
        assert_eq!(note_top(screen, 84.0, Some(115.0)), 376.0);
        assert_eq!(note_top(screen.with_max_y(900.0), 44.0, Some(216.0)), 84.0);
    }

    #[test]
    fn a_high_window_shows_all_of_a_question_at_once() {
        let (area, words) = sheet(Rect::from_min_size(pos2(0.0, 0.0), vec2(1100.0, 700.0)), 480.0, 300.0, 84.0, 108.0);
        assert_eq!((area.height(), words.height()), (492.0, 300.0));
    }
}
