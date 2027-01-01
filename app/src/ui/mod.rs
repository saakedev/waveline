//! Everything that is drawn over the stage.

mod asks;
mod deck;
mod panel;
mod parts;
mod signed;
#[cfg(all(test, feature = "rehearsal", not(target_arch = "wasm32")))]
mod sizes;
mod small;
mod top;
mod welcome;

#[cfg(target_os = "macos")]
pub use top::LINE;

use crate::app::{App, Panel};
use crate::keys;
use crate::WEB;
use egui::text::LayoutJob;
use egui::{Align2, Color32, Event, Rect, Sense, Ui};
use parts::{put, tint};
use web_time::Instant;

/// How long the controls stay once nobody reaches for them, in seconds.
const REST: f32 = 3.2;

/// How long anything dark stays away once one of them was taken off the picture, in seconds. A panel or a question
/// that is opened and closed as fast as the keys go would otherwise dim what lies under it more often than the three
/// times a second the stage itself is held to. With the wait it can do so twice a second at most.
const AWAY: f32 = 0.5;

/// The dark things that are laid over the picture.
#[derive(Clone, Copy)]
enum Dark {
    Panel,
    Files,
    Ask,
}

/// Keeps a dark thing from coming back too soon after one of them was taken off.
#[derive(Default)]
struct Gate {
    asked: [bool; 3],
    shown: [bool; 3],
    /// When one of them was last taken off, whether it had been drawn by then or not.
    off: Option<Instant>,
}

impl Gate {
    /// Whether this one may be drawn now. One that is there stays, and one that comes waits for all of them.
    fn lets(&mut self, which: Dark, asked: bool, now: Instant) -> bool {
        let which = which as usize;
        if self.asked[which] && !asked {
            self.off = Some(now);
        }
        self.asked[which] = asked;
        let waited = self.off.is_none_or(|off| now.saturating_duration_since(off).as_secs_f32() >= AWAY);
        self.shown[which] = asked && (self.shown[which] || waited);
        self.shown[which]
    }
}

/// What only the window has to remember.
pub struct Face {
    moved: Instant,
    gate: Gate,
    line: deck::Line,
    mark: top::Mark,
    pictures: panel::Pictures,
    setting: Option<panel::Setting>,
    cover: Option<(String, egui::TextureHandle)>,
    songs: panel::Rows,
    /// A screen reader is there. For it everything stays, however faint: it can't reach for what is gone.
    pub read: bool,
    /// How much of the picture belongs to the controls, 0 to 1.
    awake: f32,
    /// The colour of what is heard.
    now: Color32,
    /// How far down the message reached in the last picture, when there was one.
    noted: Option<f32>,
}

impl Face {
    pub fn new() -> Self {
        Self {
            moved: Instant::now(),
            gate: Gate::default(),
            line: deck::Line::default(),
            mark: top::Mark::default(),
            pictures: panel::Pictures::default(),
            setting: None,
            cover: None,
            songs: panel::Rows::default(),
            read: false,
            awake: 1.0,
            now: Color32::WHITE,
            noted: None,
        }
    }

    /// Whether the pointer has nothing to point at.
    pub fn sleeps(&self) -> bool {
        self.awake < 0.02
    }

    /// How much of the picture belongs to the controls, 0 to 1. The buttons a Mac puts on a window fade with them.
    pub fn awake(&self) -> f32 {
        self.awake
    }

    pub fn show(&mut self, app: &mut App, ui: &mut Ui) {
        let screen = ui.max_rect();
        if app.panel != Panel::Settings {
            self.setting = None;
        }
        self.listen(app, ui);
        self.now = tint(&app.stops, app.frame.centre);
        let (rest, dark) = (!app.is_on(), app.show.dark);
        if app.home.small && !dark {
            let near = ui.ctx().pointer_hover_pos().is_some() || self.moved.elapsed().as_secs_f32() < 1.2;
            self.awake = ui.ctx().animate_bool_with_time(parts::id("small"), near || rest, 0.25);
            return small::show(app, ui, screen, self.awake, self.now);
        }

        // On the web the start is part of the page itself.
        let shown = if WEB { 0.0 } else { ui.ctx().animate_bool_with_time(parts::id("welcome"), rest && !dark, 0.5) };
        if shown > 0.0 {
            faded(ui, shown, |ui| welcome::show(app, ui, screen, self.now, self.noted));
        }
        title(app, ui, screen, dark, self.noted);
        if dark {
            top::named(app, ui, screen);
        }

        let busy = rest || app.panel != Panel::None || app.dropping || app.ask.is_some() || app.note.is_some();
        let wake = busy || self.moved.elapsed().as_secs_f32() < REST || ui.memory(|memory| memory.focused().is_some());
        self.awake = ui.ctx().animate_bool_with_time(parts::id("awake"), wake && !dark, 0.6);
        // Too faint to be seen, and there all the same.
        let least = if self.read && !dark { 0.002 } else { 0.0 };
        let awake = self.awake.max(least);
        if awake > 0.0 {
            let on = ui.ctx().animate_bool_with_time(parts::id("deck"), !rest, 0.5);
            if on > 0.0 {
                faded(ui, awake * on, |ui| deck::show(self, app, ui, screen, (1.0 - on) * 36.0));
            }
            faded(ui, awake, |ui| top::show(self, app, ui, screen));
        }
        // What Spotify has is part of the page itself.
        let (asked, when) = (!matches!(app.panel, Panel::None | Panel::Music) && !dark, Instant::now());
        let card = self.gate.lets(Dark::Panel, asked, when);
        let open = ui.ctx().animate_bool_with_time(parts::id("panel"), app.panel != Panel::None && !dark && (card || !asked), 0.24);
        if card {
            faded(ui, open, |ui| panel::show(self, app, ui, screen, (1.0 - open) * 40.0));
        } else if asked {
            // It is on its way, and what it will lie on can't be pressed any more.
            ui.interact(panel::place(app, screen), parts::id("coming"), Sense::click_and_drag());
        }
        self.songs.seen &= app.panel == Panel::Queue && !dark;
        if dark {
            let seen = ui.ctx().animate_bool_with_time(parts::id("tv"), self.moved.elapsed().as_secs_f32() < 2.5, 0.5);
            self.awake = seen;
            if seen > 0.0 || self.read {
                faded(ui, seen.max(0.002), |ui| top::tv(app, ui, screen, self.now));
            }
        }
        self.noted = asks::note(app, ui, screen);
        if self.gate.lets(Dark::Files, app.dropping, when) {
            asks::drop_here(app, ui, screen, self.now);
        }
        let seen = self.gate.lets(Dark::Ask, app.ask.is_some(), when);
        match app.ask {
            Some(ask) if seen => asks::show(app, ui, screen, ask, self.now),
            Some(_) => asks::behind(ui, screen),
            None => {}
        }
    }

    fn listen(&mut self, app: &mut App, ui: &Ui) {
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                Event::PointerMoved(_) | Event::PointerButton { .. } | Event::MouseWheel { .. } => self.moved = Instant::now(),
                Event::Key { key, pressed: true, repeat, modifiers, .. } => {
                    if key == egui::Key::Escape && self.setting.is_some() && app.ask.is_none() {
                        self.setting = if self.setting == Some(panel::Setting::Texture) { Some(panel::Setting::More) } else { None };
                        continue;
                    }
                    // Whatever Tab has reached keeps the keys that press it.
                    let taken = ui.memory(|memory| memory.focused().is_some());
                    if key == egui::Key::Escape && taken && app.panel == Panel::None && app.ask.is_none() {
                        continue;
                    }
                    let own = matches!(
                        key,
                        egui::Key::Space | egui::Key::Enter | egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::ArrowUp | egui::Key::ArrowDown
                    );
                    let Some(what) = keys::meaning(key, modifiers, app.show.dark).filter(|_| !(taken && own)) else { continue };
                    if !repeat || matches!(what, keys::Do::Seek(_) | keys::Do::Loud(_)) {
                        app.run(what);
                    }
                    if !app.show.dark && !app.is_on() {
                        self.moved = Instant::now();
                    }
                }
                _ => {}
            }
        }
    }
}

/// How long the name of a song stays.
fn stays(dark: bool) -> f32 {
    if dark {
        9.0
    } else {
        5.2
    }
}

/// Whether the name of a song can be seen now.
pub fn titled(app: &App, dark: bool) -> bool {
    app.title.as_ref().is_some_and(|(_, since)| since.elapsed().as_secs_f32() < stays(dark) + 0.9)
}

/// The name of the song as it starts, every letter lit by its own pitch, then out of the way. It keeps clear of what is
/// open beside it and of the message, which reaches down to `note`.
pub fn title(app: &App, ui: &mut Ui, screen: Rect, dark: bool, note: Option<f32>) {
    let Some((song, since)) = app.title.as_ref().filter(|_| titled(app, dark) && app.ask.is_none()) else { return };
    let (stays, age) = (stays(dark), since.elapsed().as_secs_f32());
    let shown = (age / 0.9).min((stays + 0.9 - age) / 0.9).clamp(0.0, 1.0);
    let edge = edge_of(screen);
    let long = song.title.chars().count() > 22;
    let size = if long { (screen.width() * 0.06).clamp(38.0, 104.0) } else { (screen.width() * 0.105).clamp(52.0, 190.0) };
    let drawn = |size| crate::theme::voice(size, 620.0, 122.0, -0.055).line(0.92);
    let letters: Vec<char> = song.title.chars().collect();
    let mut job = LayoutJob::default();
    // In a narrow window what is open covers all of it.
    let open = app.panel != Panel::None && !dark;
    if open && screen.width() < 760.0 {
        return;
    }
    let right = if open { panel::place(app, screen).left() - 16.0 } else { screen.right() - edge };
    let room = right - screen.left() - edge;
    job.wrap.max_width = room;
    // A word is never broken: where the longest does not fit, all of it is smaller.
    let widest = song.title.split_whitespace().map(|word| parts::size_of(ui, drawn(size).job(word, crate::theme::WHITE)).x).fold(1.0, f32::max);
    let voice = drawn((size * ((room - 4.0) / widest).min(1.0)).max(24.0));
    // Joined scripts must stay whole, so only letters that stand alone are lit one by one.
    if song.title.chars().all(alone) {
        for (i, letter) in letters.iter().enumerate() {
            let band = ((i as f32 + 0.5) / letters.len() as f32 * 60.0) as usize;
            let lit = (app.frame.lift[band] * 1.6 + app.frame.spectrum[band] * 0.25).min(1.0);
            job.append(letter.encode_utf8(&mut [0; 4]), 0.0, voice.format(crate::theme::film(0.4 + lit * 0.6)));
        }
    } else {
        job = LayoutJob { wrap: job.wrap, ..voice.job(&song.title, crate::theme::WHITE) };
    }
    faded(ui, shown * shown, |ui| {
        let bottom = screen.bottom() - if dark { screen.height() * 0.09 } else { deck::height(screen) + 36.0 };
        let artist = if dark { (screen.width() * 0.026).clamp(22.0, 52.0) } else { 22.0 };
        let below = put(
            ui,
            egui::pos2(screen.left() + edge, bottom),
            Align2::LEFT_BOTTOM,
            crate::theme::voice(artist, 480.0, 100.0, 0.0).cut(&song.artist, crate::theme::SOFT, room),
        );
        // A long name ends in dots before it reaches the top bar.
        let roof = note.map_or(screen.top() + top::LINE * 2.0, |note| note + 6.0);
        job.wrap.max_rows = rows(below.top() - 14.0 - roof, size * 0.92);
        if job.wrap.max_rows == 0 {
            return;
        }
        put(ui, egui::pos2(screen.left() + edge, below.top() - 14.0), Align2::LEFT_BOTTOM, job);
    });
}

/// How many lines fit.
fn rows(room: f32, line: f32) -> usize {
    (room / line) as usize
}

fn alone(letter: char) -> bool {
    !matches!(u32::from(letter), 0x0590..=0x08ff | 0x0900..=0x0fff | 0x1780..=0x17ff | 0x200d | 0xfb1d..=0xfeff | 0x1f000..=0x1ffff)
}

/// How far everything keeps from the sides.
pub fn edge_of(screen: Rect) -> f32 {
    (screen.width() * 0.026).clamp(20.0, 48.0)
}

fn faded(ui: &mut Ui, strength: f32, draw: impl FnOnce(&mut Ui)) {
    let mut part = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect()));
    part.multiply_opacity(strength);
    draw(&mut part);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn what_was_taken_off_stays_away_for_a_while() {
        let (mut gate, start) = (Gate::default(), Instant::now());
        let at = |seconds: f32| start + Duration::from_secs_f32(seconds);
        assert!(gate.lets(Dark::Panel, true, at(0.0)));
        assert!(!gate.lets(Dark::Panel, false, at(0.1)));
        // Opened again at once it is asked for and not drawn, and every closing starts the wait anew.
        assert!(!gate.lets(Dark::Panel, true, at(0.2)));
        assert!(!gate.lets(Dark::Panel, false, at(0.3)));
        assert!(!gate.lets(Dark::Panel, true, at(0.7)));
        assert!(gate.lets(Dark::Panel, true, at(0.81)));
    }

    #[test]
    fn the_name_of_a_song_stays_under_the_top_bar() {
        // The least window: 480 high, of which the controls take 284 and the artist 41.
        assert_eq!(rows(480.0 - 284.0 - 41.0 - 76.0, 35.0), 2);
        assert_eq!(rows(-20.0, 35.0), 0);
    }

    #[test]
    fn what_is_there_stays_and_the_others_wait_too() {
        let (mut gate, start) = (Gate::default(), Instant::now());
        let at = |seconds: f32| start + Duration::from_secs_f32(seconds);
        assert!(gate.lets(Dark::Panel, true, at(0.0)));
        assert!(gate.lets(Dark::Ask, true, at(1.0)));
        assert!(!gate.lets(Dark::Ask, false, at(1.1)));
        // The panel under the question was never taken off.
        assert!(gate.lets(Dark::Panel, true, at(1.1)));
        assert!(!gate.lets(Dark::Files, true, at(1.2)));
        assert!(!gate.lets(Dark::Panel, false, at(1.3)));
        assert!(!gate.lets(Dark::Files, false, at(1.4)));
        assert!(!gate.lets(Dark::Ask, true, at(1.8)));
        assert!(gate.lets(Dark::Ask, true, at(1.91)));
    }
}
