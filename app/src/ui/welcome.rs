//! The start: one line about what this is, and the ways to begin.

use super::edge_of;
use super::parts::{edge, glow, press, put, ring, row, shade, text, warmth};
use crate::app::{App, Panel, SPOTIFY};
use crate::icons::Icon;
use crate::sound::Source;
use crate::theme::{voice, BODY, FAINT, INK, SMALL, SOFT, WHITE};
use egui::{pos2, vec2, Align2, Color32, Rect, Ui};
use studio::queue::Kind;

pub fn show(app: &mut App, ui: &Ui, screen: Rect, now: Color32) {
    let edge_width = edge_of(screen);
    let small = screen.width() < 760.0;
    if small {
        shade(ui, screen, &[(0.15, 0.0), (0.38, 0.65), (0.7, 1.0), (1.0, 1.0)]);
    } else {
        shade(ui, screen, &[(0.48, 0.0), (0.7, 0.7), (0.96, 1.0), (1.0, 1.0)]);
    }
    let wide = if small { screen.width() - edge_width * 2.0 } else { (screen.width() * 0.3).clamp(300.0, 380.0) };
    let right = screen.right() - edge_width;
    let foot = screen.bottom() - 36.0;

    // From the bottom up.
    let fine = put(ui, pos2(right - wide + 16.0, foot), Align2::LEFT_BOTTOM, SMALL.wrapped("The sound never leaves this computer.", FAINT, wide - 32.0));
    // Songs from an earlier visit are still in the queue.
    let last = app.songs.queue.current().filter(|track| matches!(track.kind, Kind::File(_))).map(|track| format!("Play “{}”", track.title));
    let ways: [(Icon, &str, &str); 5] = [
        (Icon::Play, last.as_deref().unwrap_or("Play a demo"), ""),
        (Icon::File, "Open your music", ""),
        (Icon::Mic, "Use the microphone", ""),
        (Icon::App, "Another app", ""),
        (Icon::Loud, "Only Spotify", "Calls, games and videos stay out of it"),
    ];
    let mut y = fine.top() - 10.0;
    for (icon, name, about) in ways {
        let high = if about.is_empty() { 50.0 } else { 58.0 };
        let area = Rect::from_min_size(pos2(right - wide, y - high), vec2(wide, high));
        if row(ui, area, icon, name, about, false, now).clicked() {
            match icon {
                Icon::Mic => app.listen(Source::Microphone),
                Icon::App => app.open(Panel::Hear),
                Icon::File => app.choose(false),
                Icon::Play if last.is_some() => app.play_songs(),
                Icon::Play => app.play_demo(),
                _ => app.listen(Source::App(SPOTIFY.into())),
            }
        }
        y -= high + 2.0;
    }
    let first = Rect::from_min_size(pos2(right - wide, y - 6.0 - 78.0), vec2(wide, 78.0));
    let response = press(ui, first, "first", "Listen to this computer");
    let warm = warmth(ui, &response);
    let area = first.expand(2.0 * warm);
    glow(ui, area.shrink(10.0), 18.0, 70.0, now.gamma_multiply(0.5 + 0.3 * warm));
    ui.painter().rect_filled(area, 18.0, WHITE);
    Icon::Loud.paint(ui.painter(), pos2(area.left() + 30.0, area.center().y), 24.0, INK);
    put(
        ui,
        pos2(area.left() + 56.0, area.center().y + 3.0),
        Align2::LEFT_BOTTOM,
        voice(20.0, 680.0, 108.0, -0.02).line(1.3).cut("Listen to this computer", INK, wide - 66.0),
    );
    put(
        ui,
        pos2(area.left() + 56.0, area.center().y + 3.0),
        Align2::LEFT_TOP,
        voice(14.0, 420.0, 100.0, 0.0).cut("Spotify, YouTube, games: all of it", INK.gamma_multiply(0.74), wide - 66.0),
    );
    edge(ui, area, 18.0, now);
    ring(ui, &response, 18.0);
    if response.clicked() {
        app.listen(Source::Everything);
    }

    let left = screen.left() + edge_width;
    let room = if small { wide } else { right - wide - 40.0 - left };
    let about = "Play music in any app, and Waveline turns this computer’s sound into light as it happens.";
    let bottom = if small { first.top() - 22.0 } else { foot };
    let body = crate::theme::Voice { size: if small { 16.0 } else { 17.0 }, line: 1.5, ..BODY };
    let high = super::parts::size_of(ui, body.wrapped(about, SOFT, room.min(420.0))).y;
    text(ui, pos2(left, bottom - high), room.min(420.0), body, SOFT, about);
    let size = if small { (screen.width() * 0.145).clamp(30.0, 84.0).min(room / 6.7) } else { (screen.width() * 0.074).clamp(46.0, 140.0).min(room / 6.1) };
    let head = voice(size, 560.0, 118.0, -0.055).line(0.9);
    let from = pos2(left - size * 0.045, bottom - high - 22.0);
    let below = put(ui, from, Align2::LEFT_BOTTOM, head.job("you’re hearing.", WHITE));
    put(ui, pos2(from.x, below.top()), Align2::LEFT_BOTTOM, head.job("See what", WHITE));
}
