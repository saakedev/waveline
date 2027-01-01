//! What is on the stage and why: what somebody chose, what changes by itself, and what is remembered until next time.

use crate::director::{pick, Change, Director, Pace, Spec};
use crate::trip::Trip;
use serde_json::{json, Value};
use stage::lights::{lights, Light};
use stage::scenes::{self, Entry, SCENES};
use stage::skins::{Skin, SKINS};
use stage::textures::TEXTURES;
use stage::trails::TRAILS;
use stage::{Chance, Company, Engine};
use std::collections::HashMap;

/// The light made from the cover of the song.
pub const COVER: &str = "cover";

/// Everything that outlasts a visit.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub scene: &'static str,
    pub light: &'static str,
    pub texture: &'static str,
    pub trail: &'static str,
    /// How hard the music hits the picture, 0 to 1.
    pub intensity: f64,
    pub auto: Option<Pace>,
    pub volume: f64,
    pub held: bool,
    /// Keep the music moving without quick camera turns and plunges.
    pub gentle: bool,
    /// Somebody has read what a dark room full of this can do.
    pub warned: bool,
    /// The dark side: its scenes and skins, and somebody who may be standing in a dark room.
    pub spooky: bool,
    /// What the app listened to last: `everything`, or the name of a program.
    pub hears: String,
    /// What only the app has: see [`Own`].
    pub own: Own,
}

/// What Waveline does on a computer beyond its window. A page can do none of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// The picture lies behind the icons of the desktop.
    pub backdrop: bool,
    /// After so many minutes without anybody, music gets the whole screen.
    pub away: Option<u32>,
    /// The last thirty seconds are kept, in case somebody wants them.
    pub before: bool,
    /// Videos stand upright, for phones.
    pub tall: bool,
    /// Keyboards and mice with lights in them glow along.
    pub lamps: bool,
    /// Closing the window leaves Waveline next to the clock.
    pub stays: bool,
    /// It looks for a newer Waveline and lets it move in.
    pub newer: bool,
    /// Where the window was: left, top, width and height.
    pub window: Option<[i32; 4]>,
    /// Where the small player was.
    pub small: Option<[i32; 2]>,
    /// The version that was opened last.
    pub last: Option<[i32; 3]>,
}

impl Default for Own {
    fn default() -> Self {
        Self { backdrop: false, away: None, before: false, tall: false, lamps: false, stays: false, newer: true, window: None, small: None, last: None }
    }
}

/// The minutes somebody can choose for [`Own::away`].
pub const AWAY: [u32; 3] = [2, 5, 10];

impl Own {
    fn read(saved: &Value) -> Self {
        let usual = Self::default();
        let yes = |name: &str, usual: bool| saved[name].as_bool().unwrap_or(usual);
        let numbers = |name: &str| saved[name].as_array().map(|all| all.iter().filter_map(|one| one.as_i64()).map(|one| one as i32).collect::<Vec<_>>());
        Self {
            backdrop: yes("backdrop", usual.backdrop),
            away: saved["away"].as_u64().map(|minutes| minutes as u32).filter(|minutes| AWAY.contains(minutes)),
            before: yes("before", usual.before),
            tall: yes("tall", usual.tall),
            lamps: yes("lamps", usual.lamps),
            stays: yes("stays", usual.stays),
            newer: yes("newer", usual.newer),
            window: numbers("window").and_then(|all| all.try_into().ok()),
            small: numbers("small").and_then(|all| all.try_into().ok()),
            last: numbers("last").and_then(|all| all.try_into().ok()),
        }
    }

    fn write(&self) -> Value {
        json!({
            "backdrop": self.backdrop, "away": self.away, "before": self.before, "tall": self.tall, "lamps": self.lamps, "stays": self.stays,
            "newer": self.newer, "window": self.window, "small": self.small, "last": self.last,
        })
    }
}

impl Default for Settings {
    fn default() -> Self {
        let first = &SCENES[0];
        Self {
            scene: first.id,
            light: first.light,
            texture: "clean",
            trail: "none",
            intensity: 0.5,
            auto: None,
            volume: 0.8,
            held: false,
            gentle: false,
            warned: false,
            spooky: false,
            hears: String::new(),
            own: Own::default(),
        }
    }
}

const PACES: [(Pace, &str); 3] = [(Pace::Slow, "slow"), (Pace::Steady, "normal"), (Pace::Quick, "quick")];

impl Settings {
    /// Whatever cannot be read or no longer exists is as it was at first.
    pub fn read(text: &str) -> Self {
        let saved: Value = serde_json::from_str(text).unwrap_or_default();
        let usual = Self::default();
        let word = |name: &str| saved[name].as_str().unwrap_or_default();
        let part = |name: &str, usual: f64| saved[name].as_f64().map_or(usual, |value| value.clamp(0.0, 1.0));
        let yes = |name: &str, usual: bool| saved[name].as_bool().unwrap_or(usual);
        let mut settings = Self {
            scene: SCENES.iter().map(|scene| scene.id).find(|id| *id == word("scene")).unwrap_or(usual.scene),
            light: lights().iter().map(|light| light.id).chain([COVER]).find(|id| *id == word("light")).unwrap_or(usual.light),
            texture: TEXTURES.iter().map(|texture| texture.id).find(|id| *id == word("texture")).unwrap_or(usual.texture),
            trail: TRAILS.iter().map(|trail| trail.id).find(|id| *id == word("trail")).unwrap_or(usual.trail),
            intensity: part("intensity", usual.intensity),
            auto: PACES.iter().find(|(_, name)| *name == word("auto")).map(|(pace, _)| *pace),
            volume: part("volume", usual.volume),
            // Nobody wants to open Waveline to a picture that stands still, and most only ever hit the key.
            held: usual.held,
            gentle: yes("gentle", usual.gentle),
            warned: yes("warned", usual.warned),
            spooky: yes("spooky", usual.spooky),
            hears: word("hears").to_string(),
            own: Own::read(&saved["own"]),
        };
        // The colours of a scene that is gone do not go to another one.
        if settings.scene != word("scene") {
            (settings.light, settings.texture, settings.trail) = (usual.light, usual.texture, usual.trail);
        }
        settings
    }

    pub fn write(&self) -> String {
        json!({
            "scene": self.scene, "light": self.light, "texture": self.texture, "trail": self.trail, "intensity": self.intensity,
            "auto": PACES.iter().find(|(pace, _)| Some(*pace) == self.auto).map_or("", |(_, name)| name),
            "volume": self.volume, "gentle": self.gentle, "warned": self.warned, "spooky": self.spooky, "hears": self.hears,
            "own": self.own.write(),
        })
        .to_string()
    }
}

pub struct Show {
    pub settings: Settings,
    /// Only the picture, over the whole screen.
    pub dark: bool,
    /// The picture is on another screen as well.
    pub wall: bool,
    /// Off again every time Waveline opens.
    pub strobe: bool,
    /// No strobe for now, whatever was chosen: a video of it would reach people nobody has asked.
    pub calm: bool,
    pub cover: Option<Light>,
    director: Option<Director>,
    trip: Option<Trip>,
    song: String,
    /// The skins the autopilot put on lately.
    worn: Vec<&'static str>,
    chance: Chance,
    /// Before any music there is always the planet, in this skin, whatever was chosen for the music.
    pub front: Option<&'static Skin>,
    /// What the engine was told last, so that it is only told what is new.
    told: Option<Told>,
    /// What a scene was dressed in when it was left, if somebody had kept that on for a while: its light, texture and
    /// trail.
    dressed: HashMap<&'static str, [&'static str; 3]>,
    /// The light, texture and trail that are on, and for how many seconds they have been.
    look: ([&'static str; 3], f64),
    /// Seconds since a scene or a texture was last chosen. A burst of keys only sets the last one on its way.
    chosen: f64,
}

/// Seconds a choice has to stand before the stage starts making it ready.
const SETTLE: f64 = 0.12;
/// Seconds a skin has to stay on a scene before it is that scene's own. Less is trying it on.
const KEPT: f64 = 20.0;

#[derive(Clone, PartialEq)]
struct Told {
    settings: Settings,
    company: Company,
    strobe: bool,
    cover: Option<stage::lights::Stops>,
}

impl Show {
    pub fn new(settings: Settings, chance: Chance) -> Self {
        // What was on when Waveline was closed was meant to stay.
        let look = ([settings.light, settings.texture, settings.trail], KEPT);
        let mut show = Self {
            settings,
            dark: false,
            wall: false,
            strobe: false,
            calm: false,
            cover: None,
            director: None,
            trip: None,
            song: String::new(),
            worn: vec![],
            chance,
            told: None,
            front: None,
            dressed: HashMap::new(),
            look,
            chosen: SETTLE,
        };
        show.direct();
        show
    }

    /// Whether what was chosen last is on, and not still being made ready.
    pub fn settled(&self) -> bool {
        let wanted = self.wanted();
        self.told.as_ref().is_some_and(|told| told.settings.scene == wanted.scene && told.settings.texture == wanted.texture)
    }

    /// Whether somebody else may be in the room. Often when it is dark, now and then in a window, and never before the
    /// music or behind somebody's icons.
    fn company(&self) -> Company {
        if !self.settings.spooky {
            Company::Never
        } else if self.dark || self.wall {
            Company::Often
        } else if self.front.is_some() || self.settings.own.backdrop {
            Company::Never
        } else {
            Company::Rarely
        }
    }

    /// What the stage should show: what was chosen, or the planet up front.
    fn wanted(&self) -> Settings {
        let mut now = self.settings.clone();
        if let Some(skin) = self.front {
            (now.scene, now.light, now.texture, now.trail) = (SCENES[0].id, skin.light, skin.texture, skin.trail);
        }
        now
    }

    /// What the planet wears up front: its own skin if it is what was chosen anyway, and else none.
    pub fn lead(&self) -> &'static Skin {
        self.skin().filter(|_| self.settings.scene == SCENES[0].id).unwrap_or(&SKINS[0])
    }

    pub fn scene(&self) -> &'static Entry {
        scenes::find(self.settings.scene)
    }

    /// The scene that was chosen and is still being made ready, if there is one.
    pub fn coming(&self) -> Option<&'static Entry> {
        (!self.settled()).then(|| scenes::find(self.wanted().scene))
    }

    /// Every scene comes in its own colours, or in what somebody dressed it in and kept on for a while. A skin belongs
    /// to the scene it was put on, so going through scenes and skins quickly never leaves one in another's clothes.
    pub fn set_scene(&mut self, id: &'static str) {
        let (was, next) = (self.scene(), scenes::find(id));
        if was.id == next.id {
            return;
        }
        self.age(0.0);
        let settings = &mut self.settings;
        if self.look.1 >= KEPT {
            self.dressed.insert(was.id, self.look.0);
        } else {
            self.dressed.remove(was.id);
        }
        settings.scene = next.id;
        // The colours of the song's cover are a wish for every scene, not a dress for one.
        let own = if settings.light == COVER { COVER } else { next.light };
        [settings.light, settings.texture, settings.trail] = self.dressed.get(next.id).copied().unwrap_or([own, "clean", "none"]);
        self.chosen = 0.0;
    }

    /// Time goes by for what is worn.
    fn age(&mut self, dt: f64) {
        let on = [self.settings.light, self.settings.texture, self.settings.trail];
        self.look = if on == self.look.0 { (on, self.look.1 + dt) } else { (on, 0.0) };
    }

    pub fn step_scene(&mut self, by: isize) {
        let all: Vec<_> = SCENES.iter().filter(|scene| self.settings.spooky || !scene.spooky).collect();
        let at = all.iter().position(|scene| scene.id == self.settings.scene).unwrap_or(0);
        self.set_scene(all[(at as isize + by).rem_euclid(all.len() as isize) as usize].id);
    }

    /// Lets the dark scenes and skins in, or sends them all away.
    pub fn set_spooky(&mut self, spooky: bool) {
        self.settings.spooky = spooky;
        if !spooky {
            // What a scene was dressed in before is no way back in either.
            let dark = |look: &[&str; 3]| SKINS.iter().any(|skin| skin.spooky && [skin.light, skin.texture, skin.trail] == *look);
            self.dressed.retain(|_, look| !dark(look));
            if self.scene().spooky {
                self.set_scene(SCENES[0].id);
            }
            if self.skin().is_some_and(|skin| skin.spooky) {
                (self.settings.light, self.settings.texture, self.settings.trail) = (self.scene().light, "clean", "none");
            }
        }
        // It picks from other scenes from now on.
        self.director = None;
        self.direct();
    }

    /// The skin that is on, if what is on is one.
    pub fn skin(&self) -> Option<&'static Skin> {
        let now = &self.settings;
        if (now.light, now.texture, now.trail) == (self.scene().light, "clean", "none") {
            return Some(&SKINS[0]);
        }
        SKINS.iter().find(|skin| (skin.light, skin.texture, skin.trail) == (now.light, now.texture, now.trail))
    }

    /// A second press takes the skin off. Keyboard cycling and the director
    /// still put on exactly the skin they were asked for.
    pub fn toggle_skin(&mut self, skin: &Skin) {
        if self.skin().is_some_and(|worn| worn.id == skin.id) {
            self.wear(&SKINS[0]);
        } else {
            self.wear(skin);
        }
    }

    pub fn wear(&mut self, skin: &Skin) {
        if self.settings.texture != skin.texture {
            self.chosen = 0.0;
        }
        let light = if skin.id == "bare" { self.scene().light } else { skin.light };
        (self.settings.light, self.settings.texture, self.settings.trail) = (light, skin.texture, skin.trail);
    }

    pub fn step_skin(&mut self, by: isize) {
        let all: Vec<_> = SKINS.iter().filter(|skin| self.settings.spooky || !skin.spooky).collect();
        let at = self.skin().and_then(|worn| all.iter().position(|skin| skin.id == worn.id)).map_or(-1, |at| at as isize);
        self.wear(all[(at + by).rem_euclid(all.len() as isize) as usize]);
    }

    /// The light that is on. `cover` falls back to the scene's own while there is no cover.
    pub fn light(&self) -> Light {
        let id = self.front.map_or(self.settings.light, |skin| skin.light);
        let own = || {
            let mut all = lights();
            let at = all.iter().position(|light| light.id == if id == COVER { self.scene().light } else { id }).unwrap_or(0);
            all.swap_remove(at)
        };
        self.cover.clone().filter(|_| id == COVER).unwrap_or_else(own)
    }

    pub fn set_auto(&mut self, pace: Option<Pace>) {
        self.settings.auto = pace;
        self.direct();
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
        if !dark {
            self.trip = None;
        }
        self.direct();
    }

    /// Minutes left of the trip, if one is on.
    pub fn trip(&self) -> Option<u32> {
        self.trip.as_ref().map(Trip::left)
    }

    /// It begins where it will end.
    pub fn start_trip(&mut self, minutes: u32) {
        self.dark = true;
        self.trip = Some(Trip::new(minutes));
        self.set_scene(SCENES[0].id);
        self.direct();
    }

    pub fn end_trip(&mut self) {
        self.trip = None;
        self.direct();
    }

    /// Another scene: a fitting one when scenes change by themselves, else the next.
    pub fn next_scene(&mut self) {
        match &mut self.director {
            Some(director) => {
                let id = director.skip(&mut self.chance);
                self.set_scene(id);
                self.dress();
            }
            None => self.step_scene(1),
        }
    }

    fn direct(&mut self) {
        let pace = self.trip.as_ref().map(Trip::pace).or(self.settings.auto).or(self.dark.then_some(Pace::Steady));
        match (pace, &mut self.director) {
            (None, director) => *director = None,
            (Some(pace), Some(director)) => director.set_pace(pace),
            (Some(pace), director) => {
                let allowed = SCENES.iter().filter(|scene| self.settings.spooky || !scene.spooky);
                let specs = allowed.map(|scene| Spec { id: scene.id, energy: scene.energy, mood: scene.mood }).collect();
                *director = Some(Director::new(specs, self.settings.scene, pace));
            }
        }
    }

    /// Usually one of the skins the scene looks best in, now and then a wild card, never one worn lately.
    fn dress(&mut self) {
        let on = self.skin().map(|skin| skin.id);
        let own = self.scene().wears;
        let wild = (self.chance)() >= 0.72;
        // Whoever asked for the dark side sees it more often than not.
        let dark = self.settings.spooky && (self.chance)() < 0.6;
        let fits = |skin: &&Skin| if dark { skin.spooky } else { (wild || own.contains(&skin.id)) && (self.settings.spooky || !skin.spooky) };
        let fresh: Vec<&Skin> = SKINS.iter().filter(fits).filter(|skin| !self.worn.contains(&skin.id) && Some(skin.id) != on).collect();
        if fresh.is_empty() {
            return;
        }
        let next = fresh[pick(&mut self.chance, fresh.len())];
        self.worn.push(next.id);
        if self.worn.len() > 6 {
            self.worn.remove(0);
        }
        self.wear(next);
    }

    /// Once a picture, before it is drawn: everything that changes by itself, and everything the engine must know.
    /// `song` names what is on, however the player tells one from another.
    pub fn update(&mut self, engine: &mut Engine, song: Option<&str>) {
        let frame = engine.frame().clone();
        let dt = frame.dt;
        let mut deep = 0.0;
        if let Some(trip) = &mut self.trip {
            let pace = trip.pace();
            let goes = self.settings.held || !frame.signal || trip.update(dt);
            deep = trip.depth();
            if !goes {
                self.end_trip();
                self.set_scene(SCENES[0].id);
            } else if self.trip.as_ref().is_some_and(|trip| trip.pace() != pace) {
                self.direct();
            }
        }
        if let (Some(director), false) = (&mut self.director, self.settings.held || self.front.is_some()) {
            if let Some(song) = song.filter(|song| *song != self.song) {
                if !self.song.is_empty() {
                    director.song_changed();
                }
                self.song = song.to_string();
            }
            match director.update(&frame, dt, &mut self.chance) {
                Some(Change::Scene(id)) => {
                    self.set_scene(id);
                    self.dress();
                }
                Some(Change::Look) => self.dress(),
                None => {}
            }
        }
        engine.set_deep(deep);
        self.chosen += dt;
        self.age(dt);
        self.tell(engine);
    }

    fn tell(&mut self, engine: &mut Engine) {
        engine.set_gentle(self.settings.gentle);
        let mut now = Told {
            settings: self.wanted(),
            company: self.company(),
            // The desktop is where somebody works, and nobody there has been asked either.
            strobe: self.strobe && !self.calm && !self.settings.own.backdrop,
            cover: self.cover.as_ref().map(|cover| cover.stops),
        };
        // A new look goes on all at once, when everything in it is ready. Until then the old one stays whole.
        // Somebody who runs through the scenes is not held up by every one on the way: only where they stop is made.
        let first = self.told.is_none();
        if !(first || self.chosen >= SETTLE) || !engine.ready(now.settings.scene, now.settings.texture) {
            let Some(was) = &self.told else { return };
            let (new, old) = (&mut now.settings, &was.settings);
            (new.scene, new.light, new.texture, new.trail) = (old.scene, old.light, old.texture, old.trail);
            now.cover = was.cover;
        }
        let was = self.told.replace(now.clone());
        let new = |same: fn(&Told, &Told) -> bool| was.as_ref().is_none_or(|was| !same(was, &now));
        if new(|a, b| a.settings.scene == b.settings.scene) {
            engine.set_scene(now.settings.scene);
        }
        if new(|a, b| a.settings.light == b.settings.light && a.settings.scene == b.settings.scene && a.cover == b.cover) {
            engine.set_colours(self.light());
        }
        if new(|a, b| a.settings.texture == b.settings.texture) {
            engine.set_texture(now.settings.texture);
        }
        if new(|a, b| a.settings.trail == b.settings.trail) {
            engine.set_trail(now.settings.trail);
        }
        if new(|a, b| a.settings.intensity == b.settings.intensity) {
            engine.set_intensity(now.settings.intensity);
        }
        if new(|a, b| a.company == b.company) {
            engine.set_company(now.company);
        }
        if new(|a, b| a.settings.spooky == b.settings.spooky) {
            engine.set_spooky(now.settings.spooky);
        }
        if new(|a, b| a.strobe == b.strobe) {
            engine.set_strobe(now.strobe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show() -> Show {
        Show::new(Settings::default(), Box::new(|| 0.5))
    }

    #[test]
    fn settings_come_back() {
        let mut settings = Settings {
            scene: "strings",
            light: "venom",
            auto: Some(Pace::Quick),
            gentle: true,
            volume: 0.3,
            warned: true,
            hears: "spotify.exe".into(),
            ..Settings::default()
        };
        assert_eq!(Settings::read(&settings.write()), settings);
        settings.auto = None;
        assert_eq!(Settings::read(&settings.write()), settings);
    }

    #[test]
    fn a_held_picture_moves_again_the_next_time() {
        let held = Settings { held: true, ..Settings::default() };
        assert_eq!(Settings::read(&held.write()), Settings::default());
        // As older ones wrote it.
        assert_eq!(Settings::read(r#"{"held":true}"#), Settings::default());
    }

    #[test]
    fn broken_settings_are_none() {
        for text in ["", "{", "[]", "7", r#"{"scene":"harbour","volume":"loud","light":3}"#] {
            assert_eq!(Settings::read(text), Settings::default(), "{text}");
        }
        assert_eq!(Settings::read(r#"{"volume":7,"scene":"melt"}"#), Settings { volume: 1.0, scene: "melt", ..Settings::default() });
    }

    #[test]
    fn pressing_the_same_skin_twice_restores_each_scenes_own_light() {
        let mut show = show();
        show.set_spooky(true);
        for scene in &SCENES {
            show.set_scene(scene.id);
            for skin in &SKINS[1..] {
                show.toggle_skin(skin);
                assert_eq!(show.skin().unwrap().id, skin.id);
                show.toggle_skin(skin);
                assert_eq!(show.skin().unwrap().id, "bare");
                assert_eq!((show.settings.light, show.settings.texture, show.settings.trail), (scene.light, "clean", "none"));
                assert_eq!(show.settings.scene, scene.id);
                assert!(show.settings.spooky);
            }
        }
    }

    #[test]
    fn a_skin_stays_with_the_scene_it_was_put_on() {
        let mut show = show();
        show.set_scene("stairs");
        assert_eq!(show.settings.light, "infra");
        show.wear(&SKINS[4]);
        // The first moment only notices the new skin; from then on time counts.
        show.age(0.0);
        show.age(KEPT);
        show.set_scene("planet");
        assert_eq!((show.settings.light, show.settings.texture, show.settings.trail), ("heat", "clean", "none"));
        show.set_scene("stairs");
        assert_eq!(show.skin().map(|skin| skin.id), Some(SKINS[4].id));
        // A skin that was only tried on is gone when the scene comes back.
        show.wear(&SKINS[7]);
        show.age(0.0);
        show.age(KEPT / 2.0);
        show.set_scene("planet");
        show.set_scene("stairs");
        assert_eq!((show.settings.light, show.settings.texture, show.settings.trail), ("infra", "clean", "none"));
    }

    #[test]
    fn a_dark_skin_is_not_remembered_once_nobody_wants_it() {
        let mut show = show();
        show.set_spooky(true);
        show.wear(SKINS.iter().find(|skin| skin.id == "haunted").unwrap());
        show.age(0.0);
        show.age(KEPT);
        show.set_scene("crowd");
        show.set_spooky(false);
        show.set_scene("planet");
        assert_eq!((show.settings.light, show.settings.texture, show.settings.trail), ("heat", "clean", "none"));
    }

    #[test]
    fn the_planet_is_up_front_whatever_was_chosen_for_the_music() {
        let mut show = show();
        show.set_scene("stairs");
        show.front = Some(show.lead());
        assert_eq!((show.wanted().scene, show.wanted().light, show.light().id), ("planet", "heat", "heat"));
        assert_eq!((show.settings.scene, show.settings.light), ("stairs", "infra"));
        show.front = None;
        assert_eq!((show.wanted().scene, show.light().id), ("stairs", "infra"));
        // The planet's own skin is kept.
        show.set_scene("planet");
        show.wear(&SKINS[4]);
        assert_eq!(show.lead().id, SKINS[4].id);
    }

    #[test]
    fn hammering_the_keys_leaves_every_scene_in_its_own_colours() {
        let mut show = show();
        for i in 0..500 {
            if i % 4 == 3 {
                show.step_skin(1);
            } else {
                show.step_scene(1);
            }
        }
        for scene in SCENES.iter().chain(&SCENES) {
            show.set_scene(scene.id);
            let now = &show.settings;
            assert_eq!((now.light, now.texture, now.trail), (scene.light, "clean", "none"), "{}", scene.id);
        }
    }

    #[test]
    fn somebody_comes_only_when_asked_and_only_rarely_in_a_window() {
        let mut show = show();
        (show.dark, show.wall) = (true, true);
        assert_eq!(show.company(), Company::Never);
        show.set_spooky(true);
        assert_eq!(show.company(), Company::Often);
        (show.dark, show.wall) = (false, false);
        assert_eq!(show.company(), Company::Rarely);
        show.front = Some(show.lead());
        assert_eq!(show.company(), Company::Never);
        show.front = None;
        show.settings.own.backdrop = true;
        assert_eq!(show.company(), Company::Never);
        show.dark = true;
        assert_eq!(show.company(), Company::Often);
    }

    #[test]
    fn stepping_comes_round() {
        let mut show = show();
        show.set_spooky(true);
        for _ in SCENES.iter() {
            show.step_scene(1);
        }
        assert_eq!(show.settings.scene, SCENES[0].id);
        show.step_scene(-1);
        assert_eq!(show.settings.scene, SCENES[SCENES.len() - 1].id);
        show.wear(&SKINS[0]);
        show.step_skin(-1);
        assert_eq!(show.skin().map(|skin| skin.id), Some(SKINS[SKINS.len() - 1].id));
    }

    #[test]
    fn nothing_frightens_whoever_did_not_ask_for_it() {
        let mut show = show();
        for _ in 0..60 {
            show.step_scene(1);
            show.step_skin(1);
            assert!(!show.scene().spooky && !show.skin().unwrap().spooky);
            show.dress();
            assert!(show.skin().is_none_or(|skin| !skin.spooky));
        }
        show.set_spooky(true);
        show.set_scene("stairs");
        show.wear(SKINS.iter().find(|skin| skin.id == "haunted").unwrap());
        show.set_spooky(false);
        assert!(!show.scene().spooky && show.skin().is_none_or(|skin| !skin.spooky));
    }

    #[test]
    fn every_scene_wears_what_there_is() {
        for scene in &SCENES {
            assert!(lights().iter().any(|light| light.id == scene.light), "{}", scene.id);
            assert!(scene.wears.iter().all(|id| SKINS.iter().any(|skin| skin.id == *id)), "{}", scene.id);
        }
    }

    #[test]
    fn a_trip_makes_it_dark_and_leaving_ends_it() {
        let mut show = show();
        show.set_scene("melt");
        show.start_trip(15);
        assert_eq!((show.trip(), show.settings.scene, show.dark), (Some(15), "planet", true));
        show.set_dark(false);
        assert_eq!(show.trip(), None);
        assert!(show.director.is_none());
    }
}
