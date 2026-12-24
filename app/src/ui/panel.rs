//! What opens at the right: the scenes and skins, what to listen to, and the keys.

use super::parts::{chip, chips, choice, heading, press_on, put, rainbow, ring, round, row, signs, slider, text, warmth};
use super::Face;
use crate::app::{App, Ask, Panel, Tab, Wish, SPOTIFY};
use crate::here::ear::{can, ABOUT, REST};
use crate::icons::Icon;
use crate::keys::SHORTCUTS;
use crate::playing::COVER;
use crate::sound::Source;
use crate::theme::{film, voice, Voice, BODY, FAINT, HEAD, LABEL, SMALL, SOFT, WHITE};
use crate::WEB;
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
        for (id, picture) in coming.try_iter().take(2) {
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
    ui.painter().rect_filled(area, 24.0, Color32::from_rgba_unmultiplied(14, 13, 13, 247));
    ui.painter().rect_stroke(area, 24.0, Stroke::new(1.0, film(0.15)), StrokeKind::Inside);
    let inside = area.shrink(22.0);
    let top = match app.panel {
        Panel::Look => tabs(app, ui, inside),
        Panel::Hear => put(ui, inside.min, Align2::LEFT_TOP, HEAD.job("Listen to", WHITE)).bottom(),
        Panel::Queue => put(ui, inside.min, Align2::LEFT_TOP, HEAD.job("Queue", WHITE)).bottom(),
        _ => put(ui, inside.min, Align2::LEFT_TOP, HEAD.job("Shortcuts", WHITE)).bottom(),
    } + 14.0;
    if round(ui, pos2(area.right() - 34.0, area.top() + 34.0), 44.0, Icon::Close, "Close", false).clicked() {
        app.panel = Panel::None;
    }
    let mut foot = area.bottom() - 10.0;
    if app.panel == Panel::Look {
        foot -= 50.0;
        ui.painter().hline(inside.x_range(), foot, Stroke::new(1.0, film(0.15)));
        let auto = app.show.settings.auto;
        let mut all = vec![("Off", auto.is_none())];
        all.extend(Pace::ALL.map(|(pace, name)| (name, auto == Some(pace))));
        let (picked, left) = choice(ui, pos2(inside.right(), foot + 28.0), &all);
        let long = ["Change by itself", "By itself"].map(|words| LABEL.job(words, WHITE));
        if let Some(words) = long.into_iter().find(|words| super::parts::size_of(ui, words.clone()).x + 10.0 < left - inside.left()) {
            put(ui, pos2(inside.left(), foot + 28.0), Align2::LEFT_CENTER, words);
        }
        if let Some(at) = picked {
            app.show.set_auto(at.checked_sub(1).map(|at| Pace::ALL[at].0));
        }
    }
    // Wide enough that the ring around a card is not cut off.
    let list = Rect::from_min_max(pos2(area.left() + 10.0, top), pos2(area.right() - 8.0, foot));
    let mut part = ui.new_child(UiBuilder::new().max_rect(list));
    ScrollArea::vertical().id_salt((app.panel as u8, app.tab as u8)).auto_shrink(false).show(&mut part, |ui| {
        let left = ui.max_rect().left() + 12.0;
        let from = Rect::from_min_max(pos2(left, ui.max_rect().top() + 4.0), pos2(left + inside.width(), f32::INFINITY));
        let end = match (app.panel, app.tab) {
            (Panel::Look, Tab::Scenes) => scenes(face, app, ui, from),
            (Panel::Look, Tab::Skins) => skins(face, app, ui, from),
            (Panel::Look, Tab::Mix) => mix(face, app, ui, from),
            (Panel::Look, Tab::Tv) => tv(face, app, ui, from),
            (Panel::Look, Tab::Home) => home(face, app, ui, from),
            (Panel::Hear, _) => hear(face, app, ui, from),
            (Panel::Queue, _) => queue(face, app, ui, from),
            _ => shortcuts(ui, from),
        };
        ui.allocate_rect(Rect::from_min_max(from.min, pos2(from.right(), end + 12.0)), Sense::hover());
    });
}

fn tabs(app: &mut App, ui: &Ui, inside: Rect) -> f32 {
    let (mut x, mut bottom) = (inside.left(), inside.top());
    let all = [(Tab::Scenes, "Scenes"), (Tab::Skins, "Skins"), (Tab::Mix, "Mix"), (Tab::Tv, "TV"), (Tab::Home, "PC")];
    let all = &all[..all.len() - usize::from(WEB)];
    // Beside them is the way out, and on a narrow phone they make themselves small for it.
    let long: f32 = all.iter().map(|(_, name)| super::parts::size_of(ui, HEAD.job(name, WHITE)).x).sum();
    let head = Voice { size: HEAD.size * ((inside.width() - 26.0 - 18.0 * (all.len() - 1) as f32) / long).min(1.0), ..HEAD };
    for &(tab, name) in all {
        let size = super::parts::size_of(ui, head.job(name, WHITE));
        let area = Rect::from_min_size(pos2(x, inside.top()), size);
        let response = press_on(ui, area, ("tab", name), name, app.tab == tab);
        let strength = if app.tab == tab { 1.0 } else { warmth(ui, &response) };
        put(ui, area.min, Align2::LEFT_TOP, head.job(name, super::parts::mix(FAINT, WHITE, strength)));
        ring(ui, &response, 6.0);
        if response.clicked() {
            app.tab = tab;
        }
        x += size.x + 18.0;
        bottom = area.bottom();
    }
    bottom
}

struct Card<'a> {
    folder: &'a str,
    id: &'static str,
    name: &'a str,
    key: Option<usize>,
    on: bool,
}

/// Pictures in two columns. Says which was pressed and where they ended.
fn cards<'a>(face: &mut Face, ui: &Ui, from: Rect, all: impl Iterator<Item = Card<'a>>) -> (Option<&'static str>, f32) {
    face.pictures.take(ui);
    let wide = (from.width() - 10.0) / 2.0;
    let (high, mut pressed, mut end) = ((wide * 9.0 / 16.0).round() + 37.0, None, from.top());
    for (i, card) in all.enumerate() {
        let at = from.min + vec2((i % 2) as f32 * (wide + 10.0), (i / 2) as f32 * (high + 10.0));
        let area = Rect::from_min_size(at, vec2(wide, high));
        end = area.bottom();
        if !ui.is_rect_visible(area.expand(80.0)) {
            continue;
        }
        let response = press_on(ui, area, (card.folder, card.id), card.name, card.on);
        let warm = warmth(ui, &response).max(if card.on { 1.0 } else { 0.0 });
        ui.painter().rect_filled(area, 14.0, Color32::BLACK);
        let picture = Rect::from_min_size(at, vec2(wide, high - 37.0));
        if let Some(texture) = face.pictures.of(card.folder, card.id) {
            let round = egui::CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 };
            egui::Image::new(texture).corner_radius(round).tint(Color32::from_white_alpha(191 + (64.0 * warm) as u8)).paint_at(ui, picture);
        }
        put(ui, pos2(at.x + 12.0, picture.bottom() + 18.0), Align2::LEFT_CENTER, Voice { weight: 560.0, ..LABEL }.cut(card.name, WHITE, wide - 50.0));
        if let Some(key) = card.key {
            let place = Rect::from_center_size(pos2(area.right() - 21.0, picture.bottom() + 18.0), vec2(22.0, 20.0));
            ui.painter().rect_filled(place, 6.0, film(0.12));
            put(ui, place.center(), Align2::CENTER_CENTER, voice(12.0, 560.0, 100.0, 0.0).job(&key.to_string(), SOFT));
        }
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

fn scenes(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let now = app.show.settings.scene;
    let all = SCENES.iter().enumerate().map(|(i, scene)| Card {
        folder: "scenes",
        id: scene.id,
        name: scene.name,
        key: (i < 9).then_some(i + 1),
        on: scene.id == now,
    });
    let (pressed, end) = cards(face, ui, from, all);
    if let Some(id) = pressed {
        app.show.set_scene(id);
    }
    end
}

fn skins(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let worn = app.show.skin().map(|skin| skin.id);
    let all = SKINS.iter().map(|skin| Card { folder: "skins", id: skin.id, name: skin.name, key: None, on: worn == Some(skin.id) });
    let (pressed, end) = cards(face, ui, from, all);
    if let Some(skin) = SKINS.iter().find(|skin| Some(skin.id) == pressed) {
        app.show.wear(skin);
    }
    end
}

fn mix(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let mut y = heading(ui, from.min, "Light") + 14.0;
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
    y += all.len().div_ceil(3) as f32 * 68.0 + 8.0;
    y = heading(ui, pos2(from.left(), y), "Trails") + 12.0;
    let settings = &mut app.show.settings;
    let names: Vec<_> = TRAILS.iter().map(|trail| (trail.name, trail.id == settings.trail)).collect();
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(from.left(), y), from.max), &names, face.now);
    settings.trail = pressed.map_or(settings.trail, |at| TRAILS[at].id);
    y = heading(ui, pos2(from.left(), end + 20.0), "Texture") + 12.0;
    let names: Vec<_> = TEXTURES.iter().map(|texture| (texture.name, texture.id == settings.texture)).collect();
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(from.left(), y), from.max), &names, face.now);
    settings.texture = pressed.map_or(settings.texture, |at| TEXTURES[at].id);
    y = put(ui, pos2(from.left(), end + 20.0), Align2::LEFT_TOP, LABEL.job("Strength", WHITE)).bottom() + 4.0;
    if let Some(value) = slider(ui, Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), 28.0)), "Strength", settings.intensity) {
        settings.intensity = value;
    }
    y += 40.0;
    let still = chip(ui, pos2(from.left(), y), None, if settings.held { "Let it move" } else { "Hold still" }, settings.held, face.now);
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

fn tv(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let (left, room) = (from.left(), from.width());
    let small = Voice { line: 1.45, ..voice(14.0, 420.0, 100.0, 0.0) };
    let part = |y: f32, name: &str, about: &str| text(ui, pos2(left, heading(ui, pos2(left, y), name) + 4.0), room, small, SOFT, about) + 12.0;
    let mut y = part(from.top(), "TV mode", "Only the picture, over the whole screen. Scenes and skins change with the music.");
    let wall = app.show.wall;
    let ways = [(Some(Icon::Tv), "Start TV mode", false), (Some(Icon::Out), if wall { "Close the other window" } else { "Show on another screen" }, wall)];
    let (pressed, end) = signs(ui, Rect::from_min_max(pos2(left, y), from.max), &ways, face.now);
    match pressed {
        Some(0) => app.go_dark(None),
        Some(_) => app.toggle_wall(),
        None => {}
    }
    y = part(end + 26.0, "Take a trip", "TV mode with a beginning and an end. It starts so gently you won’t notice, goes a long way out and brings you back.");
    let names = TRIPS.map(|minutes| format!("{minutes} minutes"));
    let names: Vec<_> = names.iter().map(|name| (name.as_str(), false)).collect();
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(left, y), from.max), &names, face.now);
    if let Some(at) = pressed {
        app.go_dark(Some(TRIPS[at]));
    }
    y = part(end + 26.0, "Someone in the dark", "In TV mode, or on another screen, somebody may be standing in the picture.");
    let company = app.show.settings.company;
    let (pressed, end) = chips(ui, Rect::from_min_max(pos2(left, y), from.max), &[("Let them in", company), ("Keep them out", !company)], face.now);
    if let Some(at) = pressed {
        app.show.settings.company = at == 0;
    }
    end
}

/// What it does on the computer it is installed on.
fn home(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let (left, room) = (from.left(), from.width());
    let small = Voice { line: 1.45, ..voice(14.0, 420.0, 100.0, 0.0) };
    let part = |y: f32, name: &str, about: &str| text(ui, pos2(left, heading(ui, pos2(left, y), name) + 4.0), room, small, SOFT, about) + 12.0;
    let choose = |y: f32, all: &[(&str, bool)]| chips(ui, Rect::from_min_max(pos2(left, y), from.max), all, face.now);
    let own = app.show.settings.own.clone();

    let mut y =
        part(from.top(), "Living wallpaper", "The picture moves behind your desktop icons, on every screen. It rests under windows and while you play a game.");
    let (pressed, end) = choose(y, &[("On the desktop", own.backdrop), ("Off", !own.backdrop)]);
    if pressed.is_some_and(|at| (at == 0) != own.backdrop) {
        app.toggle_backdrop();
    }

    y = part(
        end + 26.0,
        "When you walk away",
        "Music gets the whole screen once nobody has touched anything for a while. Move the mouse and everything is as you left it.",
    );
    let names = AWAY.map(|minutes| format!("After {minutes} min"));
    let mut all = vec![("Never", own.away.is_none())];
    all.extend(names.iter().zip(AWAY).map(|(name, minutes)| (name.as_str(), own.away == Some(minutes))));
    let (pressed, end) = choose(y, &all);
    if let Some(at) = pressed {
        app.set_away(at.checked_sub(1).map(|at| AWAY[at]));
    }

    y = part(end + 26.0, "Small player", "Stays on top of everything, wherever you put it. Double-click it to go back.");
    if choose(y, &[("Open the small player", false)]).0.is_some() {
        app.wishes.push(Wish::Small);
    }

    y = part(
        y + 36.0 + 26.0,
        "The last 30 seconds",
        if app.home.keys[1] {
            "Something looked great? Press B, or Ctrl Alt B in any app, and it is a video."
        } else {
            "Something looked great? Press B and it is a video."
        },
    );
    let (pressed, mut end) = choose(y, &[("Remember them", own.before), ("Don’t", !own.before)]);
    if let Some(at) = pressed {
        app.show.settings.own.before = at == 0;
    }
    if app.home.kept.is_some_and(|kept| kept > 1.0) {
        let (pressed, below) = signs(ui, Rect::from_min_max(pos2(left, end + 8.0), from.max), &[(Some(Icon::Clip), "Save them now", false)], face.now);
        if pressed.is_some() {
            app.wishes.push(Wish::Before);
        }
        end = below;
    }

    y = part(end + 26.0, "Shape of your videos", "Clips and the last 30 seconds, as large as Reels, Shorts and TikTok want them.");
    let (pressed, end) = choose(y, &[("Wide", !own.tall), ("Tall, for phones", own.tall)]);
    if let Some(at) = pressed.filter(|_| app.clip.is_none()) {
        app.show.settings.own.tall = at == 1;
    }

    y = part(end + 26.0, "Keyboard and mouse lights", "They glow in the colours of the scene and move with the music, softly.");
    let (pressed, mut end) = choose(y, &[("Glow along", own.lamps), ("Leave them", !own.lamps)]);
    if let Some(at) = pressed {
        app.show.settings.own.lamps = at == 0;
    }
    if own.lamps {
        let words = if !app.is_on() {
            "They start with the music.".to_string()
        } else if app.home.lamps.is_empty() {
            "No lights found yet. Waveline finds what Windows lists under Dynamic Lighting, and what Razer Synapse or OpenRGB looks after while it is open."
                .to_string()
        } else {
            format!("Glowing now: {}.", app.home.lamps.join(", "))
        };
        end = text(ui, pos2(left, end + 10.0), room, SMALL, FAINT, &words);
    }

    y = part(end + 26.0, "Close button", "Next to the clock Waveline keeps playing, and one press brings it back.");
    let (pressed, end) = choose(y, &[("Closes Waveline", !own.stays), ("Moves it next to the clock", own.stays)]);
    if let Some(at) = pressed {
        app.show.settings.own.stays = at == 1;
    }
    let words =
        if app.home.keys[0] { "Ctrl Alt W opens and hides it from any app." } else { "Another app already uses Ctrl Alt W, so only the icon opens it." };
    let end = text(ui, pos2(left, end + 10.0), room, SMALL, FAINT, words);

    y = part(end + 26.0, "Start with Windows", "It waits next to the clock and listens to what you listened to last.");
    let starts = app.home.starts;
    let (pressed, mut end) = choose(y, &[("Start with Windows", starts), ("Only when I open it", !starts)]);
    if let Some(at) = pressed.filter(|at| (*at == 0) != starts) {
        app.wishes.push(Wish::Starts(at == 0));
    }

    if app.home.updates {
        y = part(
            end + 26.0,
            "Updates",
            "Twice a day Waveline asks GitHub whether there is a newer version, and gets it ready. It only moves in when you say so.",
        );
        let (pressed, below) = choose(y, &[("Look for updates", own.newer), ("Don’t look", !own.newer)]);
        if let Some(at) = pressed {
            app.show.settings.own.newer = at == 0;
        }
        end = below;
        if let Some(version) = app.home.newer.clone() {
            let name = format!("Restart as Waveline {version}");
            let (pressed, below) = choose(end + 8.0, &[(&name, false)]);
            if pressed.is_some() {
                app.wishes.push(Wish::Renew);
            }
            end = below;
        }
    }
    text(ui, pos2(left, end + 16.0), room, SMALL, FAINT, concat!("Waveline ", env!("CARGO_PKG_VERSION")))
}

fn hear(face: &Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let now = app.ear.source().cloned();
    let sign = |source: &Source| match source {
        Source::Microphone => Icon::Mic,
        Source::Tab | Source::Here | Source::App(_) => Icon::App,
        Source::Everything => Icon::Loud,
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
    /// The song that is being moved, and how far below its top it is held.
    held: Option<(u64, f32)>,
    /// The list was looked at in the last picture.
    pub seen: bool,
}

fn queue(face: &mut Face, app: &mut App, ui: &Ui, from: Rect) -> f32 {
    let mut y = from.top();
    let own = app.is_own();
    if app.is_on() && !own {
        let words = match (app.ear.source(), app.on().filter(|on| on.song.is_some())) {
            (Some(Source::Microphone), _) => "Waveline hears the room, so it cannot know the song or what comes next.".to_string(),
            (_, Some(on)) => format!("“{}” is playing. What comes next stays in the app that plays it.", on.title),
            _ => "Waveline hears the sound, but nothing says which song it is or what comes next.".to_string(),
        };
        y = text(ui, pos2(from.left(), y), from.width(), SMALL, FAINT, &words) + 18.0;
        y = heading(ui, pos2(from.left(), y), "Your songs") + 12.0;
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
    let (shuffle, next) = (queue.shuffle(), app.songs.after().filter(|_| own));
    let all: Vec<u64> = queue.tracks().iter().map(|track| track.id).collect();
    // Shuffled songs are listed in the order they will play, so the list never says one thing and does another.
    let order: Vec<u64> = match current.filter(|_| shuffle) {
        Some(current) => {
            let past = all.iter().copied().filter(|id| *id != current && !coming.contains(id));
            [current].into_iter().chain(upcoming.iter().copied().filter(|id| *id != current)).chain(past).collect()
        }
        None => all,
    };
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
    let held = face.songs.held.filter(|(id, _)| order.contains(id));
    face.songs.held = held;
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
        if !ui.is_rect_visible(area.expand(STEP)) {
            continue;
        }
        let Some(track) = app.songs.queue.find(*id).cloned() else { continue };
        let on = own && current == Some(*id);
        let past = own && !on && !coming.contains(id);
        let main = area.with_max_x(area.right() - 40.0);
        let response = ui.interact(main, ui.scope_id().with(("song", id)), if shuffle { Sense::click() } else { Sense::click_and_drag() });
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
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
        if let (true, Some(pointer)) = (response.drag_started(), pointer) {
            face.songs.held = Some((*id, pointer.y - top));
        }
        if response.drag_stopped() {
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
