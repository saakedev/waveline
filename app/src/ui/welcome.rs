//! The start: one line about what this is, and the ways to begin.

use super::edge_of;
use super::parts::{chips, edge, glow, id, lines, press, put, ring, row, shade, text, warmth};
use super::top::LINE;
use crate::app::{App, Panel, SPOTIFY};
use crate::icons::Icon;
use crate::sound::Source;
use crate::theme::{film, voice, BODY, FAINT, INK, SMALL, SOFT, WHITE};
use crate::COMPUTER;
use egui::epaint::StrokeKind;
use egui::{pos2, vec2, Align2, Color32, Rect, Stroke, Ui};
use studio::queue::Kind;

/// How high the two lines of the headline are together, in parts of its size.
const LINES: f32 = 1.8;
/// Smaller than this it is no headline any more, and is left out.
const LEAST: f32 = 30.0;

/// `note` is how far down the message reaches that lies on the window, if there is one.
pub fn show(app: &mut App, ui: &Ui, screen: Rect, now: Color32, note: Option<f32>) {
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
    let fine =
        put(ui, pos2(right - wide + 16.0, foot), Align2::LEFT_BOTTOM, SMALL.wrapped(&format!("The sound never leaves this {COMPUTER}."), FAINT, wide - 32.0));
    // Songs from an earlier visit are still in the queue.
    let last = app.songs.queue.current().filter(|track| matches!(track.kind, Kind::File(_))).map(|track| {
        let short: String = track.title.chars().take(22).collect();
        format!("Play “{}{}”", short.trim_end(), if track.title.chars().count() > 22 { "…" } else { "" })
    });
    let ways = [last.as_deref().unwrap_or("Play a demo"), "Open your music", "Something else"];
    let ways = ways.map(|name| (name, false));
    let rows = Rect::from_min_size(pos2(right - wide, 0.0), vec2(wide, f32::INFINITY));
    let high = lines(ui, wide, &ways) as f32 * 44.0 - 8.0;
    let top = fine.top() - 14.0 - high;
    match chips(ui, rows.with_min_y(top), &ways, now).0 {
        Some(0) if last.is_some() => app.play_songs(),
        Some(0) => app.play_demo(),
        Some(1) => app.choose(false),
        Some(_) => app.open(Panel::Hear),
        None => {}
    }
    let y = if cfg!(target_os = "linux") {
        top - 8.0
    } else {
        let spotify = Rect::from_min_size(pos2(right - wide, top - 10.0 - 64.0), vec2(wide, 64.0));
        ui.painter().rect_filled(spotify, 18.0, Color32::from_rgba_unmultiplied(24, 22, 21, 209));
        ui.painter().rect_stroke(spotify, 18.0, Stroke::new(1.0, film(0.15)), StrokeKind::Inside);
        if row(ui, spotify, Icon::App, "Only Spotify", "Calls, games and videos stay out of it", false, now).clicked() {
            app.listen(Source::App(SPOTIFY.into()));
        }
        spotify.top() - 4.0
    };
    let first = Rect::from_min_size(pos2(right - wide, y - 6.0 - 78.0), vec2(wide, 78.0));
    let listen = format!("Listen to this {COMPUTER}");
    let response = press(ui, first, "first", &listen);
    let warm = warmth(ui, &response);
    let area = first.expand(2.0 * warm);
    glow(ui, area.shrink(10.0), 18.0, 70.0, now.gamma_multiply(0.5 + 0.3 * warm));
    ui.painter().rect_filled(area, 18.0, WHITE);
    Icon::Loud.paint(ui.painter(), pos2(area.left() + 30.0, area.center().y), 24.0, INK);
    put(ui, pos2(area.left() + 56.0, area.center().y + 3.0), Align2::LEFT_BOTTOM, voice(20.0, 680.0, 108.0, -0.02).line(1.3).cut(&listen, INK, wide - 66.0));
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
    let about = &format!("Play music in any app, and Waveline turns this {COMPUTER}’s sound into light as it happens.");
    let bottom = if small { first.top() - 22.0 } else { foot };
    let body = crate::theme::Voice { size: if small { 16.0 } else { 17.0 }, line: 1.5, ..BODY };
    let high = super::parts::size_of(ui, body.wrapped(about, SOFT, room.min(420.0))).y;
    let size = if small { (screen.width() * 0.145).clamp(30.0, 84.0).min(room / 6.7) } else { (screen.width() * 0.074).clamp(46.0, 140.0).min(room / 6.1) };
    // The two lines stay under the name of the app. A low window has no room for all of it: there the sentence gives
    // way first, and the lines get as large as what is left.
    let roof = screen.top() + LINE * 2.0;
    let whole = bottom - high - 22.0 - size * LINES >= roof;
    let (base, size) = if whole { (bottom - high - 22.0, size) } else { (bottom, size.min((bottom - roof) / LINES)) };
    // A message lies where these words are in a narrow window. They make way for as long as it stays.
    let free = app.note.is_none() || !note.is_some_and(|note| note > base - size * LINES);
    let clear = ui.ctx().animate_bool_with_time(id("words"), free, 0.25);
    if whole {
        text(ui, pos2(left, bottom - high), room.min(420.0), body, SOFT.gamma_multiply(clear), about);
    }
    if size < LEAST {
        return;
    }
    let head = voice(size, 560.0, 118.0, -0.055).line(LINES / 2.0);
    let from = pos2(left - size * 0.045, base);
    let below = put(ui, from, Align2::LEFT_BOTTOM, head.job("you’re hearing.", WHITE.gamma_multiply(clear)));
    put(ui, pos2(from.x, below.top()), Align2::LEFT_BOTTOM, head.job("See what", WHITE.gamma_multiply(clear)));
}
