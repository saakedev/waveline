//! What opens at the right: the scenes and skins, what to listen to, and the keys.

use super::parts::{chip, chips, choice, heading, press_on, put, rainbow, ring, round, row, row_as, signs, size_of, slider, text, warmth};
use super::{signed, Face};
use crate::app::{App, Ask, Panel, Wish, HUB, SPOTIFY};
use crate::here::ear::{can, ABOUT, REST};
use crate::here::CAN;
use crate::icons::Icon;
use crate::keys::SHORTCUTS;
use crate::playing::{Press, COVER};
use crate::sound::{Source, Way};
use crate::theme::{film, voice, Voice, BODY, FAINT, HEAD, LABEL, SMALL, SOFT, WHITE};
use crate::{MAC, WEB};
use egui::epaint::StrokeKind;
use egui::{pos2, vec2, Align2, Color32, ColorImage, Rect, ScrollArea, Sense, Stroke, TextureHandle, TextureOptions, Ui, UiBuilder};
use stage::lights::lights;
use stage::scenes::SCENES;
use stage::skins::SKINS;
use stage::textures::TEXTURES;
use stage::trails::TRAILS;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Receiver;
use studio::director::Pace;
use studio::queue::Repeat;
use studio::show::AWAY;
use studio::trip::TRIPS;

/// The small pictures of the scenes and skins, got ready the first time they are asked for.
#[derive(Default)]
pub struct Pictures {
    made: HashMap<String, TextureHandle>,
    coming: Option<Receiver<(String, ColorImage)>>,
}

impl Pictures {
    fn take(&mut self, ui: &Ui) {
        let coming = self.coming.get_or_insert_with(crate::here::pictures::unpack);
        for (id, picture) in coming.try_iter().take(8) {
            let texture = ui.ctx().load_texture(&id, picture, TextureOptions::LINEAR);
            self.made.insert(id, texture);
        }
    }

    fn of(&self, folder: &str, id: &str) -> Option<&TextureHandle> {
        self.made.iter().find(|(name, _)| name.strip_prefix(folder).and_then(|rest| rest.strip_prefix('/')) == Some(id)).map(|(_, picture)| picture)
    }
}

/// Where it lies.
pub fn place(app: &App, screen: Rect) -> Rect {
    if screen.width() < 760.0 {
        Rect::from_min_max(pos2(screen.left() + 8.0, screen.top() + screen.height() * 0.24), screen.max - vec2(8.0, 8.0))
    } else {
        let wide = 480f32.min(screen.width() - 32.0);
        let foot = if app.is_on() && screen.height() > 560.0 { 170.0 } else { 16.0 };
        Rect::from_min_max(pos2(screen.right() - 16.0 - wide, screen.top() + 76.0), pos2(screen.right() - 16.0, screen.bottom() - foot))
    }
}

pub fn show(face: &mut Face, app: &mut App, ui: &mut Ui, screen: Rect, aside: f32) {
    let area = place(app, screen).translate(vec2(aside, 0.0));
    ui.interact(area, ui.scope_id().with("panel"), Sense::click_and_drag());
    ui.painter().rect_filled(area, 24.0, Color32::from_rgb(14, 13, 13));
    ui.painter().rect_stroke(area, 24.0, Stroke::new(1.0, film(0.15)), StrokeKind::Inside);
    let inside = area.shrink(22.0);
    if app.panel != Panel::Settings {
        face.setting = None;
    }
    let top = match app.panel {
        Panel::Settings if face.setting.is_some() => {
            let which = face.setting.unwrap();
            let back = chip(ui, inside.min, None, "← Back", false, face.now);
            if back.clicked() {
                face.setting = if which == Setting::Texture { Some(Setting::More) } else { None };
            }
            put(
                ui,
                pos2(back.rect.right() + 14.0, back.rect.center().y),
                Align2::LEFT_CENTER,
                HEAD.cut(which.label(), WHITE, inside.right() - back.rect.right() - 56.0),
            );
            back.rect.bottom()
        }
        Panel::Look | Panel::Mix => tabs(app, ui, inside, &[(Panel::Look, "Scenes"), (Panel::Mix, "Mix")]),
        Panel::Hear => put(ui, inside.min, Align2::LEFT_TOP, HEAD.job("Listen to", WHITE)).bottom(),
        Panel::Queue => put(ui, inside.min, Align2::LEFT_TOP, HEAD.job(if app.is_on() && !app.is_own() { "Now playing" } else { "Queue" }, WHITE)).bottom(),
        _ => tabs(app, ui, inside, &[(Panel::Settings, "Settings"), (Panel::Keys, "Shortcuts")]),
    } + 14.0;
    if round(ui, pos2(area.right() - 34.0, area.top() + 34.0), 44.0, Icon::Close, "Close", false).clicked() {
        app.panel = Panel::None;
    }
    let mut foot = area.bottom() - 10.0;
    if matches!(app.panel, Panel::Look | Panel::Mix) {
        // Bare stays beside the tabs, even when the dark skins fill the list.
        let bare = app.show.skin().is_some_and(|skin| skin.id == "bare");
        let x = area.right() - 60.0 - size_of(ui, LABEL.job("Bare", WHITE)).x - 26.0;
        if x > inside.left() + 162.0 && chip(ui, pos2(x, area.top() + 16.0), None, "Bare", bare, face.now).clicked() {
            app.show.wear(&SKINS[0]);
        }
        foot -= 74.0;
        ui.painter().hline(inside.x_range(), foot, Stroke::new(1.0, film(0.15)));
        let auto = app.show.settings.auto;
        let mut all = vec![("Off", auto.is_none())];
        all.extend(Pace::ALL.map(|(pace, name)| (name, auto == Some(pace))));
        let label = "Auto-switch scenes and skins";
        put(ui, pos2(inside.left(), foot + 10.0), Align2::LEFT_TOP, LABEL.job(label, WHITE));
        let (picked, left) = choice(ui, pos2(inside.right(), foot + 52.0), label, &all);
        let hint = auto.map(|pace| {
            let (min, max) = pace.bounds();
            let suffix = if left - inside.left() > 120.0 { " per scene" } else { "" };
            format!("{min}–{max}s{suffix}")
        });
        let hint = SMALL.job(hint.as_deref().unwrap_or("You choose"), SOFT);
        if left - inside.left() > size_of(ui, hint.clone()).x + 10.0 {
            put(ui, pos2(inside.left(), foot + 52.0), Align2::LEFT_CENTER, hint);
        }
        if let Some(at) = picked {
            app.show.set_auto(at.checked_sub(1).map(|at| Pace::ALL[at].0));
        }
    }
    // Wide enough that the ring around a card is not cut off.
    let list = Rect::from_min_max(pos2(area.left() + 10.0, top), pos2(area.right() - 8.0, foot));
    let mut part = ui.new_child(UiBuilder::new().max_rect(list));
    ScrollArea::vertical().id_salt((app.panel as u8, face.setting)).auto_shrink(false).show(&mut part, |ui| {
        let left = ui.max_rect().left() + 12.0;
        let from = Rect::from_min_max(pos2(left, ui.max_rect().top() + 4.0), pos2(left + inside.width(), f32::INFINITY));
        let end = match app.panel {
            Panel::Look => looks(face, app, ui, from),
            Panel::Mix => mix(face, app, ui, from),
            Panel::Hear => hear(face, app, ui, from),
            Panel::Queue => queue(face, app, ui, from),
            Panel::Settings => settings(face, app, ui, from),
            _ => shortcuts(ui, from),
        };
        ui.allocate_rect(Rect::from_min_max(from.min, pos2(from.right(), end + 12.0)), Sense::hover());
    });
}

fn tabs(app: &mut App, ui: &Ui, inside: Rect, all: &[(Panel, &str)]) -> f32 {
    const GAP: f32 = 18.0;
    // Close reaches 34 points into the inset panel. Keep a gap beside it even with wider font metrics.
    let room = inside.width() - 34.0 - 8.0 - GAP * all.len().saturating_sub(1) as f32;
    let width: f32 = all.iter().map(|(_, name)| size_of(ui, HEAD.job(name, WHITE)).x).sum();
    let title = Voice { size: (HEAD.size * (room / width).clamp(0.5, 1.0)).floor(), ..HEAD };
    let height = HEAD.size * HEAD.line;
    let mut x = inside.left();
    for &(panel, name) in all {
        let width = size_of(ui, title.job(name, WHITE)).x;
        let area = Rect::from_min_size(pos2(x, inside.top()), vec2(width, height));
        let response = press_on(ui, area, ("tab", name), name, app.panel == panel);
        let strength = if app.panel == panel { 1.0 } else { warmth(ui, &response) };
        put(ui, area.left_center(), Align2::LEFT_CENTER, title.job(name, super::parts::mix(FAINT, WHITE, strength)));
        ring(ui, &response, 6.0);
        if response.clicked() {
            app.panel = panel;
        }
        x += width + GAP;
    }
    inside.top() + height
}

struct Card<'a> {
    folder: &'a str,
    id: &'static str,
    name: &'a str,
    on: bool,
}

/// Pictures in rows. Says which was pressed and where they ended.
fn cards<'a>(face: &mut Face, ui: &Ui, from: Rect, row: usize, all: impl Iterator<Item = Card<'a>>) -> (Option<&'static str>, f32) {
    face.pictures.take(ui);
    let wide = (from.width() - 8.0 * (row - 1) as f32) / row as f32;
    let (high, mut pressed, mut end) = ((wide * 9.0 / 16.0).round() + 31.0, None, from.top());
    for (i, card) in all.enumerate() {
        let at = from.min + vec2((i % row) as f32 * (wide + 8.0), (i / row) as f32 * (high + 8.0));
        let area = Rect::from_min_size(at, vec2(wide, high));
        end = area.bottom();
        if !ui.is_rect_visible(area.expand(80.0)) {
            continue;
        }
        let response = press_on(ui, area, (card.folder, card.id), card.name, card.on);
        let warm = warmth(ui, &response).max(if card.on { 1.0 } else { 0.0 });
        ui.painter().rect_filled(area, 14.0, Color32::BLACK);
        let picture = Rect::from_min_size(at, vec2(wide, high - 31.0));
        if let Some(texture) = face.pictures.of(card.folder, card.id) {
            let round = egui::CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 };
            egui::Image::new(texture).corner_radius(round).tint(Color32::from_white_alpha(191 + (64.0 * warm) as u8)).paint_at(ui, picture);
        }
        let name = Voice { weight: 560.0, line: 1.2, ..SMALL }.cut(card.name, WHITE, wide - 12.0);
        put(ui, pos2(at.x + wide / 2.0, picture.bottom() + 15.0), Align2::CENTER_CENTER, name);
        if card.on {
            ui.painter().rect_stroke(area, 14.0, Stroke::new(2.0, WHITE), StrokeKind::Outside);
        } else {
            ui.painter().rect_stroke(area, 14.0, Stroke::new(1.0, film(0.15)), StrokeKind::Inside);
        }
        super::parts::edge(ui, area, 14.0, face.now);
        ring(ui, &response, 14.0);
        if response.clicked() {
            pressed = Some(card.id);
        }
    }
    (pressed, end)
}

/// Everything somebody needs to change how it looks: what is on, and what it wears.
fn looks(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let spooky = app.show.settings.spooky;
    let about = if app.show.settings.scene == "crowd" {
        "The room curls around you. A dancer may turn to look your way."
    } else {
        "Unlock darker skins and scenes. Watch for figures in the shadows."
    };
    let (pressed, mut y) = switch(ui, from, from.top(), "Spooky mode", about, ["Off", "On"], spooky);
    if let Some(on) = pressed {
        app.show.set_spooky(on);
    }
    y = heading(ui, pos2(from.left(), y + 22.0), "Scene") + 10.0;
    let now = app.show.settings.scene;
    let all: Vec<_> = SCENES.iter().filter(|scene| spooky || !scene.spooky || scene.id == now).collect();
    // No row with one picture left over.
    let row = if all.len() % 3 == 1 { 4 } else { 3 };
    let all = all.into_iter().map(|scene| Card { folder: "scenes", id: scene.id, name: scene.name, on: scene.id == now });
    let (pressed, end) = cards(face, ui, from.with_min_y(y), row, all);
    if let Some(id) = pressed {
        app.show.set_scene(id);
    }
    y = heading(ui, pos2(from.left(), end + 22.0), "Skin") + 4.0;
    y = text(ui, pos2(from.left(), y), from.width(), SMALL, SOFT, "Select a skin again to take it off.") + 12.0;
    let worn = app.show.skin().map(|skin| skin.id);
    // The dark ones come first for whoever asked for them.
    let (dark, light): (Vec<_>, Vec<_>) = SKINS[1..].iter().filter(|skin| spooky || !skin.spooky || worn == Some(skin.id)).partition(|skin| skin.spooky);
    let all = SKINS[..1].iter().chain(dark).chain(light).map(|skin| Card { folder: "skins", id: skin.id, name: skin.name, on: worn == Some(skin.id) });
    let (pressed, end) = cards(face, ui, from.with_min_y(y), 3, all);
    if let Some(skin) = SKINS.iter().find(|skin| Some(skin.id) == pressed) {
        app.show.toggle_skin(skin);
    }
    end
}

/// Something that is one way or the other: its name, what it means, and the two beside it. Says what was chosen, and
/// where it ended.
fn switch(ui: &Ui, from: Rect, y: f32, name: &str, about: &str, ways: [&str; 2], on: bool) -> (Option<bool>, f32) {
    let (pressed, left) = choice(ui, pos2(from.right(), y + 17.0), name, &[(ways[0], !on), (ways[1], on)]);
    let words = Voice { size: 15.0, weight: 600.0, ..BODY }.wrapped(name, WHITE, left - from.left() - 12.0);
    let high = size_of(ui, words.clone()).y;
    put(ui, pos2(from.left(), y + (34.0 - high).max(0.0) / 2.0), Align2::LEFT_TOP, words);
    let end = text(ui, pos2(from.left(), y + high.max(34.0) + 1.0), from.width(), SMALL, SOFT, about);
    (pressed.map(|at| at == 1).filter(|new| *new != on), end)
}

fn mix(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let y = heading(ui, from.min, "Light") + 14.0;
    let mut y = colors(app, ui, from.with_min_y(y));
    y = heading(ui, pos2(from.left(), y), "Trails") + 12.0;
    let settings = &mut app.show.settings;
    let names: Vec<_> = TRAILS.iter().map(|trail| (trail.name, trail.id == settings.trail)).collect();
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(from.left(), y), from.max), &names, face.now);
    settings.trail = pressed.map_or(settings.trail, |at| TRAILS[at].id);
    y = heading(ui, pos2(from.left(), end + 20.0), "Texture") + 12.0;
    let names: Vec<_> = TEXTURES.iter().map(|texture| (texture.name, texture.id == settings.texture)).collect();
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(from.left(), y), from.max), &names, face.now);
    settings.texture = pressed.map_or(settings.texture, |at| TEXTURES[at].id);
    y = put(ui, pos2(from.left(), end + 20.0), Align2::LEFT_TOP, LABEL.job("Music response", WHITE)).bottom() + 4.0;
    if let Some(value) = slider(ui, Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), 28.0)), "Music response", settings.intensity) {
        settings.intensity = value;
    }
    y += 40.0;
    let (pressed, end) = switch(ui, from, y, "Gentle motion", "Soften zooms and turns while the music still drives the scene.", ["Off", "On"], settings.gentle);
    if let Some(on) = pressed {
        settings.gentle = on;
    }
    y = end + 14.0;
    let still = chip(ui, pos2(from.left(), y), None, if settings.held { "Let it move" } else { "Freeze picture" }, settings.held, face.now);
    if still.clicked() {
        settings.held = !settings.held;
    }
    y += 52.0;
    let strobe = chip(ui, pos2(from.left(), y), None, if app.show.strobe { "Strobe is on" } else { "Strobe" }, app.show.strobe, face.now);
    if strobe.clicked() {
        if app.show.strobe {
            app.show.strobe = false
        } else {
            app.ask = Some(Ask::Strobe)
        }
    }
    let beside = strobe.rect.right() + 14.0;
    text(ui, pos2(beside, y - 1.0), from.right() - beside, SMALL, FAINT, "Off unless you switch it on, every visit. Hard flashing can cause seizures.")
        .max(y + 36.0)
}

fn colors(app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let y = from.top();
    let mut all = lights();
    all.extend(app.show.cover.clone());
    let wide = (from.width() - 16.0) / 3.0;
    let now = app.show.light().id;
    for (i, light) in all.iter().enumerate() {
        let at = pos2(from.left() + (i % 3) as f32 * (wide + 8.0), y + (i / 3) as f32 * 68.0);
        let area = Rect::from_min_size(at, vec2(wide, 60.0));
        let on = light.id == now;
        let response = press_on(ui, area, ("light", light.id), light.name, on);
        let bar = Rect::from_min_size(at + vec2(4.0, 4.0), vec2(wide - 8.0, 30.0));
        if on {
            ui.painter().rect_stroke(bar.expand(2.0), 11.0, Stroke::new(2.0, WHITE), StrokeKind::Outside);
        }
        rainbow(ui, bar, 9.0, &light.stops);
        let warm = warmth(ui, &response).max(if on { 1.0 } else { 0.0 });
        put(ui, at + vec2(4.0, 39.0), Align2::LEFT_TOP, SMALL.cut(light.name, super::parts::mix(SOFT, WHITE, warm), wide - 8.0));
        ring(ui, &response, 12.0);
        if response.clicked() {
            app.show.settings.light = light.id;
        }
    }
    y + all.len().div_ceil(3) as f32 * 68.0 + 8.0
}

/// A page is always the newest one, so only the app has a number.
#[cfg(not(target_arch = "wasm32"))]
const TRIAL: bool = crate::native::TRIAL;
#[cfg(target_arch = "wasm32")]
const TRIAL: bool = false;
const NAME: &str = if WEB {
    "Waveline"
} else if TRIAL {
    concat!("Waveline test ", env!("CARGO_PKG_VERSION"))
} else {
    concat!("Waveline ", env!("CARGO_PKG_VERSION"))
};
/// What listening to one pair of speakers means.
const ONE: &str = if MAC {
    "Only what plays there, also when the Mac uses another one for the rest."
} else if cfg!(target_os = "linux") {
    "Only what plays there, also when the rest goes to another one."
} else {
    "Only what plays there, also when Windows uses another one for the rest."
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Setting {
    Listen,
    Scene,
    Skin,
    Colors,
    Trails,
    Texture,
    Auto,
    More,
}

impl Setting {
    fn label(self) -> &'static str {
        match self {
            Self::Listen => "Listen to",
            Self::Scene => "Scene",
            Self::Skin => "Skin",
            Self::Colors => "Colors",
            Self::Trails => "Trails",
            Self::Texture => "Texture",
            Self::Auto => "Auto-switch",
            Self::More => "More",
        }
    }
}

fn detail(face: &mut Face, ui: &Ui, from: Rect, y: f32, which: Setting, value: &str) -> f32 {
    let area = Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), 38.0));
    let response = super::parts::press(ui, area, which, &format!("{}: {value}", which.label()));
    let mid = area.center().y;
    let warm = warmth(ui, &response);
    ui.painter().rect_filled(area, 10.0, film(0.08 * warm));
    put(ui, pos2(area.left(), mid), Align2::LEFT_CENTER, LABEL.job(which.label(), WHITE));
    let room = (from.width() - 138.0).max(70.0);
    put(ui, pos2(area.right() - 24.0, mid), Align2::RIGHT_CENTER, BODY.cut(value, SOFT, room));
    let right = area.right() - 6.0;
    ui.painter().line_segment([pos2(right - 4.0, mid - 4.0), pos2(right, mid)], Stroke::new(1.5, FAINT));
    ui.painter().line_segment([pos2(right, mid), pos2(right - 4.0, mid + 4.0)], Stroke::new(1.5, FAINT));
    ring(ui, &response, 10.0);
    if response.clicked() {
        face.setting = Some(which);
    }
    area.bottom()
}

fn settings(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    use Setting::*;
    face.pictures.take(ui);
    let (left, mut y) = (from.left(), from.top());
    let settings = &app.show.settings;
    let columns = if from.width() < 350.0 { 2 } else { 3 };
    match face.setting {
        Some(Listen) => return hear(face, app, ui, from),
        Some(Scene) => {
            let items = SCENES.iter().filter(|s| settings.spooky || !s.spooky || s.id == settings.scene).map(|s| Card {
                folder: "scenes",
                id: s.id,
                name: s.name,
                on: s.id == settings.scene,
            });
            let (picked, end) = cards(face, ui, from, 2, items);
            if let Some(id) = picked {
                app.show.set_scene(id);
            }
            return end;
        }
        Some(Skin) => {
            let worn = app.show.skin().map(|s| s.id);
            let items = SKINS.iter().filter(|s| settings.spooky || !s.spooky || Some(s.id) == worn).map(|s| Card {
                folder: "skins",
                id: s.id,
                name: s.name,
                on: Some(s.id) == worn,
            });
            let (picked, end) = cards(face, ui, from, columns, items);
            if let Some(skin) = SKINS.iter().find(|s| Some(s.id) == picked) {
                app.show.wear(skin);
            }
            return end;
        }
        Some(Colors) => return colors(app, ui, from),
        Some(Trails) => {
            let items = TRAILS.iter().map(|t| Card { folder: "trails", id: t.id, name: t.name, on: t.id == settings.trail });
            let (picked, end) = cards(face, ui, from, columns, items);
            if let Some(id) = picked {
                app.show.settings.trail = id;
            }
            return end;
        }
        Some(Texture) => {
            let items = TEXTURES.iter().map(|t| Card { folder: "textures", id: t.id, name: t.name, on: t.id == settings.texture });
            let (picked, end) = cards(face, ui, from, columns, items);
            if let Some(id) = picked {
                app.show.settings.texture = id;
            }
            return end;
        }
        Some(Auto) => {
            y = text(ui, from.min, from.width(), SMALL, SOFT, "Change scenes and skins with the music.") + 12.0;
            for (pace, name) in std::iter::once((None, "Off")).chain(Pace::ALL.map(|(pace, name)| (Some(pace), name))) {
                let area = Rect::from_min_size(pos2(left, y), vec2(from.width(), 56.0));
                let description = pace.map_or_else(
                    || "Keep my choices".into(),
                    |p| {
                        let (min, max) = p.bounds();
                        format!("{min}–{max} seconds per scene")
                    },
                );
                if row(ui, area, Icon::Look, name, &description, app.show.settings.auto == pace, face.now).clicked() {
                    app.show.set_auto(pace);
                }
                y += 60.0;
            }
            return y;
        }
        Some(More) => return more(face, app, ui, from),
        None => {}
    }
    if app.home.newer.is_some() {
        let ready = chip(ui, pos2(left, y), None, "Update ready. Restart now", true, face.now);
        if ready.clicked() {
            app.wishes.push(Wish::Renew);
        }
        y = ready.rect.bottom() + 8.0;
    }
    let source = match app.ear.source() {
        Some(Source::Mix) => "Everything".into(),
        Some(Source::App(program)) => format!("Only {}", app.called(program)),
        Some(Source::Everything) if WEB => "Computer".into(),
        Some(Source::Everything) => "Automatic".into(),
        Some(Source::Here) => "Spotify".into(),
        Some(Source::Microphone) => "Microphone".into(),
        Some(Source::Device(device)) => device.name.clone(),
        Some(Source::Tab) => "Browser tab".into(),
        None if app.is_own() => "Your files".into(),
        None => "Choose audio".into(),
    };
    y = detail(face, ui, from, y, Listen, &source);
    y = detail(face, ui, from, y, Scene, app.show.scene().name);
    y = detail(face, ui, from, y, Skin, app.show.skin().map_or("Custom", |s| s.name));
    let light = app.show.light();
    let right = from.right() - 38.0 - size_of(ui, BODY.job(light.name, SOFT)).x;
    if right > left + 155.0 {
        rainbow(ui, Rect::from_min_size(pos2(right - 68.0, y + 15.0), vec2(68.0, 12.0)), 6.0, &light.stops);
    }
    y = detail(face, ui, from, y, Colors, light.name);
    y = detail(face, ui, from, y, Trails, TRAILS.iter().find(|t| t.id == settings.trail).map_or("None", |t| t.name));
    y = detail(face, ui, from, y, Auto, Pace::ALL.iter().find(|(p, _)| Some(*p) == settings.auto).map_or("Off", |(_, n)| *n));
    ui.painter().hline(from.x_range(), y + 4.0, Stroke::new(1.0, film(0.13)));
    y += 12.0;
    let name = "Music response";
    put(ui, pos2(left, y + 17.0), Align2::LEFT_CENTER, LABEL.job(name, WHITE));
    let width = (from.width() - 136.0).clamp(78.0, 186.0);
    let area = Rect::from_min_size(pos2(from.right() - width, y + 2.0), vec2(width, 30.0));
    if let Some(n) = slider(ui, area, name, app.show.settings.intensity) {
        app.show.settings.intensity = n;
    }
    y = text(ui, pos2(left, y + 34.0), from.width(), SMALL, SOFT, "How strongly the picture reacts to the beat.") + 9.0;
    let ways = ["Off", "On"];
    let (gentle, end) = switch(ui, from, y, "Gentle motion", "Soften camera turns and zooms.", ways, app.show.settings.gentle);
    if let Some(on) = gentle {
        app.show.settings.gentle = on;
    }
    let (held, end) = switch(ui, from, end + 9.0, "Freeze picture", "Hold one frame while the music keeps playing.", ways, app.show.settings.held);
    if let Some(on) = held {
        app.show.settings.held = on;
    }
    let (wall, end) = switch(ui, from, end + 9.0, "Second screen", "Open a picture-only window for a TV or projector.", ways, app.show.wall);
    if wall.is_some() {
        app.toggle_wall();
    }
    detail(face, ui, from, end + 10.0, More, "")
}

fn more(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let left = from.left();
    let mut y =
        detail(face, ui, from, from.top(), Setting::Texture, TEXTURES.iter().find(|t| t.id == app.show.settings.texture).map_or("Clean", |t| t.name)) + 14.0;
    let (spooky, end) = switch(ui, from, y, "Spooky mode", "Include darker scenes and skins.", ["Off", "On"], app.show.settings.spooky);
    if let Some(on) = spooky {
        app.show.set_spooky(on);
    }
    let (flash, end) = switch(ui, from, end + 14.0, "Strobe", "Off at every start. Hard flashing can cause seizures.", ["Off", "On"], app.show.strobe);
    match flash {
        Some(true) => app.ask = Some(Ask::Strobe),
        Some(false) => app.show.strobe = false,
        None => {}
    }
    y = end + 24.0;
    if !WEB {
        y = home(face, app, ui, from.with_min_y(y)) + 26.0;
    }
    let end = y - 14.0;
    y = text(
        ui,
        pos2(left, heading(ui, pos2(left, end + 26.0), "Take a trip") + 4.0),
        from.width(),
        SMALL,
        SOFT,
        "TV mode with a beginning and an end. It starts gently, goes a long way out and brings you back.",
    ) + 12.0;
    let names = TRIPS.map(|minutes| format!("{minutes} minutes"));
    let names: Vec<_> = names.iter().map(|name| (name.as_str(), false)).collect();
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(left, y), from.max), &names, face.now);
    if let Some(at) = pressed {
        app.go_dark(Some(TRIPS[at]));
    }
    y = heading(ui, pos2(left, end + 26.0), NAME);
    y = text(ui, pos2(left, y + 4.0), from.width(), SMALL, SOFT, "Free and open source. A star on GitHub helps other people find it.") + 12.0;
    let ways = [(Some(Icon::Star), "Star it on GitHub", false), (None, "Report a problem", false)];
    let (pressed, end) = signs(ui, Rect::from_min_max(pos2(left, y), from.max), &ways, face.now);
    match pressed {
        Some(0) => crate::here::open(HUB),
        Some(_) => crate::here::open(&format!("{HUB}/issues/new/choose")),
        None => {}
    }
    signed::show(ui, pos2(left, end + 14.0))
}

/// What only an installed Waveline can do, as far as it can on this kind of computer.
fn home(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let left = from.left();
    let own = app.show.settings.own.clone();
    let usual = ["Off", "On"];
    // Where the one before ended. The first begins at the top, each of the others a little below the one before it.
    let mut end: Option<f32> = None;
    let below = |end: Option<f32>, gap: f32| end.map_or(from.top(), |end| end + gap);

    if CAN.starts {
        let starts = app.home.starts;
        let about = "It waits next to the clock and listens to what you listened to last.";
        let (pressed, to) = switch(ui, from, below(end, 24.0), "Start with Windows", about, usual, starts);
        if let Some(on) = pressed {
            app.wishes.push(Wish::Starts(on));
        }
        end = Some(to);
    }

    if CAN.stays {
        let about = if app.home.keys[0] {
            "Closing the window leaves the music on, next to the clock. Ctrl Alt W opens and hides it from any app."
        } else {
            "Closing the window leaves the music on, next to the clock. The icon there opens it again."
        };
        let (pressed, to) = switch(ui, from, below(end, 24.0), "Keep going when closed", about, usual, own.stays);
        if let Some(on) = pressed {
            app.show.settings.own.stays = on;
        }
        end = Some(to);
    }

    if CAN.backdrop {
        let about = "The picture moves behind your desktop icons, on every screen. It rests under windows and games.";
        let (pressed, to) = switch(ui, from, below(end, 24.0), "Living wallpaper", about, usual, own.backdrop);
        if pressed.is_some() {
            app.toggle_backdrop();
        }
        end = Some(to);
    }

    if CAN.away {
        let y = text(
            ui,
            pos2(left, heading(ui, pos2(left, below(end, 24.0)), "Full screen when you walk away") + 4.0),
            from.width(),
            SMALL,
            SOFT,
            "After so many minutes without anybody. Move the mouse and everything is as you left it.",
        ) + 10.0;
        let names = AWAY.map(|minutes| format!("{minutes} minutes"));
        let mut all = vec![("Never", own.away.is_none())];
        all.extend(names.iter().zip(AWAY).map(|(name, minutes)| (name.as_str(), own.away == Some(minutes))));
        let (pressed, to) = chips(ui, Rect::from_min_max(pos2(left, y), from.max), &all, face.now);
        if let Some(at) = pressed {
            app.set_away(at.checked_sub(1).map(|at| AWAY[at]));
        }
        // What follows a row of choices keeps a little more distance.
        end = Some(to + 2.0);
    }

    if CAN.small {
        let small = app.home.small;
        let about = "Stays on top of everything, wherever you put it. Double-click it to go back.";
        let (pressed, to) = switch(ui, from, below(end, 24.0), "Small player", about, ["Off", "Open"], small);
        if pressed.is_some() {
            app.wishes.push(Wish::Small);
        }
        end = Some(to);
    }

    if CAN.clip {
        let about = if app.home.keys[1] {
            "Something looked great? Press B, or Ctrl Alt B in any app, and it is a video."
        } else {
            "Something looked great? Press B and it is a video."
        };
        let (pressed, mut to) = switch(ui, from, below(end, 24.0), "Remember the last 30 seconds", about, usual, own.before);
        if let Some(on) = pressed {
            app.show.settings.own.before = on;
        }
        if app.home.kept.is_some_and(|kept| kept > 1.0) {
            let (pressed, below) = signs(ui, Rect::from_min_max(pos2(left, to + 10.0), from.max), &[(Some(Icon::Clip), "Save them now", false)], face.now);
            if pressed.is_some() {
                app.wishes.push(Wish::Before);
            }
            to = below;
        }

        let (pressed, to) = switch(ui, from, to + 24.0, "Shape of videos", "Tall is what Reels, Shorts and TikTok want.", ["Wide", "Tall"], own.tall);
        if let Some(on) = pressed.filter(|_| app.clip.is_none()) {
            app.show.settings.own.tall = on;
        }
        end = Some(to);
    }

    if CAN.lamps {
        let words = if !own.lamps {
            "They glow in the colours of the scene and move with the music, softly.".to_string()
        } else if !app.is_on() {
            "They start with the music.".to_string()
        } else if app.home.lamps.is_empty() {
            "No lights found yet. Waveline finds what Windows lists under Dynamic Lighting, and what Razer Synapse or OpenRGB looks after while it is open."
                .to_string()
        } else {
            format!("Glowing now: {}.", app.home.lamps.join(", "))
        };
        let (pressed, to) = switch(ui, from, below(end, 24.0), "Keyboard and mouse lights", &words, usual, own.lamps);
        if let Some(on) = pressed {
            app.show.settings.own.lamps = on;
        }
        end = Some(to);
    }

    if app.home.updates {
        let about = if cfg!(target_os = "linux") {
            "Get stable releases from GitHub in the background. New versions open next time. Playback continues."
        } else {
            "New versions come from GitHub and move in when you close Waveline, open it, or nobody is there. Never during a song."
        };
        let (pressed, mut to) = switch(ui, from, below(end, 24.0), "Update by itself", about, usual, own.newer);
        if let Some(on) = pressed {
            app.show.settings.own.newer = on;
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            if app.show.settings.own.newer && app.home.newer.is_none() {
                let check = chip(ui, pos2(left, to + 10.0), None, "Check now", false, face.now);
                app.home.check_now |= check.clicked();
                to = check.rect.bottom();
            }
        }
        if let Some(version) = app.home.newer.clone() {
            let name = if cfg!(target_os = "linux") { "Restart now".into() } else { format!("Restart as Waveline {version}") };
            let (pressed, below) = chips(ui, Rect::from_min_max(pos2(left, to + 10.0), from.max), &[(&name, true)], face.now);
            if pressed.is_some() {
                app.wishes.push(Wish::Renew);
            }
            to = below;
        }
        end = Some(to);
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if !app.home.update_status.is_empty() {
        let gap = if app.home.updates { 8.0 } else { 24.0 };
        end = Some(text(ui, pos2(left, below(end, gap)), from.width(), SMALL, SOFT, &app.home.update_status));
    }
    // With nothing here, what comes after it begins at the top.
    end.unwrap_or(from.top() - 26.0)
}

fn hear(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let now = app.ear.source().cloned();
    let sign = |source: &Source| match source {
        Source::Microphone => Icon::Mic,
        Source::Tab | Source::Here | Source::App(_) => Icon::App,
        Source::Device(device) if device.way == Way::Room => Icon::Mic,
        Source::Everything | Source::Mix | Source::Device(_) => Icon::Loud,
    };
    let mut all: Vec<(Source, String, &str)> = REST.iter().map(|(source, name, about)| (source.clone(), (*name).to_string(), *about)).collect();
    if !WEB {
        let mut players = app.players();
        // Whatever is chosen stays in the list when it is closed, and Spotify is always there.
        let chosen = if let Some(Source::App(program)) = &now { Some(program.clone()) } else { None };
        for program in chosen.into_iter().chain([SPOTIFY.to_string()]) {
            if !players.iter().any(|player| player.program == program) {
                players.push(crate::sound::Player { name: app.called(&program), program, plays: false });
            }
        }
        players.sort_by_key(|player| player.program != SPOTIFY);
        let players =
            players.into_iter().map(|player| (Source::App(player.program), player.name, if player.plays { "Has its sound on now" } else { "Quiet right now" }));
        // Between everything and the microphone.
        all.splice(1..1, players);
    }
    all.retain(|(source, ..)| can(source));
    let mut y = text(ui, from.min, from.width(), SMALL, FAINT, ABOUT) + 12.0;
    for (source, name, about) in all {
        let area = Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), 58.0));
        if row(ui, area, sign(&source), &name, about, now.as_ref() == Some(&source), face.now).clicked() {
            // There something has to be chosen first.
            if source == Source::Here {
                app.wishes.push(Wish::Music);
            } else {
                app.listen(source);
            }
        }
        y += 62.0;
    }
    if app.is_on() {
        // Beside Pause nobody could tell what a sign for this would stop.
        let (name, about) = if app.is_own() {
            ("Close your songs", "Back to the start. They stay in the queue")
        } else {
            ("Stop listening", "The music goes on, only Waveline rests")
        };
        if row(ui, Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), 58.0)), Icon::Stop, name, about, false, face.now).clicked() {
            app.leave();
            app.panel = Panel::None;
            return y;
        }
        y += 62.0;
    }
    if WEB {
        return y;
    }

    let mut devices = app.devices();
    if let Some(Source::Device(chosen)) = &now {
        // The same one has another number in another socket, and stays in the list when it is unplugged.
        match devices.iter().position(|device| device.id == chosen.id).or_else(|| devices.iter().position(|device| device.is(chosen))) {
            Some(at) => devices[at] = chosen.clone(),
            None => devices.push(chosen.clone()),
        }
    }
    let (out, into): (Vec<_>, Vec<_>) = devices.into_iter().partition(|device| device.way == Way::Out);
    let parts = [
        ("Plugged in", "A mixer, a turntable, a guitar: pick what it comes in on. Its sound goes nowhere but into the picture.", into),
        // With one pair of speakers this says the same as everything.
        ("One output", ONE, if out.len() > 1 { out } else { vec![] }),
    ];
    for (title, about, devices) in parts {
        if devices.is_empty() {
            continue;
        }
        y = heading(ui, pos2(from.left(), y + 20.0), title) + 4.0;
        y = text(ui, pos2(from.left(), y), from.width(), SMALL, FAINT, about) + 12.0;
        for device in devices {
            let (name, about) = device.parts();
            let (name, about, id) = (name.to_string(), about.to_string(), device.id.clone());
            let source = Source::Device(device);
            let area = Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), 58.0));
            // Two of the same kind have the same name.
            let on = now.as_ref() == Some(&source);
            if row_as(ui, area, &id, sign(&source), &name, &about, on, face.now).clicked() {
                app.listen(source);
            }
            y += 62.0;
        }
    }
    y
}

/// How far apart the songs of the queue are.
const STEP: f32 = 58.0;
/// More covers than this are not kept at once.
const COVERS: usize = 200;

/// What the list of songs has to remember.
#[derive(Default)]
pub struct Rows {
    covers: HashMap<u64, TextureHandle>,
    history: HashMap<String, TextureHandle>,
    /// The song that is being moved, and how far below its top it is held.
    held: Option<(u64, f32)>,
    /// The list was looked at in the last picture.
    pub seen: bool,
}

/// An outside player owns its queue. Only display what it actually told us.
fn external(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let mut y = from.top();
    let left = from.left();
    let on = app.on();
    let current = on.as_ref().and_then(|on| on.song.as_ref());
    if let Some(on) = &on {
        let (mut beside, mut under) = (left, y);
        if let Some(song) = current {
            if let Some(cover) = &song.cover {
                if face.cover.as_ref().is_none_or(|(id, _)| id != &song.id) {
                    let picture = ColorImage::from_rgba_unmultiplied([COVER as usize; 2], &cover.dots);
                    face.cover = Some((song.id.clone(), ui.ctx().load_texture("cover", picture, TextureOptions::LINEAR)));
                }
                if let Some((_, texture)) = &face.cover {
                    let area = Rect::from_min_size(from.min, egui::Vec2::splat(112.0));
                    egui::Image::new(texture).corner_radius(10.0).paint_at(ui, area);
                    (beside, under) = (area.right() + 16.0, area.bottom());
                }
            }
        }
        let room = from.right() - beside;
        let mut title = voice(20.0, 650.0, 106.0, -0.02).wrapped(&on.title, WHITE, room);
        title.wrap.max_rows = 2;
        y = put(ui, pos2(beside, y), Align2::LEFT_TOP, title).bottom() + 2.0;
        y = put(ui, pos2(beside, y), Align2::LEFT_TOP, BODY.cut(&on.detail, SOFT, room)).bottom() + 10.0;
        if let Some(name) = current.and_then(|song| song.raise.as_deref()) {
            let open = chip(ui, pos2(beside, y), Some(Icon::Out), &format!("Open {name}"), false, face.now);
            if open.clicked() {
                app.press(Press::Raise);
            }
            y = open.rect.bottom();
        }
        y = y.max(under) + 12.0;
    }
    y = heading(ui, pos2(left, y + 6.0), "Played before") + 10.0;
    let mut earlier = app.recent.iter().skip(usize::from(current.is_some_and(|s| app.recent.first().is_some_and(|last| s.id == last.id)))).take(30).peekable();
    if earlier.peek().is_none() {
        y = text(ui, pos2(left, y), from.width(), SMALL, FAINT, "The songs you play will show up here.") + 10.0;
    }
    face.songs.history.retain(|id, _| app.recent.iter().any(|s| &s.id == id));
    for old in earlier {
        let area = Rect::from_min_size(pos2(left, y), egui::Vec2::splat(40.0));
        if let Some(cover) = &old.cover {
            let texture = face.songs.history.entry(old.id.clone()).or_insert_with(|| {
                let image = ColorImage::from_rgba_unmultiplied([COVER as usize; 2], &cover.dots);
                ui.ctx().load_texture("earlier", image, TextureOptions::LINEAR)
            });
            egui::Image::new(&*texture).corner_radius(5.0).paint_at(ui, area);
        } else {
            ui.painter().rect_filled(area, 5.0, film(0.08));
            Icon::Look.paint(ui.painter(), area.center(), 20.0, FAINT);
        }
        let x = left + 52.0;
        put(ui, pos2(x, y), Align2::LEFT_TOP, LABEL.cut(&old.title, WHITE, from.right() - x));
        put(ui, pos2(x, y + 20.0), Align2::LEFT_TOP, SMALL.cut(&old.artist, SOFT, from.right() - x));
        y += 52.0;
    }
    let open = chip(ui, pos2(left, y + 10.0), Some(Icon::Add), "Play your files", false, face.now);
    if open.clicked() {
        app.choose_instead();
    }
    open.rect.bottom()
}

fn queue(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let mut y = from.top();
    let own = app.is_own();
    if app.is_on() && !own {
        return external(face, app, ui, from);
    }
    let ways = [(Some(Icon::Add), "Add songs", false), (Some(Icon::Add), "Add a folder", false)];
    let (pressed, end) = signs(ui, Rect::from_min_max(pos2(from.left(), y), from.max), &ways, face.now);
    if let Some(at) = pressed {
        app.choose(at == 1);
    }
    y = songs(face, app, ui, Rect::from_min_max(pos2(from.left(), end + 14.0), from.max), own);
    if app.songs.queue.tracks().is_empty() {
        y = text(
            ui,
            pos2(from.left(), y + 4.0),
            from.width(),
            BODY,
            SOFT,
            if WEB {
                "Drop songs or folders anywhere on the page, or add them here."
            } else {
                "Drop songs or folders anywhere on the window, or add them here."
            },
        ) + 14.0;
    }
    let repeat = match app.songs.queue.repeat {
        Repeat::Off => "Repeat",
        Repeat::All => "Repeat all",
        Repeat::One => "Repeat one",
    };
    let shuffle = app.songs.queue.shuffle();
    let mut ways = vec![(Some(Icon::Shuffle), "Shuffle", shuffle), (Some(Icon::Repeat), repeat, repeat != "Repeat")];
    if !app.songs.has_all_demos() {
        ways.push((None, "Bring back the demos", false));
    }
    let (pressed, end) = signs(ui, Rect::from_min_max(pos2(from.left(), y + 10.0), from.max), &ways, face.now);
    match pressed {
        Some(0) => app.songs.queue.set_shuffle(!shuffle),
        Some(1) => app.songs.step_repeat(),
        Some(_) => app.songs.all_demos(),
        None => {}
    }
    text(ui, pos2(from.left(), end + 16.0), from.width(), SMALL, FAINT, "Songs you add stay on this device and come back next time.")
}

fn songs(face: &mut Face, app: &mut App, ui: &Ui, from: Rect, own: bool) -> f32 {
    let queue = &app.songs.queue;
    let current = queue.current().map(|track| track.id);
    let upcoming: Vec<u64> = queue.upcoming().into_iter().map(|track| track.id).collect();
    let coming: HashSet<u64> = upcoming.iter().copied().collect();
    let (shuffle, next) = (queue.shuffle(), app.songs.after(&upcoming).filter(|_| own));
    let all: Vec<u64> = queue.tracks().iter().map(|track| track.id).collect();
    // Shuffled songs are listed in the order they will play, so the list never says one thing and does another.
    let order: Vec<u64> = match current.filter(|_| shuffle) {
        Some(current) => {
            let past = all.iter().copied().filter(|id| *id != current && !coming.contains(id));
            [current].into_iter().chain(upcoming.iter().copied().filter(|id| *id != current)).chain(past).collect()
        }
        None => all,
    };
    // A finger on a song moves the list. It takes the song along by its cover.
    let finger = ui.input(|input| input.has_touch_screen());
    let pointer = ui.input(|input| input.pointer.latest_pos());
    let (mut remove, mut pick, mut shift) = (None, None, None);
    if face.songs.covers.len() > COVERS {
        face.songs.covers.clear();
    }
    // The one that is held is drawn last, over the others.
    // It opens where the music is.
    if let Some(at) = order.iter().position(|id| current == Some(*id)).filter(|_| !std::mem::replace(&mut face.songs.seen, true)) {
        let place = Rect::from_min_size(from.min + vec2(0.0, at as f32 * STEP), vec2(from.width(), STEP));
        ui.scroll_to_rect_animation(place, None, egui::style::ScrollAnimation::none());
    }
    // Wherever the button was let go, also outside the list or with the list closed, the song stays where it is.
    let holds = ui.input(|input| input.pointer.any_down() || input.pointer.any_released());
    let held = face.songs.held.filter(|(id, _)| holds && order.contains(id));
    face.songs.held = held;
    if let Some(pointer) = held.and(pointer) {
        pull(ui, pointer.y, from.top(), from.top() + order.len() as f32 * STEP);
    }
    let places = order.iter().enumerate().filter(|(_, id)| held.is_none_or(|(held, _)| held != **id));
    let last = order.iter().enumerate().filter(|(_, id)| held.is_some_and(|(held, _)| held == **id));
    for (i, id) in places.chain(last) {
        let home = from.top() + i as f32 * STEP;
        // Songs make room for each other instead of jumping.
        let mut top = home - from.top();
        top = from.top() + ui.ctx().animate_value_with_time(ui.scope_id().with(("place", id)), top, 0.16);
        let lifted = held.filter(|(held, _)| held == id).zip(pointer);
        if let Some(((_, below), pointer)) = lifted {
            top = (pointer.y - below).clamp(from.top(), from.top() + (order.len() - 1) as f32 * STEP);
            let to = ((top - from.top()) / STEP).round() as usize;
            if to != i {
                shift = Some((*id, to));
            }
        }
        let area = Rect::from_min_size(pos2(from.left() - 8.0, top), vec2(from.width() + 16.0, STEP - 4.0));
        if lifted.is_none() && !ui.is_rect_visible(area.expand(STEP)) {
            continue;
        }
        let Some(track) = app.songs.queue.find(*id).cloned() else { continue };
        let on = own && current == Some(*id);
        let past = own && !on && !coming.contains(id);
        let main = area.with_max_x(area.right() - 40.0);
        let response = ui.interact(main, ui.scope_id().with(("song", id)), if shuffle || finger { Sense::click() } else { Sense::click_and_drag() });
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let grip = if finger && !shuffle {
            ui.interact(area.with_max_x(area.left() + 54.0), ui.scope_id().with(("grip", id)), Sense::drag())
        } else {
            response.clone()
        };
        let label = format!("{}, {}", track.title, if track.artist.is_empty() { "Unknown artist" } else { &track.artist });
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
        let warm = warmth(ui, &response);
        if lifted.is_some() {
            ui.painter().rect_filled(area, 14.0, Color32::from_rgb(38, 36, 35));
        } else {
            ui.painter().rect_filled(area, 14.0, film(if on { 0.12 } else { 0.07 * warm }));
        }
        let clear = if past { 0.5 + 0.5 * warm } else { 1.0 };
        let art = Rect::from_min_size(area.min + vec2(8.0, 7.0), egui::Vec2::splat(40.0));
        if let (false, Some(cover)) = (face.songs.covers.contains_key(id), app.songs.cover(*id)) {
            let picture = ColorImage::from_rgba_unmultiplied([COVER as usize; 2], &cover.dots);
            face.songs.covers.insert(*id, ui.ctx().load_texture("song", picture, TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear))));
        }
        if let Some(texture) = face.songs.covers.get(id) {
            egui::Image::new(texture).corner_radius(4.0).tint(WHITE.gamma_multiply(clear)).paint_at(ui, art);
        } else {
            ui.painter().rect_filled(art, 4.0, film(0.08));
            let icon = if on && app.songs.playing() { Icon::Pause } else { Icon::Play };
            icon.paint(ui.painter(), art.center(), 18.0, super::parts::mix(SOFT, WHITE, warm.max(if on { 1.0 } else { 0.0 })).gamma_multiply(clear));
        }
        let small = voice(13.0, 420.0, 100.0, 0.0);
        let time = if next == Some(*id) && !on {
            "Next".to_string()
        } else if track.seconds > 0.0 {
            super::parts::clock(track.seconds)
        } else {
            String::new()
        };
        let time = put(ui, pos2(main.right() - 6.0, area.center().y), Align2::RIGHT_CENTER, small.job(&time, SOFT.gamma_multiply(clear)));
        let (left, y) = (art.right() + 12.0, area.center().y + 1.0);
        let room = time.left() - 12.0 - left;
        put(ui, pos2(left, y), Align2::LEFT_BOTTOM, Voice { weight: 560.0, line: 1.25, ..LABEL }.cut(&track.title, WHITE.gamma_multiply(clear), room));
        let artist = if track.artist.is_empty() { "Unknown artist" } else { &track.artist };
        put(ui, pos2(left, y), Align2::LEFT_TOP, small.line(1.3).cut(artist, SOFT.gamma_multiply(clear), room));
        super::parts::edge(ui, area, 14.0, face.now);
        ring(ui, &response, 14.0);
        if round(ui, pos2(area.right() - 21.0, area.center().y), 32.0, Icon::Close, &format!("Remove {} ({id})", track.title), false).clicked() {
            remove = Some(*id);
        }
        if response.clicked() {
            pick = Some(*id);
        }
        if let (true, Some(pointer)) = (grip.drag_started(), pointer) {
            face.songs.held = Some((*id, pointer.y - top));
        }
        if grip.drag_stopped() {
            face.songs.held = None;
        }
        if response.has_focus() {
            let filter = egui::EventFilter { vertical_arrows: ui.input(|input| input.modifiers.alt), ..Default::default() };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
            let (up, down, gone) = ui.input(|input| {
                let moves = |key| input.modifiers.alt && !shuffle && input.key_pressed(key);
                (moves(egui::Key::ArrowUp), moves(egui::Key::ArrowDown), input.key_pressed(egui::Key::Delete))
            });
            match (up, down) {
                (true, _) if i > 0 => shift = Some((*id, i - 1)),
                (_, true) => shift = Some((*id, i + 1)),
                _ => {}
            }
            if gone {
                remove = Some(*id);
            }
        }
    }
    if let Some((id, to)) = shift {
        app.songs.queue.shift(id, to);
    }
    if let Some(id) = pick {
        app.pick(id);
    }
    if let Some(id) = remove {
        app.remove(id);
    }
    from.top() + order.len() as f32 * STEP
}

/// A song that is held at the edge of the list pulls the rest of it along, faster further out.
fn pull(ui: &Ui, pointer: f32, first: f32, last: f32) {
    let seen = ui.clip_rect().y_range().shrink(32.0);
    let out = pointer - pointer.clamp(seen.min, seen.max.max(seen.min));
    if (out < 0.0 && first < seen.min) || (out > 0.0 && last > seen.max) {
        let by = out.clamp(-90.0, 90.0) * 10.0 * ui.input(|input| input.stable_dt).min(0.05);
        ui.scroll_with_delta_animation(vec2(0.0, -by), egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

fn shortcuts(ui: &Ui, from: Rect) -> f32 {
    let mut y = from.top();
    let mut group = "";
    for shortcut in SHORTCUTS.iter().filter(|shortcut| shortcut.is_here()) {
        if shortcut.group != group {
            group = shortcut.group;
            y = heading(ui, pos2(from.left(), y + 10.0), group) + 6.0;
        }
        put(ui, pos2(from.left(), y + 16.0), Align2::LEFT_CENTER, Voice { size: 14.0, ..BODY }.job(shortcut.label(), SOFT));
        let words = voice(12.0, 560.0, 100.0, 0.0).job(shortcut.shown, SOFT);
        let long = super::parts::size_of(ui, words.clone()).x.max(9.0) + 12.0;
        let place = Rect::from_min_max(pos2(from.right() - long, y + 6.0), pos2(from.right(), y + 26.0));
        ui.painter().rect_filled(place, 6.0, film(0.12));
        put(ui, place.center(), Align2::CENTER_CENTER, words);
        y += 32.0;
    }
    y
}
