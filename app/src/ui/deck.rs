//! The bottom of the window while something plays: the line, the song, and the buttons.

use super::parts::{clock, edge, glow, mix, press, press_on, put, ring, round, shade, slider, warmth};
use super::{edge_of, Face};
use crate::app::{App, Clipping, On, Panel, Wish};
use crate::here::CAN;
use crate::icons::Icon;
use crate::playing::{Press, Song, COVER};
use crate::sound::Source;
use crate::theme::{film, sample, voice, BODY, INK, SOFT, WHITE};
use egui::epaint::{ColorMode, PathStroke, StrokeKind};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Shape, TextureOptions, Ui, Vec2};
use stage::Frame;
use std::sync::Arc;

const KEPT: usize = 400;
/// Each strand is the wave again, a little smaller, like an echo: how strong, how wide, how clear, and how clear where
/// the song has not been yet.
const STRANDS: [(f32, f32, f32, f32); 3] = [(1.0, 1.3, 0.95, 0.3), (0.66, 1.0, 0.55, 0.17), (0.34, 0.8, 0.35, 0.1)];

/// The last seconds of what was heard, running left: loud moments swing wide and quiet ones lie flat, each in the
/// colour of its sound. A song of one's own is known to its end, so its line is the whole song.
pub struct Line {
    whole: Option<(Arc<studio::survey::Shape>, Vec<f32>)>,
    loud: Vec<f32>,
    tones: Vec<f32>,
    /// Up to where in time it has gathered.
    until: f64,
}

impl Default for Line {
    fn default() -> Self {
        Self { whole: None, loud: vec![0.0; KEPT], tones: vec![0.0; KEPT], until: 0.0 }
    }
}

impl Line {
    fn take(&mut self, frame: &Frame) {
        self.until = self.until.clamp(frame.time - 1.0, frame.time);
        while frame.time - self.until > 0.02 {
            self.until += 0.02;
            self.loud.rotate_left(1);
            self.tones.rotate_left(1);
            self.loud[KEPT - 1] = if frame.signal { (frame.level * 0.85 + frame.kick * 0.25).min(1.0) as f32 } else { 0.0 };
            self.tones[KEPT - 1] = frame.centre as f32;
        }
    }

    fn show(&mut self, app: &App, ui: &Ui, area: Rect) {
        self.take(&app.frame);
        let step = area.width() / (KEPT - 1) as f32;
        let run = app.frame.time as f32 * 60.0;
        let tones: Arc<Vec<Color32>> = Arc::new(self.tones.iter().map(|tone| sample(&app.stops, f64::from(*tone))).collect());
        for (strength, wide, clear, _) in STRANDS {
            let points = (0..KEPT * 2 - 1)
                .map(|half| {
                    let i = half as f32 / 2.0;
                    let y = ((i * step + run) * 0.19).sin() * self.loud[half / 2] * strength * area.height() * 0.46;
                    pos2(area.left() + i * step, area.center().y + y)
                })
                .collect();
            let (tones, left) = (tones.clone(), area.left());
            let light = move |_: Rect, at: egui::Pos2| {
                let part = ((at.x - left) / step / (KEPT - 1) as f32).clamp(0.0, 1.0);
                tones[(part * (KEPT - 1) as f32) as usize].gamma_multiply(clear * (0.12 + 0.88 * part.powf(1.6)))
            };
            ui.painter().add(Shape::line(points, PathStroke { width: wide, color: ColorMode::UV(Arc::new(light)), kind: StrokeKind::Middle }));
        }
    }

    /// The whole song. What has played is lit in the colour of its sound, and where it breaks open is marked before it
    /// gets there: a notch in the edge that opens as the moment comes closer.
    fn show_song(&mut self, app: &App, ui: &Ui, area: Rect, song: &Song) {
        self.take(&app.frame);
        let shape = app.songs.shape();
        if self.whole.as_ref().map(|(old, _)| Arc::as_ptr(old)) != shape.as_ref().map(Arc::as_ptr) {
            self.whole = shape.map(|shape| (shape.clone(), shape.swing()));
        }
        // It rises out of a flat line once the song has been read.
        let risen = ui.ctx().animate_bool_with_time(ui.scope_id().with(("whole", &song.id)), self.whole.is_some(), 0.7);
        let part = if song.duration > 0.0 { (song.position() / song.duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let head = area.left() + area.width() * part;
        let nothing = vec![];
        let swing = self.whole.as_ref().map_or(&nothing, |(_, swing)| swing);
        let loud = |x: f32| (at(swing, x) * risen * (x * 60.0).min((1.0 - x) * 60.0).min(1.0)).max(0.02);
        let tones: Arc<Vec<Color32>> = Arc::new(match &self.whole {
            Some((shape, _)) => (0..=90).map(|i| sample(&app.stops, f64::from(at(&shape.bright, i as f32 / 90.0) * 1.15 - 0.1))).collect(),
            None => vec![sample(&app.stops, 0.4); 91],
        });
        for (strength, wide, clear, dim) in STRANDS {
            let points = (0..=(area.width() / 1.5) as usize)
                .map(|i| {
                    let x = i as f32 * 1.5;
                    pos2(area.left() + x, area.center().y + (x * 0.27).sin() * loud(x / area.width()) * strength * area.height() * 0.47)
                })
                .collect();
            let tones = tones.clone();
            let light = move |_: Rect, at: egui::Pos2| {
                if at.x > head {
                    return WHITE.gamma_multiply(dim);
                }
                tones[((at.x - area.left()) / area.width() * 90.0).clamp(0.0, 90.0) as usize].gamma_multiply(clear)
            };
            ui.painter().add(Shape::line(points, PathStroke { width: wide, color: ColorMode::UV(Arc::new(light)), kind: StrokeKind::Middle }));
        }
        for drop in self.whole.iter().flat_map(|(shape, _)| &shape.drops) {
            let (x, left) = (area.left() + area.width() * (drop / song.duration.max(0.1)) as f32, (drop - song.position()) as f32);
            let near = if left > 0.0 { (1.0 - left / 14.0).max(0.0).powi(2) } else { 0.0 };
            let gone = if left <= 0.0 { (left / 1.2).exp() } else { 0.0 };
            let reach = 7.0 + near * area.height() * 0.2 + gone * area.height() * 0.3;
            let colour = if near > 0.0 || gone > 0.02 { sample(&app.stops, 0.15) } else { WHITE };
            let colour = colour.gamma_multiply(risen * if left <= 0.0 { 0.28 + gone * 0.72 } else { 0.55 + near * 0.45 });
            for (edge, way) in [(area.top(), 1.0), (area.bottom(), -1.0)] {
                let half = 3.5 + near * 3.0;
                let points = vec![pos2(x - half, edge), pos2(x + half, edge), pos2(x, edge + way * reach)];
                ui.painter().add(Shape::convex_polygon(points, colour, egui::Stroke::NONE));
            }
        }
        // Where it is now is the brightest thing on the line.
        let middle = pos2(head, area.center().y);
        let reach = 10.0 + app.frame.kick as f32 * 14.0 + app.frame.level as f32 * 12.0;
        glow(ui, Rect::from_center_size(middle, Vec2::splat(12.0)), 6.0, reach * 2.0, sample(&app.stops, app.frame.centre));
        let tall = (loud(part) * area.height() * 0.46).max(7.0);
        ui.painter().rect_filled(Rect::from_center_size(middle, vec2(1.5, tall * 2.0)), 0.0, WHITE);
    }
}

/// A list of values read as a curve, `x` from 0 to 1.
fn at(list: &[f32], x: f32) -> f32 {
    let Some(last) = list.len().checked_sub(1) else { return 0.0 };
    let place = x.clamp(0.0, 1.0) * last as f32;
    let low = place as usize;
    list[low] + (list[(low + 1).min(last)] - list[low]) * (place - low as f32)
}

pub fn show(face: &mut Face, app: &mut App, ui: &mut Ui, screen: Rect, down: f32) {
    let (small, narrow) = (screen.width() < 760.0, screen.width() < 600.0);
    let high = height(screen);
    let area = Rect::from_min_max(pos2(screen.left(), screen.bottom() - high + down), pos2(screen.right(), screen.bottom() + down));
    shade(ui, area, &[(0.0, 0.0), (0.32, 0.5), (0.7, 0.92), (1.0, 0.92)]);
    let line = Rect::from_min_size(area.min, vec2(area.width(), if small { 60.0 } else { 78.0 }));
    let Some(on) = app.on() else { return };
    match on.song.as_ref().filter(|song| song.own) {
        Some(song) => face.line.show_song(app, ui, line, song),
        None => face.line.show(app, ui, line),
    }
    seek(app, ui, line, &on);
    let edge = edge_of(screen);
    let reach = side(&on);
    // A narrow window has a row for the song, one for the buttons and one for the tools.
    let song_y = line.bottom() + 34.0;
    let y = if narrow { song_y + 62.0 } else { song_y };
    let middle = match () {
        () if narrow => screen.center().x,
        () if small => screen.right() - edge - 30.0 - reach,
        // The tools need their room, so the button gives way before they lie on top of each other.
        // They get the room to say what is heard as long as the song beside it keeps enough for its name.
        () => {
            let end = screen.right() - edge - 44.0 - reach;
            screen.center().x.min((end - NAMED).max(screen.left() + edge + 322.0)).min(end - TOOLS)
        }
    };
    transport(app, ui, pos2(middle, y), &on, face.now);
    let from = if small { screen.left() + edge } else { middle + 36.0 + reach };
    let tools_y = if small { y + 60.0 } else { y };
    tools(face, app, ui, Rect::from_x_y_ranges(from..=screen.right() - edge, tools_y..=tools_y), small);
    let until = if narrow { screen.right() - edge } else { middle - 44.0 - if reach > 44.0 { 48.0 } else { 0.0 } };
    let info = Rect::from_min_max(pos2(screen.left() + edge, song_y - 28.0), pos2(until, song_y + 28.0));
    song(face, ui, info, &on);
    if info.width() >= 44.0 && on.song.is_some() {
        let response = press(ui, info, "song details", if on.song.as_ref().is_some_and(|s| s.own) { "Open queue" } else { "Show song details" });
        ring(ui, &response, 6.0);
        if response.clicked() {
            app.open(Panel::Queue);
        }
    }
}

/// The least the tools take: four signs, what is listened to, and the full screen.
const TOOLS: f32 = 360.0;
/// The same with what is heard and the scenes written out.
const NAMED: f32 = if CAN.clip { 480.0 } else { 432.0 };

/// How much of the window the line and what is under it take.
pub fn height(screen: Rect) -> f32 {
    match screen.width() {
        width if width < 600.0 => 60.0 + 188.0,
        width if width < 760.0 => 60.0 + 126.0,
        _ => 78.0 + 76.0,
    }
}

/// How far the buttons beside the big one reach.
fn side(on: &On) -> f32 {
    match &on.song {
        Some(song) if song.next || song.previous => 52.0,
        _ => 0.0,
    }
}

/// Where the song is, for a player that says so, and a way to go elsewhere in it.
fn seek(app: &mut App, ui: &Ui, line: Rect, on: &On) {
    let Some(song) = on.song.as_ref().filter(|song| song.duration > 0.0) else { return };
    if !song.own {
        let part = (song.position() / song.duration) as f32;
        ui.painter().rect_filled(Rect::from_min_size(pos2(line.left(), line.bottom() - 7.0), vec2(line.width() * part, 3.0)), 0.0, WHITE);
    }
    if !song.seeks {
        return;
    }
    let response = ui
        .interact(line, ui.scope_id().with("seek"), if song.own { Sense::click_and_drag() } else { Sense::click() })
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::slider(true, song.position().round(), "Seconds into the song"));
    let Some(pointer) = response.hover_pos().or(response.interact_pointer_pos()) else { return };
    let to = f64::from((pointer.x - line.left()) / line.width()).clamp(0.0, 1.0) * song.duration;
    let reach = 8.0 / f64::from(line.width()) * song.duration;
    let breaks = song.own && app.songs.shape().is_some_and(|shape| shape.drops.iter().any(|drop| (drop - to).abs() < reach));
    let words = if breaks { format!("{}, the drop", clock(to)) } else { clock(to) };
    let room = if breaks { 56.0 } else { 28.0 };
    let place = pos2(pointer.x.clamp(line.left() + room, line.right() - room), line.top() - 10.0);
    put(ui, place, Align2::CENTER_TOP, voice(13.0, 420.0, 100.0, 0.0).job(&words, WHITE));
    // A song of one's own follows the pointer; another player is told once.
    if response.clicked() || response.drag_started() || (response.dragged() && response.drag_delta().x != 0.0) {
        app.press(Press::Seek(to));
    }
}

fn song(face: &mut Face, ui: &Ui, area: Rect, on: &On) {
    let mut left = area.left();
    if let (Some(cover), Some(song)) = (&on.cover, &on.song) {
        if face.cover.as_ref().is_none_or(|(id, _)| *id != song.id) {
            let picture = egui::ColorImage::from_rgba_unmultiplied([COVER as usize; 2], &cover.dots);
            face.cover = Some((song.id.clone(), ui.ctx().load_texture("cover", picture, TextureOptions::LINEAR)));
        }
        if let Some((_, texture)) = &face.cover {
            let place = Rect::from_min_size(pos2(left, area.center().y - 26.0), Vec2::splat(52.0));
            egui::Image::new(texture).corner_radius(4.0).paint_at(ui, place);
            left += 66.0;
        }
    }
    let room = area.right() - left;
    if room < 40.0 {
        return;
    }
    super::parts::told(ui, area, "song", &format!("{}, {}", on.title, on.detail));
    let y = area.center().y + 2.0;
    put(ui, pos2(left, y), Align2::LEFT_BOTTOM, voice(17.0, 620.0, 106.0, -0.015).line(1.3).cut(&on.title, WHITE, room));
    let small = voice(14.0, 420.0, 100.0, 0.0);
    let time = on.song.as_ref().filter(|song| song.duration > 0.0).map(|song| format!("{} / {}", clock(song.position()), clock(song.duration)));
    let long = time.as_ref().map_or(0.0, |time| super::parts::size_of(ui, small.job(time, SOFT)).x + 12.0);
    let words = put(ui, pos2(left, y), Align2::LEFT_TOP, small.cut(&on.detail, SOFT, (room - long).max(60.0)));
    if let Some(time) = time.filter(|_| room > long + 60.0) {
        put(ui, pos2(words.right() + 12.0, y), Align2::LEFT_TOP, small.job(&time, SOFT));
    }
}

fn transport(app: &mut App, ui: &Ui, middle: egui::Pos2, on: &On, now: Color32) {
    let song = on.song.as_ref();
    let toggles = song.is_some_and(|song| song.toggles);
    let (icon, name) = match song {
        Some(song) if toggles && song.playing => (Icon::Pause, "Pause"),
        Some(_) if toggles => (Icon::Play, "Play"),
        _ => (Icon::Stop, "Stop listening"),
    };
    let area = Rect::from_center_size(middle, Vec2::splat(60.0));
    let response = press(ui, area, "play", name);
    let size = 60.0 * (1.0 + 0.06 * warmth(ui, &response)) * if response.is_pointer_button_down_on() { 0.94 } else { 1.0 };
    let loud = if app.frame.signal { app.frame.level as f32 } else { 0.0 };
    glow(ui, area.shrink(4.0), 30.0, 18.0 + loud * 60.0, now.gamma_multiply(0.75));
    ui.painter().circle_filled(middle, size / 2.0, WHITE);
    icon.paint(ui.painter(), middle, 30.0, INK);
    edge(ui, area, 30.0, now);
    ring(ui, &response, 30.0);
    if response.clicked() {
        if toggles {
            app.press(Press::Toggle)
        } else {
            app.leave()
        }
    }
    let Some(song) = song else { return };
    if song.previous && round(ui, middle - vec2(62.0, 0.0), 44.0, Icon::Back, "Previous song", false).clicked() {
        app.press(Press::Previous);
    }
    if song.next && round(ui, middle + vec2(62.0, 0.0), 44.0, Icon::Next, "Next song", false).clicked() {
        app.press(Press::Next);
    }
}

/// The least the volume takes: the sign that silences it, and with the line beside it.
const SILENCE: f32 = 50.0;
const SLIDER: f32 = 136.0;

/// Whether what is listened to can be written out in the `room` the signs leave. The volume comes first: the word stays
/// away where it would take the place of the line, or of the sign when there is no room for the line anyway.
fn fits(room: f32, word: f32, loud: bool) -> bool {
    let need = match loud {
        true if room > SLIDER => SLIDER,
        true => SILENCE,
        false => 0.0,
    };
    room - word >= need
}

/// Built from the right, into the room there is.
fn tools(face: &Face, app: &mut App, ui: &Ui, room: Rect, small: bool) {
    let (mut x, y) = (room.right(), room.top());
    if !small {
        x -= 22.0;
        if round(ui, pos2(x, y), 44.0, Icon::Full, "Full screen", false).clicked() {
            app.wishes.push(Wish::ToggleFullScreen);
        }
        x -= 28.0;
    }
    let own = app.is_own();
    let heard = match app.ear.source() {
        _ if own => "Listen".to_string(),
        Some(Source::App(program)) => format!("Hearing {}", app.called(program)),
        #[cfg(not(target_arch = "wasm32"))]
        Some(Source::Everything) => app.ear.focused().map_or_else(|| "Hearing everything".to_string(), |p| format!("Hearing {}", app.called(p))),
        Some(Source::Mix) => "Hearing everything".to_string(),
        Some(Source::Microphone) => "Microphone".to_string(),
        Some(Source::Device(device)) => device.parts().0.to_string(),
        Some(Source::Tab) => "A tab".to_string(),
        Some(Source::Here) => "Spotify".to_string(),
        _ => "Hearing everything".to_string(),
    };
    let clip = match app.clip {
        Some(Clipping::Left(seconds)) => format!("{:.0} s", seconds.ceil().max(1.0)),
        Some(Clipping::Saving) => "Saving".to_string(),
        None => "Clip".to_string(),
    };
    let tools = [
        (Icon::Clip, clip, app.clip.is_some()),
        (Icon::Tv, "TV".to_string(), false),
        (Icon::Look, "Scenes".to_string(), matches!(app.panel, Panel::Look | Panel::Mix)),
        (Icon::Queue, if own { "Queue" } else { "Now playing" }.to_string(), app.panel == Panel::Queue),
        (if own { Icon::App } else { Icon::Loud }, heard, matches!(app.panel, Panel::Hear | Panel::Music)),
    ];
    let word = |name: &str, colour| voice(14.0, 520.0, 100.0, 0.0).cut(name, colour, 130.0);
    let long: Vec<f32> = tools.iter().map(|(_, name, _)| super::parts::size_of(ui, word(name, SOFT)).x + 7.0).collect();
    let loud = own || app.ear.has_volume();
    let volume = if loud { 144.0 } else { 0.0 };
    // Where no clip can be saved there is no button for one.
    let first = usize::from(!CAN.clip);
    let buttons = 48.0 * (tools.len() - first) as f32;
    let named = long.iter().skip(usize::from(app.clip.is_none())).sum::<f32>() + buttons + volume < x - room.left();
    let fits = fits(x - room.left() - buttons - if app.clip.is_some() { long[0] } else { 0.0 }, long[4], loud);
    let scene_label = x - room.left() - buttons - volume - if fits { long[4] } else { 0.0 } - if app.clip.is_some() { long[0] } else { 0.0 } >= long[2];
    for (i, (icon, name, open)) in tools.into_iter().enumerate().skip(first) {
        // What is listened to is written out whenever there is room for it.
        // So is how long a clip still takes; what it is called otherwise shows when it is pointed at.
        let written = (i == 2 && scene_label) || (named && i > 0) || (i == 4 && fits) || (i == 0 && app.clip.is_some());
        let area = Rect::from_min_max(pos2(x - 44.0 - if written { long[i] } else { 0.0 }, y - 20.0), pos2(x, y + 20.0));
        let label = match i {
            4 if own => "Listen to something else".to_string(),
            4 => format!("Listening to: {name}"),
            0 if app.clip.is_none() => "Save a clip of 15 seconds".to_string(),
            0 => format!("{name} left. End the clip now"),
            _ => name.clone(),
        };
        let response = press_on(ui, area, ("tool", i), &label, open);
        let warm = warmth(ui, &response).max(if open { 1.0 } else { 0.0 });
        ui.painter().rect_filled(area, 20.0, film(0.1 * warm));
        let colour = mix(SOFT, WHITE, warm);
        icon.paint(ui.painter(), pos2(area.left() + 21.0, y), 21.0, colour);
        if written {
            put(ui, pos2(area.left() + 38.0, y), Align2::LEFT_CENTER, word(&name, colour));
        }
        super::parts::edge(ui, area, 20.0, face.now);
        ring(ui, &response, 20.0);
        if !written {
            super::parts::hint(ui, &response, &label);
        }
        if response.clicked() {
            match i {
                0 => app.toggle_clip(),
                1 => app.go_dark(None),
                2 if app.panel == Panel::Mix => app.panel = Panel::None,
                2 => app.open(Panel::Look),
                3 => app.open(Panel::Queue),
                _ if app.ear.source() == Some(&Source::Here) => app.wishes.push(Wish::Music),
                _ => app.open(Panel::Hear),
            }
        }
        x = area.left() - 4.0;
    }
    if loud && x - room.left() >= SILENCE {
        let volume = app.show.settings.volume;
        if x - room.left() > SLIDER {
            let wide = if x - room.left() > 190.0 { 104.0 } else { 84.0 };
            if let Some(volume) = slider(ui, Rect::from_min_size(pos2(x - wide - 4.0, y - 14.0), vec2(wide, 28.0)), "Volume", volume) {
                app.loud(volume);
            }
            x -= wide + 6.0;
        }
        let (icon, name) = if volume > 0.0 { (Icon::Loud, "Mute") } else { (Icon::Mute, "Unmute") };
        if round(ui, pos2(x - 22.0, y), 44.0, icon, name, false).clicked() {
            app.silence();
        }
        x -= 50.0;
    }
    if let Some(tempo) = app.tempo().filter(|_| x - room.left() > 220.0) {
        let words = put(ui, pos2(x - 8.0, y), Align2::RIGHT_CENTER, BODY.job(&format!("{tempo:.0} BPM"), SOFT));
        ui.painter().circle_filled(pos2(words.left() - 11.0, y), 3.5 * (0.7 + 0.8 * app.frame.kick as f32), face.now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_comes_before_the_word() {
        // The least window with four signs, and with five.
        assert!(!fits(340.0 - 200.0, 45.0, true));
        assert!(!fits(340.0 - 250.0, 45.0, true));
        assert!(fits(340.0 - 250.0, 45.0, false));
        assert!(fits(440.0 - 250.0, 45.0, true));
    }
}
