//! The stage. Scenes draw light into a picture that can hold more than white; the engine lets the brightest parts
//! bloom, then brings everything down to what a screen can show.

use crate::bend::{Bend, Moment};
use crate::frame::{ease, Frame};
use crate::gl::{begun, done, floats, smooth, Gl, Kind, Mesh, Pair, Program, Target, Texture};
use crate::guest::{Company, Guest};
use crate::lights::{lights, Light, Stops};
use crate::limit::Limit;
use crate::math::{length, sub, V3};
use crate::melt::Melt;
use crate::model::{self, Model};
use crate::scenes::{self, Entry};
use crate::sense::Sense;
use crate::skins::Skin;
use crate::textures::TEXTURES;
use crate::trails::{Trail, TRAILS};
use crate::Chance;
use glow::HasContext;
use std::cell::RefCell;
use std::collections::HashMap;

const HISTORY: i64 = 256;
const ROWS_PER_SECOND: f64 = 60.0;
/// One ray goes ahead for this many pixels each way.
const TILE: f64 = 8.0;
/// Seconds one scene takes to burn through another, when there is no melting.
const CHANGE: f64 = 0.9;

pub trait Scene {
    fn draw(&mut self, kit: &Kit);
}

/// What a scene draws with: the music, the light, and the tools.
pub struct Kit {
    pub gl: Gl,
    pub frame: Frame,
    /// Somebody is feeling spooky: a scene may show its dark side.
    pub spooky: bool,
    /// The viewer prefers smaller movements and cuts between scenes.
    pub reduced_motion: bool,
    head: f64,
    history: Texture,
    wave: Texture,
    stops: Stops,
    size: [f64; 2],
    empty: glow::VertexArray,
    scene: Option<Target>,
    corner: Option<Target>,
    seen: RefCell<Option<Target>>,
    /// Models that were handed in from outside, as they came.
    given: HashMap<&'static str, Vec<u8>>,
}

impl Kit {
    fn new(gl: &Gl) -> Self {
        let numbers = |inside: u32, of: u32, width: i32, height: i32| unsafe {
            let texture = gl.create_texture().expect("a texture");
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let nothing = vec![0.0; (width * height * if of == glow::RG { 2 } else { 1 }) as usize];
            gl.tex_image_2d(glow::TEXTURE_2D, 0, inside as i32, width, height, 0, of, glow::FLOAT, glow::PixelUnpackData::Slice(Some(floats(&nothing))));
            smooth(gl, glow::NEAREST);
            texture
        };
        Self {
            gl: gl.clone(),
            frame: Frame::default(),
            spooky: false,
            reduced_motion: false,
            head: 0.0,
            history: numbers(glow::RG32F, glow::RG, 64, HISTORY as i32),
            wave: numbers(glow::R32F, glow::RED, 1024, 2),
            stops: lights()[0].stops,
            size: [0.0; 2],
            empty: unsafe { gl.create_vertex_array().expect("a vertex array") },
            scene: None,
            corner: None,
            seen: RefCell::new(None),
            given: HashMap::new(),
        }
    }

    /// Selects a program and tells it everything about the light and the music.
    /// The five colours of the light right now, from the lowest note to the highest.
    pub fn colours(&self) -> Stops {
        self.stops
    }

    pub fn select<'a>(&self, program: &'a Program) -> &'a Program {
        let frame = &self.frame;
        program.select();
        program.texture("history", Some(self.history), 7).f("head", self.head).list3("light", &self.stops).v2("size", self.size);
        program.texture("wave", Some(self.wave), 6).v3("hits", [frame.hits.low, frame.hits.mid, frame.hits.high]);
        for (name, value) in [
            ("time", frame.time),
            ("unit", frame.unit),
            ("kick", frame.kick),
            ("level", frame.level),
            ("bass", frame.bass),
            ("mid", frame.mid),
            ("treble", frame.treble),
            ("calm", frame.calm),
            ("energy", frame.energy),
            ("rest", frame.rest),
            ("cue", frame.cue),
            ("centre", frame.centre),
            ("tension", frame.tension),
            ("drop", frame.drop),
            ("chapter", frame.chapter),
            ("travel", frame.travel),
        ] {
            program.f(name, value);
        }
        program
    }

    /// Covers the whole picture.
    pub fn full(&self) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.empty));
            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    /// Draws `count` dots that know their place from their number alone.
    pub fn points(&self, count: i32) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.empty));
            self.gl.draw_arrays(glow::POINTS, 0, count);
        }
    }

    /// Draws `copies` of one shape. Its corners know their place from their number and the number of the copy.
    pub fn copies(&self, shape: u32, corners: i32, copies: i32) {
        unsafe {
            self.gl.bind_vertex_array(Some(self.empty));
            self.gl.draw_arrays_instanced(shape, 0, corners, copies);
        }
    }

    /// The same as strips of triangles.
    pub fn strips(&self, corners: i32, copies: i32) {
        self.copies(glow::TRIANGLE_STRIP, corners, copies);
    }

    /// From here on light adds up.
    pub fn add(&self) {
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::ONE, glow::ONE);
        }
    }

    /// From here on things cover what is behind them, as much as they are there.
    pub fn over(&self) {
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
    }

    pub fn solid(&self) {
        unsafe { self.gl.disable(glow::BLEND) }
    }

    /// Back to drawing the scene itself.
    pub fn canvas(&self) {
        if let Some(to) = self.corner.as_ref().or(self.scene.as_ref()) {
            to.bind();
        }
    }

    /// Draws a scene that walks rays, twice: roughly to see how far each group of pixels can walk unharmed, then for
    /// real. `to` when it draws into a picture of its own; `alone` when neighbouring pixels do not look the same way.
    pub fn walk(&self, program: &Program, to: Option<&Target>, alone: bool) {
        if !alone {
            let [w, h] = to.map(Target::size).or(self.corner.as_ref().map(Target::size)).unwrap_or(self.size);
            let (w, h) = ((w / TILE).ceil(), (h / TILE).ceil());
            let mut seen = self.seen.borrow_mut();
            if seen.as_ref().is_none_or(|seen| seen.size() != [w, h]) {
                // A new picture must not push the sound off its place.
                unsafe { self.gl.active_texture(glow::TEXTURE5) }
                *seen = Some(Target::new(&self.gl, w, h, Kind::Hdr));
            }
            if let Some(seen) = seen.as_ref() {
                seen.bind();
                program.texture("seen", None, 5).f("scout", 1.0);
                self.full();
                match to {
                    Some(to) => to.bind(),
                    None => self.canvas(),
                }
                program.f("scout", 0.0).texture("seen", Some(seen.texture), 5);
            }
        } else {
            program.f("scout", -1.0).texture("seen", None, 5);
        }
        self.full();
    }

    fn has(&self, name: &str) -> bool {
        model::built_in(name).is_some() || self.given.contains_key(name)
    }

    /// A shape that was made in Blender, by its name. None when it has not arrived yet.
    pub fn model(&self, name: &str) -> Option<Model> {
        model::built_in(name).or_else(|| self.given.get(name).map(Vec::as_slice)).and_then(Model::read)
    }

    /// The triangles of a model, on the graphics card. A vertex shader gets `place`, `facing` and `more`, in this order.
    pub fn mesh(&self, model: &Model) -> Mesh {
        Mesh::new(&self.gl, &[(3, &model.places), (3, &model.facing), (4, &model.more)], &model.triangles)
    }

    /// A picture in which what is near hides what is behind it.
    pub fn deep(&self, width: f64, height: f64) -> Target {
        Target::deep(&self.gl, width, height)
    }

    /// From here on what is near hides what is behind it, in a picture made with `deep`. Everything in it starts far away.
    pub fn hide(&self) {
        unsafe {
            self.gl.enable(glow::DEPTH_TEST);
            self.gl.depth_func(glow::LEQUAL);
            self.gl.depth_mask(true);
            self.gl.clear(glow::DEPTH_BUFFER_BIT);
        }
    }

    /// Back to drawing everything, whatever is in front of it.
    pub fn flat(&self) {
        unsafe { self.gl.disable(glow::DEPTH_TEST) }
    }

    /// How large the picture is that a scene draws into right now.
    pub fn room(&self) -> [f64; 2] {
        self.corner.as_ref().map_or(self.size, Target::size)
    }

    pub fn target(&self, width: f64, height: f64) -> Target {
        Target::new(&self.gl, width, height, Kind::Hdr)
    }

    pub fn pair(&self, width: f64, height: f64) -> Pair {
        Pair::new(&self.gl, width, height, Kind::Hdr)
    }

    fn remember(&mut self, dt: f64) {
        let from = self.head.floor() as i64;
        self.head += dt * ROWS_PER_SECOND;
        let to = self.head.floor() as i64;
        let rows: Vec<f32> = self.frame.spectrum.iter().zip(&self.frame.lift).flat_map(|(heard, lift)| [*heard, *lift]).collect();
        let gl = &self.gl;
        unsafe {
            gl.active_texture(glow::TEXTURE6);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.wave));
            for (row, side) in [&self.frame.left, &self.frame.right].into_iter().enumerate() {
                gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, row as i32, 1024, 1, glow::RED, glow::FLOAT, glow::PixelUnpackData::Slice(Some(floats(side))));
            }
            gl.active_texture(glow::TEXTURE7);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.history));
            // A slow frame fills every row it skipped.
            for row in (from + 1).max(to - 8)..=to + 1 {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    row.rem_euclid(HISTORY) as i32,
                    64,
                    1,
                    glow::RG,
                    glow::FLOAT,
                    glow::PixelUnpackData::Slice(Some(floats(&rows))),
                );
            }
        }
    }
}

/// Everything that is as large as the picture.
struct Rooms {
    before: Target,
    /// The finished picture, before a texture is laid over it.
    flat: Target,
    shown: Target,
    past: Option<Pair>,
    glow: Vec<Target>,
}

struct Passes {
    down: Program,
    up: Program,
    finish: Program,
    meter: Program,
    trail: Program,
}

/// The scene that comes next, from the moment its shaders go to the driver.
struct Next {
    entry: &'static Entry,
    scene: Box<dyn Scene>,
    shaders: Vec<glow::Program>,
    /// It has been drawn once where nobody sees it, because the first time is slow.
    drawn: bool,
}

pub struct Engine {
    kit: Kit,
    read: Box<dyn FnMut(&mut Frame, f64) -> bool>,
    chance: Chance,
    passes: Passes,
    rooms: Option<Rooms>,
    level: Pair,
    /// The scene that is on. No other is kept: what is no longer shown gives the graphics card back all it took.
    on: Option<(&'static Entry, Box<dyn Scene>)>,
    /// The scene that was asked for last, while it is made ready. Asking for another lets this one go.
    next: Option<Next>,
    melt: Melt,
    bend: Bend,
    guest: Guest,
    limit: Limit,
    sense: Sense,
    light: Light,
    grade: [f64; 4],
    /// Exposure, bloom and persistence for the current combination.
    finish: [f64; 3],
    trail: &'static Trail,
    /// Where the last picture was looked at from.
    seen: V3,
    /// The texture laid over the picture, and all that were made so far.
    texture: Option<&'static str>,
    textures: HashMap<&'static str, Program>,
    /// Shaders of the engine itself and of textures that are not done yet.
    waiting: Vec<glow::Program>,
    /// What was asked for last, even if it could not be begun.
    asked: Option<&'static Entry>,
    clock: f64,
    changing: f64,
    flash: f64,
    deep: f64,
    guarded: bool,
    strobing: bool,
    /// Reduced motion changes scenes with a cut.
    instant: bool,
    /// Where the finished picture goes: the window, unless a test wants it somewhere else.
    pub screen: Option<glow::Framebuffer>,
}

impl Engine {
    /// `read` fills in what is heard and says whether anything is.
    pub fn new(gl: glow::Context, read: impl FnMut(&mut Frame, f64) -> bool + 'static, mut chance: Chance) -> Self {
        let gl = Gl::new(gl);
        crate::gl::settle(&gl);
        let pass = |frag| Program::new(&gl, None, frag);
        let mut engine = Self {
            kit: Kit::new(&gl),
            read: Box::new(read),
            passes: Passes {
                down: pass(shader!("down.frag")),
                up: pass(shader!("up.frag")),
                finish: pass(shader!("finish.frag")),
                meter: pass(shader!("meter.frag")),
                trail: pass(shader!("trail.frag")),
            },
            rooms: None,
            level: Pair::new(&gl, 1.0, 1.0, Kind::Hdr),
            on: None,
            next: None,
            melt: Melt::new(&gl),
            guest: Guest::new(&gl),
            bend: Bend::new(&gl, &mut chance),
            limit: Limit::new(&gl),
            sense: Sense::new(),
            light: lights().swap_remove(0),
            grade: [0.0; 4],
            finish: [1.0; 3],
            trail: &TRAILS[0],
            seen: V3::default(),
            texture: None,
            textures: HashMap::new(),
            waiting: vec![],
            asked: None,
            clock: 0.0,
            changing: 1.0,
            flash: 0.0,
            deep: 0.0,
            guarded: true,
            strobing: false,
            instant: false,
            screen: None,
            chance,
        };
        engine.waiting = begun();
        engine
    }

    pub fn gl(&self) -> Gl {
        self.kit.gl.clone()
    }

    /// How many scenes are made, how many are still being made, and how many shaders the driver is still working on.
    pub fn kept(&self) -> [usize; 3] {
        let gl = &self.kit.gl;
        let coming = self.next.iter().flat_map(|next| &next.shaders).chain(&self.waiting).filter(|shader| !done(gl, **shader)).count();
        [usize::from(self.on.is_some()), usize::from(self.next.is_some()), coming]
    }

    /// The picture as the stage made it, before the flash limiter has had its say.
    pub fn drawn(&self) -> Option<&Target> {
        self.rooms.as_ref().filter(|_| self.guarded).map(|rooms| &rooms.shown)
    }

    /// Whether no scene is on yet, so that nothing is drawn.
    pub fn bare(&self) -> bool {
        self.on.is_none()
    }

    /// The models a scene was asked for and cannot begin without. Hand each in with `give`.
    pub fn wants(&self) -> Vec<&'static str> {
        self.asked.map_or(vec![], |entry| model::needed(entry.id).iter().copied().filter(|name| !self.kit.has(name)).collect())
    }

    /// A model that was fetched from somewhere, as it came. What is not a model, or not a whole one, is not kept
    /// and stays wanted: then the answer is no.
    pub fn give(&mut self, name: &'static str, bytes: Vec<u8>) -> bool {
        let whole = Model::read(&bytes).is_some();
        if whole {
            self.kit.given.insert(name, bytes);
        }
        whole
    }

    fn is_on(&self, entry: &Entry) -> bool {
        self.on.as_ref().is_some_and(|(on, _)| on.id == entry.id)
    }

    pub fn frame(&mut self) -> &mut Frame {
        &mut self.kit.frame
    }

    /// The colours of this moment, from the lowest note to the highest.
    pub fn stops(&self) -> Stops {
        self.kit.stops
    }

    pub fn set_size(&mut self, width: f64, height: f64) {
        let size = [width.round().max(2.0), height.round().max(2.0)];
        if self.kit.size == size {
            return;
        }
        let [w, h] = size;
        self.kit.size = size;
        self.melt.forget();
        self.bend.forget();
        self.rooms = None;
        self.kit.seen.replace(None);
        let gl = &self.kit.gl;
        self.kit.scene = Some(Target::new(gl, w, h, Kind::Hdr));
        let glow = rings(size).into_iter().map(|[w, h]| Target::new(gl, w, h, Kind::Hdr)).collect();
        self.rooms = Some(Rooms {
            before: Target::new(gl, w, h, Kind::Hdr),
            flat: Target::new(gl, w, h, Kind::Plain),
            shown: Target::new(gl, w, h, Kind::Plain),
            past: None,
            glow,
        });
        self.changing = 1.0;
    }

    /// Hands the shaders of a scene to the driver, which works on them while the picture goes on.
    /// Only one scene is ever on its way: whatever was coming before is let go, and gives back what it took.
    pub fn begin(&mut self, entry: &'static Entry) {
        self.asked = Some(entry);
        if self.is_on(entry) || self.next.as_ref().is_some_and(|next| next.entry.id == entry.id) {
            return;
        }
        // A model that has not arrived holds the scene up; `wants` says which.
        if model::needed(entry.id).iter().any(|name| !self.kit.has(name)) {
            return;
        }
        self.next = None;
        self.waiting.extend(begun());
        let scene = (entry.make)(&self.kit);
        self.next = Some(Next { entry, scene, shaders: begun(), drawn: false });
    }

    /// Whether a scene and a texture can go on without holding the picture up. If not, asking has set them on their way.
    pub fn ready(&mut self, scene: &str, texture: &str) -> bool {
        let entry = scenes::find(scene);
        self.begin(entry);
        self.weave(texture);
        let gl = &self.kit.gl;
        self.waiting.retain(|shader| !done(gl, *shader));
        if !self.waiting.is_empty() {
            return false;
        }
        if self.is_on(entry) {
            return true;
        }
        if !self.next.as_ref().is_some_and(|next| next.shaders.iter().all(|shader| done(gl, *shader))) {
            return false;
        }
        self.prepare(entry);
        true
    }

    /// Makes a scene and draws it once where nobody sees it, because the first time is slow.
    pub fn prepare(&mut self, entry: &'static Entry) {
        self.begin(entry);
        let Some(next) = self.next.as_mut().filter(|next| !next.drawn) else { return };
        let corner = self.kit.target(16.0, 16.0);
        corner.bind();
        self.kit.corner = Some(corner);
        next.scene.draw(&self.kit);
        self.kit.solid();
        self.kit.flat();
        self.kit.corner = None;
        next.drawn = true;
    }

    pub fn set_scene(&mut self, id: &str) {
        self.show(scenes::find(id));
    }

    /// Puts a scene on. The one that was on is let go at once: the melt works from a picture of it, not from the scene.
    pub fn show(&mut self, entry: &'static Entry) {
        if self.is_on(entry) {
            return;
        }
        self.prepare(entry);
        let Some(next) = self.next.take() else { return };
        self.guest.enter(entry.id, &mut self.chance);
        if let (Some(_), Some(scene), false) = (&self.on, &self.kit.scene, self.kit.reduced_motion) {
            // On a drop the old scene is torn away; anywhere else it takes its time.
            self.melt.begin(scene, if self.kit.frame.drop > 0.5 { 1.3 } else { 2.6 });
        }
        self.on = Some((entry, next.scene));
    }

    pub fn set_light(&mut self, id: &str) {
        if let Some(light) = lights().into_iter().find(|light| light.id == id) {
            self.light = light;
        }
    }

    /// A light of somebody's own making.
    pub fn set_colours(&mut self, light: Light) {
        self.light = light;
    }

    pub fn set_trail(&mut self, id: &str) {
        let next = TRAILS.iter().find(|trail| trail.id == id).unwrap_or(&TRAILS[0]);
        if next.id != self.trail.id {
            self.trail = next;
            // Light left from an earlier trail must not come back.
            if let Some(rooms) = &mut self.rooms {
                rooms.past = None;
            }
        }
    }

    pub fn set_texture(&mut self, id: &str) {
        self.texture = self.weave(id);
    }

    /// Makes a texture, unless it is there already or there is nothing to make.
    fn weave(&mut self, id: &str) -> Option<&'static str> {
        let (id, source) = TEXTURES.iter().find(|texture| texture.id == id).and_then(|texture| Some((texture.id, texture.source?)))?;
        if !self.textures.contains_key(id) {
            self.textures.insert(id, Program::new(&self.kit.gl, None, source));
            self.waiting.extend(begun());
        }
        Some(id)
    }

    /// Dresses the scene in a light, a texture and a trail at once.
    pub fn set_skin(&mut self, skin: &Skin) {
        self.set_light(skin.light);
        self.set_texture(skin.texture);
        self.set_trail(skin.trail);
    }

    pub fn set_intensity(&mut self, value: f64) {
        self.sense.intensity = value;
    }

    /// How far from solid the picture may get, 0 to 1. It gets there slowly.
    pub fn set_deep(&mut self, value: f64) {
        self.deep = value;
    }

    pub fn set_instant(&mut self, value: bool) {
        self.instant = value;
        self.kit.reduced_motion = value;
    }

    /// The in-app choice can reduce movement further, never override the browser.
    pub fn set_gentle(&mut self, value: bool) {
        self.kit.reduced_motion = self.instant || value;
    }

    /// One scene is the next at once. For a stage that is about to stand still, where a melt would stop half way.
    pub fn cut(&mut self) {
        self.melt.forget();
    }

    /// Whether scenes may show their dark side.
    pub fn set_spooky(&mut self, spooky: bool) {
        self.kit.spooky = spooky;
    }

    /// The part of the song the story is in, counted from nought. Scenes show another side of themselves in each.
    pub fn set_chapter(&mut self, chapters: i64) {
        self.sense.begin(chapters);
    }

    /// Off unless somebody has asked for strobing and read what it can do. The flash limiter steps aside with it.
    pub fn set_strobe(&mut self, value: bool) {
        // Nothing may make the limiter forget the flashes it has let through while it is at work.
        if value == self.strobing {
            return;
        }
        self.strobing = value;
        self.guarded = !value;
        self.limit.forget();
    }

    /// Somebody else in the room.
    pub fn set_company(&mut self, value: Company) {
        self.guest.set(value, &mut self.chance);
    }

    pub fn summon(&mut self, level: usize) {
        self.guest.summon(level, &mut self.chance);
    }

    pub fn flash(&mut self, amount: f64) {
        if !self.kit.reduced_motion {
            self.flash = amount;
        }
    }

    /// Only hears what there is to hear, for when there is nobody to draw for.
    pub fn listen(&mut self, now: f64, dt: f64) {
        self.clock += dt;
        let [width, height] = self.kit.size;
        let frame = &mut self.kit.frame;
        (frame.dt, frame.time, frame.width, frame.height, frame.unit) = (dt, self.clock, width, height, width.min(height) / 900.0);
        frame.signal = (self.read)(frame, now);
        self.sense.read(frame, dt);
        let aim = self.light.live.map_or(self.light.stops, |live| live(self.clock, frame));
        let toward = if dt > 0.0 { ease(dt, 0.22) } else { 1.0 };
        // The same light can be clear on its own and wash out a whole
        // scene under film or long trails. Leave other mixes untouched.
        let finish = match (self.light.id, self.texture, self.trail.id) {
            // Wide highlights turn into solid ink on Blacklight poster. Leave room between the dots on a hit.
            ("black", Some("print"), "none") => [0.55, 0.45, 1.0],
            ("silver", None, "ghosts") => [0.52, 0.52, 0.48],
            ("silver", Some("film"), "smoke") => [0.36, 0.38, 0.36],
            ("infra", Some("tape"), "ghosts") => [0.68, 0.55, 0.38],
            ("blood", None, "melt") => [0.74, 0.58, 0.25],
            _ => [1.0; 3],
        };
        for (value, to) in self.finish.iter_mut().zip(finish) {
            *value += (to - *value) * toward;
        }
        let mut grade = self.light.grade;
        if self.light.id == "silver" && self.trail.keep > 0.0 {
            grade[2] *= 0.42;
            grade[3] *= 0.30;
        }
        for (value, to) in self.grade.iter_mut().zip(grade) {
            *value += (to - *value) * toward;
        }
        for (value, to) in self.kit.stops.iter_mut().flatten().zip(aim.into_iter().flatten()) {
            *value += (to - *value) * toward;
        }
    }

    /// One picture. `now` is in milliseconds, `dt` in seconds.
    pub fn step(&mut self, now: f64, dt: f64) {
        self.listen(now, dt);
        self.kit.remember(dt);
        self.changing = (self.changing + dt / CHANGE).min(1.0);
        self.flash *= (-dt / 0.5).exp();
        let Self { kit, passes, rooms, level, on, melt, bend, guest, limit, .. } = self;
        let (Some(stage), Some(rooms), Some((_, running))) = (&kit.scene, rooms, on) else { return };
        let (gl, frame) = (&kit.gl, &kit.frame);
        let draw: &dyn Fn() = &|| kit.full();
        kit.solid();
        stage.bind();
        unsafe {
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        running.draw(kit);
        kit.solid();
        kit.flat();

        // Old light goes under the new before anything glows, so trails glow too.
        let mut picture = melt.step(stage, dt, self.clock, 0.4 + frame.energy + frame.drop * 2.0, draw).unwrap_or(stage);
        let trail = self.trail;
        // It is the light of what moves, not of whoever looks: while the camera flies it thins out, or it would lie all
        // the way across the picture like a smear.
        let flown = length(sub(frame.view, std::mem::replace(&mut self.seen, frame.view)));
        if trail.keep > 0.0 {
            let [w, h] = kit.size;
            let past = rooms.past.get_or_insert_with(|| Pair::new(gl, w, h, Kind::Hdr));
            passes.trail.select();
            past.write().bind();
            // The music pushes it along: kicks shove, a drop throws it wide open, a build-up holds its breath.
            let push = (0.45 + frame.energy * 0.9 + frame.kick * 1.1 + frame.drop * 1.6) * (1.0 - frame.tension * 0.5);
            passes
                .trail
                .texture("source", Some(picture.texture), 0)
                .texture("last", Some(past.read().texture), 1)
                .v2("size", kit.size)
                .f("dt", dt)
                .f("time", self.clock)
                .f("zoom", trail.zoom * push)
                .f("turn", trail.turn * push)
                .f("rise", trail.rise * push)
                .f("melt", trail.melt * push * self.finish[2])
                .f("keep", (trail.keep * self.finish[2] * (1.0 + frame.drop * 0.8)).min(0.6))
                .f("stays", (-3.0 * flown).exp())
                .f("hue", trail.hue * self.finish[2])
                .f("folds", trail.folds)
                .f("away", ((length(frame.view) - 0.01) / 0.3).clamp(0.0, 1.0));
            draw();
            past.swap();
            picture = past.read();
        }
        guest.update(frame, &mut self.chance);
        picture.bind();
        let glow = &rooms.glow;
        guest.show(glow[(glow.len() - 1).min(4)].texture, kit.size, frame, &kit.stops, draw);
        // The last second and a half before it breaks.
        let breath = if kit.reduced_motion || !frame.signal || frame.ahead <= 0.03 { 0.0 } else { (1.0 - frame.ahead / 1.6).clamp(0.0, 1.0) };
        let (fell, aim) = if kit.reduced_motion { (0.0, 0.0) } else { (frame.drop, self.deep) };
        let moment = Moment { breath, fell, aim, dt, time: self.clock, pulse: frame.kick * 0.6 + frame.bass * 0.4 };
        picture = bend.show(picture, &moment, draw).unwrap_or(picture);

        let mut from = picture;
        passes.down.select();
        for step in glow {
            step.bind();
            passes.down.texture("source", Some(from.texture), 0).v2("texel", from.texel());
            draw();
            from = step;
        }
        passes.up.select();
        kit.add();
        for i in (1..glow.len()).rev() {
            glow[i - 1].bind();
            // Each wider ring of glow is weaker, or the room would fill with fog.
            passes.up.texture("source", Some(glow[i].texture), 0).f("carry", 0.6).v2("texel", glow[i].texel());
            draw();
        }
        kit.solid();
        passes.meter.select();
        level.write().bind();
        passes
            .meter
            .texture("source", Some(glow[(glow.len() - 1).min(5)].texture), 0)
            .texture("last", Some(level.read().texture), 1)
            .f("dt", if dt > 0.0 { dt } else { 1.0 })
            .f("rise", if self.guarded { 0.55 } else { 60.0 });
        draw();
        level.swap();

        let [w, h] = kit.size;
        let screen = self.screen;
        let to_screen = || unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, screen);
            gl.viewport(0, 0, w as i32, h as i32);
        };
        let last = || if self.guarded { rooms.shown.bind() } else { to_screen() };
        let over = self.texture.and_then(|id| self.textures.get(id));
        if over.is_some() {
            rooms.flat.bind();
        } else {
            last();
        }
        // Hard blinks, only when somebody asked for them, and only where the song is at its loudest.
        let dark = self.strobing && (frame.drop > 0.12 || frame.energy > 0.82) && (self.clock * 9.0) % 1.0 < 0.5;
        passes.finish.select();
        passes
            .finish
            .texture("scene", Some(picture.texture), 0)
            .v4("grade", self.grade)
            .texture("glow", Some(glow[0].texture), 1)
            .texture("before", Some(rooms.before.texture), 2)
            .texture("meter", Some(level.read().texture), 3)
            .v2("size", kit.size)
            .f("bloom", 0.16 * self.finish[1])
            .f("change", self.changing)
            .f("flash", self.flash)
            .f("dark", if dark { 0.97 } else { 0.0 })
            .f("exposure", self.finish[0])
            .f("seed", (now / 60.0).floor() % 61.0);
        draw();
        if let Some(over) = over {
            last();
            kit.select(over).texture("source", Some(rooms.flat.texture), 0);
            draw();
        }
        if self.guarded {
            limit.show(rooms.shown.texture, now, to_screen);
        }
    }
}

/// How large the rings of the glow are, each half as wide as the one before it. There is always one, also in a window
/// that is minimized and has no size.
fn rings(size: [f64; 2]) -> Vec<[f64; 2]> {
    let half = |[width, height]: [f64; 2]| [width / 2.0, height / 2.0];
    let more = |last: &[f64; 2]| (last[0].min(last[1]) > 8.0).then(|| half(*last));
    std::iter::successors(Some(half(size)), more).take(7).collect()
}

#[cfg(test)]
mod tests {
    use super::rings;

    #[test]
    fn the_smallest_window_glows_too() {
        assert_eq!(rings([2.0, 2.0]), [[1.0, 1.0]]);
        assert_eq!(rings([1920.0, 8.0]), [[960.0, 4.0]]);
        assert_eq!(rings([64.0, 40.0]), [[32.0, 20.0], [16.0, 10.0], [8.0, 5.0]]);
        assert_eq!(rings([2560.0, 1440.0]).len(), 7);
    }
}
