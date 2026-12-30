//! The page as a window: a canvas for the stage, a clear one over it for the controls, and what somebody does.

use super::clip::Clip;
use super::crew;
use super::js;
use super::letters;
use super::mirror::Mirror;
use super::page::Page;
use super::spotify;
use super::store::Store;
use super::told::Told;
use super::wall::Wall;
use crate::app::{App, Clipping, Look, Panel, Wish};
use crate::pad::Pads;
use crate::theme;
use crate::ui::{self, Face};
use egui::{pos2, vec2, CursorIcon, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase};
use stage::Engine;
use std::cell::RefCell;
use std::sync::Arc;
use studio::pace::Pace;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{DragEvent, Element, HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent, WebGl2RenderingContext, WebGlContextAttributes, WheelEvent};
use web_time::{Duration, Instant};

/// The controls are drawn as often as the picture, unless they would take more than this part of the time.
const SHARE: u32 = 5;
const SLOWEST: Duration = Duration::from_millis(50);
/// How often they look around while nobody sees them.
const ASLEEP: Duration = Duration::from_millis(100);
/// The page shows a picture of the planet until the stage has one of its own. It was taken this many seconds into what
/// the start moves to, and the stage takes over at that moment, so that nobody sees it happen.
const STILL: f64 = 4.0;
/// The first pictures of a stage are darker than the rest. Where each of them stays for a while, this many are drawn
/// before anybody sees one.
const DIM: u32 = 3;
/// Seconds of its own time a stage that only moves when it is asked to goes on for: a struck ring has rung out by then,
/// and a new skin is on.
const ASKED: f64 = 1.2;
/// And for how long once the page sent the camera somewhere else.
const SENT: f64 = 0.3;
/// Seconds a skin that does not come is waited for. After that the stage rests all the same.
const PATIENCE: f64 = 12.0;
/// What a browser calls whatever draws for it, when that is the processor and not a graphics card.
const SLOW: [&str; 5] = ["swiftshader", "llvmpipe", "softpipe", "software", "basic render"];

struct Shell {
    app: App,
    face: Face,
    engine: Engine,
    page: Page,
    mirror: Mirror,
    stage: HtmlCanvasElement,
    /// Where the controls are drawn.
    sheet: HtmlCanvasElement,
    context: egui::Context,
    painter: egui_glow::Painter,
    events: Vec<Event>,
    held: Modifiers,
    pads: Pads,
    pace: Pace,
    clip: Option<Clip>,
    wall: Option<Wall>,
    began: Instant,
    last: Instant,
    /// Milliseconds the stage's own time is ahead of the page's. It stands still while nothing is drawn.
    ahead: f64,
    /// The stage is seen, and how many pictures it had drawn by then.
    lit: bool,
    drawn: u32,
    /// The browser draws without a graphics card. Every picture then holds up the whole page, so the planet stays the
    /// picture it was until somebody asks for more.
    soft: bool,
    /// Something is on that wants a moving picture, and the seconds it goes on for because somebody asked.
    wanted: bool,
    asked: f64,
    /// What somebody chose to see and whether they hold it still, and the seconds the stage has been kept going for a
    /// skin that is not there yet.
    chose: Option<([&'static str; 4], bool)>,
    /// Where the page wanted the camera when that was looked at last.
    sent: [f64; 3],
    waited: f64,
    /// Nothing is drawn on the sheet.
    clear: bool,
    /// The letters are here, so the controls can be drawn.
    dressed: bool,
    /// When the controls are drawn next, and how long that usually takes.
    due: Instant,
    cost: Duration,
    cursor: CursorIcon,
    /// Keeps the screen on.
    awake: bool,
    lock: std::rc::Rc<RefCell<Option<JsValue>>>,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Does something with all there is, unless it is in the middle of something.
fn with(run: impl FnOnce(&mut Shell)) {
    SHELL.with(|shell| {
        if let Ok(mut shell) = shell.try_borrow_mut() {
            if let Some(shell) = shell.as_mut() {
                run(shell);
            }
        }
    });
}

/// Called from beside the page while nobody sees it.
pub fn tick() {
    if js::document().hidden() {
        with(Shell::unseen);
    }
}

/// Opens Waveline on this page. `work` is the address of the script that opens the copy beside it.
pub fn start(work: String) -> Result<(), JsValue> {
    js::own_up();
    crew::script(work);
    let shell = Shell::new()?;
    SHELL.set(Some(shell));
    listen();
    go_on();
    spawn_local(async {
        let names =
            [("Mona Sans", "fonts/MonaSans.ttf"), ("Mona Sans, more", "fonts/MonaSans-more.ttf"), ("Mona Sans, Vietnamese", "fonts/MonaSans-vietnamese.ttf")];
        let mut fonts = vec![];
        for (name, place) in names {
            let Ok(bytes) = super::pictures::fetch(place).await else { continue };
            fonts.push((name, egui::FontData::from_owned(bytes)));
            with(|shell| {
                theme::dress(&shell.context, fonts.iter().cloned());
                shell.dressed = true;
            });
        }
    });
    Ok(())
}

/// A picture, and then the next one.
fn go_on() {
    let next = std::rc::Rc::new(RefCell::new(None::<Closure<dyn FnMut()>>));
    let again = next.clone();
    let ask = |next: &RefCell<Option<Closure<dyn FnMut()>>>| {
        if let Some(next) = next.borrow().as_ref() {
            let _ = js::window().request_animation_frame(next.as_ref().unchecked_ref());
        }
    };
    *next.borrow_mut() = Some(Closure::new(move || {
        ask(&again);
        with(Shell::draw);
    }));
    ask(&next);
}

fn canvas(id: &str) -> Result<HtmlCanvasElement, JsValue> {
    js::document().get_element_by_id(id).ok_or("the page has no such canvas")?.dyn_into().map_err(JsValue::from)
}

/// Two hands on one canvas: the stage and the controls each count what they made themselves. The stage also learns
/// whether the browser has to draw it without a graphics card.
fn paint_on(canvas: &HtmlCanvasElement, clear: bool) -> Result<(glow::Context, bool), JsValue> {
    let wish = WebGlContextAttributes::new();
    wish.set_alpha(clear);
    wish.set_antialias(false);
    wish.set_depth(false);
    wish.set_stencil(false);
    // What the clip and the other window are shown is what was drawn last.
    wish.set_preserve_drawing_buffer(!clear);
    js::set(&wish, "powerPreference", "high-performance");
    // Asked for one that is not slow, a browser that would draw on the processor gives none.
    wish.set_fail_if_major_performance_caveat(!clear);
    let mut hand = canvas.get_context_with_context_options("webgl2", &wish)?;
    let refused = !clear && hand.is_none();
    if refused {
        wish.set_fail_if_major_performance_caveat(false);
        hand = canvas.get_context_with_context_options("webgl2", &wish)?;
    }
    let gl: WebGl2RenderingContext = hand.ok_or("no WebGL 2")?.unchecked_into();
    // Pictures that hold more than white, and sound as numbers, both need this.
    if !clear && gl.get_extension("EXT_color_buffer_float")?.is_none() {
        return Err("no pictures brighter than white".into());
    }
    // Some browsers hand one out all the same, and only its name says what it is.
    let by = if clear { String::new() } else { drawn_by(&gl) };
    let soft = refused || SLOW.iter().any(|slow| by.contains(slow));
    Ok((glow::Context::from_webgl2_context(gl), soft))
}

/// What draws for this canvas, in small letters.
fn drawn_by(gl: &WebGl2RenderingContext) -> String {
    /// `UNMASKED_RENDERER_WEBGL`, which means something once `WEBGL_debug_renderer_info` was asked for.
    const REAL: u32 = 0x9246;
    let name = |what: u32| gl.get_parameter(what).ok().and_then(|name| name.as_string()).unwrap_or_default();
    let plain = name(WebGl2RenderingContext::RENDERER);
    // Chrome and Safari only give their own name there, and keep the real one where it has to be asked for.
    let real = if plain.is_empty() || plain.starts_with("WebKit") { gl.get_extension("WEBGL_debug_renderer_info").ok().flatten() } else { None };
    real.map_or(plain, |_| name(REAL)).to_lowercase()
}

impl Shell {
    fn new() -> Result<Self, JsValue> {
        let (stage, sheet) = (canvas("stage")?, canvas("sheet")?);
        let mut app = App::new(Store::new(), vec![]);
        app.told = Told::new();
        // Every visit begins with the planet, whatever the last one ended with.
        if app.show.settings.scene != "planet" {
            app.show.set_scene("planet");
        }
        let (hand, soft) = paint_on(&stage, false)?;
        let mut engine = Engine::new(hand, app.reader(), Box::new(crate::app::chance(0x9e37_79b9_7f4a_7c15)));
        if let Some(query) = js::window().match_media("(prefers-reduced-motion: reduce)")? {
            engine.set_instant(query.matches());
            let current = query.clone();
            js::on(&query, "change", move |_: web_sys::Event| {
                with(|shell| {
                    shell.engine.set_instant(current.matches());
                    shell.engine.set_gentle(shell.app.show.settings.gentle);
                });
            });
        }
        engine.set_gentle(app.show.settings.gentle);
        // The planet has been on the page as a picture since it opened. The stage begins where that was taken: in its
        // place, and having heard what the start moves to for as long. A picture only ever looks back half a second, so
        // only that much is written down.
        app.start_front(true, None);
        let steps = (STILL * 10.0) as u32;
        for step in 1..=steps {
            let at = f64::from(step) * 100.0;
            if step + 6 > steps {
                engine.step(at, 0.1);
            } else {
                engine.listen(at, 0.1);
            }
        }
        let painter = egui_glow::Painter::new(Arc::new(paint_on(&sheet, true)?.0), "", None, true).map_err(|error| error.to_string())?;
        let context = egui::Context::default();
        context.enable_accesskit();
        context.set_glyph_rasterizers(vec![letters::elsewhere()]);
        let mut face = Face::new();
        face.read = true;
        let room = js::document().get_element_by_id("twins").ok_or("the page has no room for a screen reader")?;
        let now = Instant::now();
        let kept =
            app.songs.queue.tracks().iter().filter_map(|track| if let studio::queue::Kind::File(path) = &track.kind { Some(path.clone()) } else { None });
        crew::tidy(kept.collect());
        Ok(Self {
            face,
            engine,
            page: Page::new(),
            mirror: Mirror::new(room),
            stage,
            sheet,
            context,
            painter,
            events: touched(),
            held: Modifiers::NONE,
            pads: Pads::new(),
            pace: Pace::default(),
            clip: None,
            wall: None,
            began: now,
            last: now,
            ahead: STILL * 1000.0,
            lit: false,
            drawn: 0,
            soft,
            wanted: false,
            asked: 0.0,
            chose: None,
            sent: [0.0; 3],
            waited: 0.0,
            clear: true,
            dressed: false,
            due: now,
            cost: Duration::ZERO,
            cursor: CursorIcon::Default,
            awake: false,
            lock: std::rc::Rc::default(),
            app,
        })
    }

    /// Once for every picture of the screen.
    fn draw(&mut self) {
        let now = Instant::now();
        let took = (now - self.last).as_secs_f64();
        let at = self.time(now);
        // Nothing gets softer because it was made ready, and nothing in a clip changes its size.
        if self.clip.is_none() && self.app.is_on() && self.app.show.settled() {
            self.pace.push(at, took * 1000.0);
        }
        self.fit();
        self.play(now, took);
        for what in self.pads.pressed(js::document().has_focus().unwrap_or(false)) {
            self.app.run(what);
        }
        // The picture comes first: the controls have a sheet of their own, which keeps what is on it for as long as it takes.
        let sleeps = self.sleeps();
        if now >= self.due || sleeps && !self.events.is_empty() {
            self.controls();
            self.cost = self.cost.mul_f32(0.8) + now.elapsed().mul_f32(0.2);
            self.due = now + if sleeps { ASLEEP } else { (self.cost * SHARE).min(SLOWEST) };
        }
        self.wishes();
    }

    /// The picture goes on while the page is hidden only for whoever looks at another window.
    fn unseen(&mut self) {
        let now = Instant::now();
        if self.wall.is_some() || self.clip.is_some() {
            self.play(now, (now - self.last).as_secs_f64());
        } else {
            if !self.lit {
                self.ahead -= (now - self.last).as_secs_f64() * 1000.0;
            }
            self.last = now;
            spotify::tend(false);
            self.app.songs.player.tend(false);
            self.app.tend();
        }
    }

    /// How far the stage is into its own time, in milliseconds.
    fn time(&self, now: Instant) -> f64 {
        (now - self.began).as_secs_f64() * 1000.0 + self.ahead
    }

    /// Whether the stage draws this time round. With a graphics card it always does.
    fn moves(&mut self, took: f64) -> bool {
        if !self.soft {
            return true;
        }
        let app = &self.app;
        let wanted = app.is_on() || app.show.dark || app.panel != Panel::None || self.wall.is_some() || self.clip.is_some();
        // Another scene or skin is asked for by whoever chose it, with a key as much as with a button. So is a picture
        // that was held and is let go, because what was chosen meanwhile goes on then.
        let now = &app.show.settings;
        let chose = ([now.scene, now.light, now.texture, now.trail], now.held);
        if self.chose.is_some_and(|was| was.0 != chose.0 || was.1 && !chose.1) {
            (self.asked, self.waited) = (ASKED, 0.0);
        }
        self.chose = Some(chose);
        // Once there is a stage it goes along with the page like its picture did before, without the flight, because
        // every step of one has to be drawn.
        let look = app.look.get();
        app.look.set(Look { at_once: true, ..look });
        if self.lit && look.from != self.sent {
            self.asked = self.asked.max(SENT);
        }
        self.sent = look.from;
        // What was on for that does not belong behind the start, and a skin somebody chose has to be there before it
        // rests. One that does not come is not waited for for ever, and a held picture takes none. Should it come
        // after all, it is shown then.
        let settled = app.show.settled();
        let waits = self.asked > 0.0 && !settled && !now.held && self.waited < PATIENCE;
        if self.wanted && !wanted || waits || settled && self.waited >= PATIENCE {
            self.asked = ASKED;
        }
        if settled {
            self.waited = 0.0;
        } else if waits {
            self.waited += took;
        }
        self.wanted = wanted;
        let moves = wanted || self.asked > 0.0;
        self.asked = (self.asked - took.min(0.1)).max(0.0);
        moves
    }

    fn fit(&mut self) {
        let ratio = js::window().device_pixel_ratio().clamp(0.5, 2.0);
        let size = [self.stage.client_width(), self.stage.client_height()].map(|side| f64::from(side.max(1)) * ratio);
        let [wide, high] = self.pace.size(size).map(|side| side as u32);
        if [self.stage.width(), self.stage.height()] != [wide, high] && self.clip.is_none() {
            self.stage.set_width(wide);
            self.stage.set_height(high);
            // A canvas forgets its picture with its size.
            if self.lit {
                self.asked = ASKED;
            }
        }
        self.engine.set_size(f64::from(self.stage.width()), f64::from(self.stage.height()));
        let [wide, high] = size.map(|side| side.round() as u32);
        if [self.sheet.width(), self.sheet.height()] != [wide, high] {
            self.sheet.set_width(wide);
            self.sheet.set_height(high);
        }
    }

    /// Hears, and draws the stage.
    fn play(&mut self, now: Instant, took: f64) {
        self.last = now;
        spotify::tend(!js::document().hidden());
        self.app.ear.tend();
        self.app.songs.player.tend(!js::document().hidden());
        let dt = if self.app.show.settings.held { 0.0 } else { took.min(0.1) };
        self.app.start_front(true, Some(self.page.wears()));
        // Until the stage is seen it only goes on where that makes a picture, so it is still where the planet's own
        // picture was taken when it takes over.
        let moves = self.moves(took) && (self.lit || self.app.show.settled());
        let went = match (moves, self.lit) {
            (false, _) => 0.0,
            (true, false) => dt,
            (true, true) => took,
        };
        self.ahead -= (took - went) * 1000.0;
        if moves {
            self.engine.step(self.time(now), dt);
            self.drawn += u32::from(!self.lit);
        } else {
            // What goes by the stage's time is told how long this took, not how long the last picture did.
            self.engine.frame().dt = dt;
        }
        self.app.update(&mut self.engine);
        // A stage that only moves because it was asked would rest before one scene has melted into the next, so the
        // next is on at once.
        if self.soft && !self.wanted {
            self.engine.cut();
        }
        super::models::tend(&mut self.engine);
        if let Some(clip) = &self.clip {
            let left = clip.left();
            if left == Some(0.0) {
                clip.finish();
            }
            self.app.clip = Some(left.map_or(Clipping::Saving, Clipping::Left));
            if let Some(done) = clip.done() {
                let silent = clip.silent;
                (self.clip, self.app.clip, self.app.show.calm) = (None, None, false);
                match done {
                    // Ended before it began.
                    Err(why) if why.is_empty() => {}
                    done => self.app.clipped(done.map(|()| None), silent),
                }
            }
        }
        if self.wall.as_ref().is_some_and(|wall| !wall.is_open()) {
            self.wall = None;
            self.app.show.wall = false;
        }
        if let Some(wall) = &mut self.wall {
            let song = self.app.title.as_ref().filter(|(_, since)| since.elapsed().as_secs_f32() < 9.0);
            wall.say(song.map(|(song, _)| (song.title.as_str(), song.artist.as_str())));
        }
        if !self.lit && self.drawn >= if self.soft { DIM } else { 1 } {
            self.lit = true;
            let _ = js::document().document_element().map(|all| all.set_attribute("data-lit", ""));
        }
        self.wake();
    }

    /// Whether there is nothing to see of the controls. For a screen reader they are still there.
    fn sleeps(&self) -> bool {
        self.face.sleeps() && !ui::titled(&self.app, self.app.show.dark) && self.app.note.is_none() && self.app.panel == Panel::None
    }

    fn controls(&mut self) {
        if !self.dressed {
            return self.page.show(&mut self.app, theme::sample(&self.engine.stops(), 0.4));
        }
        self.events.extend(self.mirror.wishes());
        // As large as the stage, which can always be measured. The sheet has no size while it is away.
        let size = vec2(self.stage.client_width().max(1) as f32, self.stage.client_height().max(1) as f32);
        let (ratio, screen) = (self.sheet.width() as f32 / size.x, Rect::from_min_size(Pos2::ZERO, size));
        let mut input = RawInput {
            screen_rect: Some(screen),
            time: Some(self.began.elapsed().as_secs_f64()),
            events: std::mem::take(&mut self.events),
            focused: true,
            max_texture_side: Some(self.painter.max_texture_side()),
            ..RawInput::default()
        };
        if let Some(view) = input.viewports.get_mut(&input.viewport_id) {
            view.native_pixels_per_point = Some(ratio);
        }
        let (app, face) = (&mut self.app, &mut self.face);
        let mut output = self.context.run_ui(input, |ui| face.show(app, ui));
        let size = [self.sheet.width(), self.sheet.height()];
        let empty = output.shapes.iter().all(|shape| matches!(shape.shape, egui::Shape::Noop)) || self.sleeps();
        // An empty sheet over the picture still costs something, so it goes away.
        if empty != self.clear {
            self.clear = empty;
            let _ = self.sheet.toggle_attribute_with_force("hidden", empty);
        }
        if empty {
            self.painter.paint_and_update_textures(size, ratio, &[], &mut output.textures_delta);
        } else {
            self.painter.clear(size, [0.0; 4]);
            let shapes = self.context.tessellate(output.shapes, output.pixels_per_point);
            self.painter.paint_and_update_textures(size, output.pixels_per_point, &shapes, &mut output.textures_delta);
        }
        if let Some(tree) = &output.platform_output.accesskit_update {
            self.mirror.show(tree);
        }
        let cursor = if self.face.sleeps() { CursorIcon::None } else { output.platform_output.cursor_icon };
        if cursor != self.cursor {
            self.cursor = cursor;
            if let Some(body) = js::document().body() {
                let _ = body.style().set_property(
                    "cursor",
                    match cursor {
                        CursorIcon::None => "none",
                        CursorIcon::PointingHand => "pointer",
                        CursorIcon::Grab => "grab",
                        CursorIcon::Grabbing => "grabbing",
                        _ => "default",
                    },
                );
            }
        }
        let now = theme::sample(&self.engine.stops(), self.app.frame.centre);
        self.page.show(&mut self.app, now);
    }

    fn wishes(&mut self) {
        for wish in std::mem::take(&mut self.app.wishes) {
            let page = js::document();
            let full = page.fullscreen_element().is_some();
            match wish {
                Wish::FullScreen(true) | Wish::ToggleFullScreen if !full => {
                    if let Some(all) = page.document_element() {
                        let _ = all.request_fullscreen();
                    }
                }
                Wish::FullScreen(false) | Wish::ToggleFullScreen if full => page.exit_fullscreen(),
                Wish::FullScreen(_) | Wish::ToggleFullScreen => {}
                Wish::Wall(open) => {
                    self.wall = if open { Wall::open(&self.stage) } else { None };
                    self.app.show.wall = self.wall.is_some();
                    self.app.say(match (open, &self.wall) {
                        (true, Some(_)) => "Drag that window to your TV, then press F in it to fill the screen.",
                        (true, None) => "Your browser blocked the other window. Allow it for this page, then try again.",
                        _ => "The other window is closed.",
                    });
                }
                Wish::Clip => self.film(),
                Wish::Music => self.page.open_music(&mut self.app),
                Wish::Home => self.page.home(&mut self.app),
                // A page has no place on a computer but its own.
                Wish::Small | Wish::Before | Wish::Starts(_) | Wish::Renew | Wish::Close | Wish::Bar => {}
            }
        }
    }

    /// Starts a video, or ends the one that is being made.
    fn film(&mut self) {
        if let Some(clip) = &self.clip {
            return clip.finish();
        }
        // Only a song of one's own is heard in it.
        let sound = if self.app.is_own() { self.app.songs.player.record() } else { None };
        self.clip = Clip::new(&self.stage, sound, self.app.clip_title());
        if self.clip.is_none() {
            return self.app.say("This browser can’t save a video. Chrome, Edge and Safari can.");
        }
        self.app.show.calm = true;
        if self.app.show.strobe {
            self.app.say("The strobe rests while a clip is made.");
        }
    }

    /// Nobody touches the computer while they watch, so it must not go to sleep over it.
    fn wake(&mut self) {
        let awake = (self.app.show.dark || self.app.show.wall) && !js::document().hidden();
        if awake == self.awake {
            return;
        }
        self.awake = awake;
        let place = self.lock.clone();
        if !awake {
            if let Some(release) = place.take().and_then(|lock| js::get(&lock, "release").dyn_into::<js_sys::Function>().ok().map(|release| (lock, release))) {
                let _ = release.1.call0(&release.0);
            }
            return;
        }
        let keeper = js::get(&js::window().navigator(), "wakeLock");
        let Ok(request) = js::get(&keeper, "request").dyn_into::<js_sys::Function>() else { return };
        if let Ok(asked) = request.call1(&keeper, &"screen".into()) {
            spawn_local(async move {
                if let Ok(lock) = wasm_bindgen_futures::JsFuture::from(asked.unchecked_into::<js_sys::Promise>()).await {
                    place.replace(Some(lock));
                }
            });
        }
    }

    /// Does at once what was just asked for: the browser only opens its windows inside a press.
    fn now(&mut self) {
        self.controls();
        self.wishes();
    }
}

fn held(ctrl: bool, alt: bool, shift: bool, meta: bool) -> Modifiers {
    Modifiers { alt, ctrl, shift, mac_cmd: meta, command: ctrl || meta }
}

/// A list only follows a finger once it knows that there is one.
fn finger(event: &PointerEvent, phase: TouchPhase) -> Option<Event> {
    let pos = pos2(event.client_x() as f32, event.client_y() as f32);
    let id = TouchId(event.pointer_id() as u64);
    (event.pointer_type() == "touch").then_some(Event::Touch { device_id: TouchDeviceId(0), id, phase, pos, force: None })
}

/// On a phone the lists have to follow the very first finger, and egui only lets them once there has been one.
fn touched() -> Vec<Event> {
    let phone = js::window().match_media("(pointer: coarse)").ok().flatten().is_some_and(|query| query.matches());
    let touch = |phase| Event::Touch { device_id: TouchDeviceId(0), id: TouchId(u64::MAX), phase, pos: Pos2::ZERO, force: None };
    if phone {
        vec![touch(TouchPhase::Start), touch(TouchPhase::End)]
    } else {
        vec![]
    }
}

fn element(event: &web_sys::Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn listen() {
    let window = js::window();
    let place = |event: &PointerEvent| pos2(event.client_x() as f32, event.client_y() as f32);
    js::on(&window, "pointermove", move |event: PointerEvent| {
        with(|shell| {
            shell.events.push(Event::PointerMoved(place(&event)));
            let over = element(&event).is_some_and(|target| shell.page.has(&target));
            // A finger on its way scrolls. A mouse that is held down runs over the rings.
            if event.pointer_type() != "touch" && shell.page.touch(&shell.app, (!over).then_some(place(&event)), event.buttons() & 1 == 1) {
                shell.asked = ASKED;
            }
        });
        light(&event);
    });
    for (name, pressed) in [("pointerdown", true), ("pointerup", false)] {
        js::on(&window, name, move |event: PointerEvent| {
            let button = match event.button() {
                0 => PointerButton::Primary,
                1 => PointerButton::Middle,
                2 => PointerButton::Secondary,
                _ => return,
            };
            with(|shell| {
                // What is HTML looks after itself.
                if element(&event).is_some_and(|target| shell.page.has(&target)) {
                    return;
                }
                let pos = place(&event);
                // The browser calls it a press when a finger is lifted without having scrolled, and only then may there be a sound.
                if button == PointerButton::Primary && pressed != (event.pointer_type() == "touch") && shell.page.touch(&shell.app, Some(pos), true) {
                    shell.asked = ASKED;
                }
                let modifiers = held(event.ctrl_key(), event.alt_key(), event.shift_key(), event.meta_key());
                shell.events.extend(finger(&event, if pressed { TouchPhase::Start } else { TouchPhase::End }));
                shell.events.extend([Event::PointerMoved(pos), Event::PointerButton { pos, button, pressed, modifiers }]);
                if !pressed {
                    shell.now();
                    // A finger that was lifted points at nothing.
                    if event.pointer_type() == "touch" {
                        shell.events.push(Event::PointerGone);
                    }
                }
            });
        });
    }
    js::on(&js::document(), "pointerleave", |_: PointerEvent| with(|shell| shell.events.push(Event::PointerGone)));
    // The browser took the finger for itself. What it held is let go, or the next touch would drag it along.
    js::on(&window, "pointercancel", move |event: PointerEvent| {
        let gone = Event::PointerButton { pos: place(&event), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE };
        with(|shell| shell.events.extend(finger(&event, TouchPhase::Cancel).into_iter().chain([gone, Event::PointerGone])));
    });
    js::on_active(&window, "wheel", |event: WheelEvent| {
        with(|shell| {
            if shell.page.asks() || shell.page.scrolls() || element(&event).is_some_and(|target| shell.page.has(&target)) {
                return;
            }
            event.prevent_default();
            let unit = match event.delta_mode() {
                WheelEvent::DOM_DELTA_LINE => MouseWheelUnit::Line,
                WheelEvent::DOM_DELTA_PAGE => MouseWheelUnit::Page,
                _ => MouseWheelUnit::Point,
            };
            let delta = -vec2(event.delta_x() as f32, event.delta_y() as f32);
            shell.events.push(Event::MouseWheel { unit, delta, phase: TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: shell.held });
        });
    });
    for (name, pressed) in [("keydown", true), ("keyup", false)] {
        js::on_active(&window, name, move |event: KeyboardEvent| key(&event, pressed));
    }
    // Whatever says what it does in the HTML.
    js::on(&js::document(), "click", |event: web_sys::MouseEvent| {
        let Some(what) = element(&event).and_then(|target| target.closest("[data-do]").ok().flatten()).and_then(|target| target.get_attribute("data-do"))
        else {
            return;
        };
        with(|shell| {
            let Shell { page, app, .. } = shell;
            page.press(app, &what);
            // A new skin is something to look at.
            if what.starts_with("wear ") {
                shell.asked = ASKED;
            }
        });
    });
    drops(&window);
    js::on(&js::document(), "visibilitychange", |_: web_sys::Event| {
        let hidden = js::document().hidden();
        with(|shell| {
            shell.last = Instant::now();
            shell.app.close_book();
            // The browser lets the screen go dark again once the page is hidden, and says nothing. It is asked anew after.
            shell.wake();
            let shown = shell.wall.is_some() || shell.clip.is_some();
            crew::call_every(match (hidden, shown) {
                (true, true) => 16,
                (true, false) if shell.app.is_own() => 200,
                _ => 0,
            });
        });
    });
    // Back from a song is back to the start, and not off the page.
    js::on(&window, "popstate", |_: web_sys::Event| {
        with(|shell| {
            if !Page::deep() && (shell.app.is_on() || shell.app.show.dark) {
                shell.page.home(&mut shell.app);
            }
        });
    });
    js::on(&window, "pagehide", |_: web_sys::Event| with(|shell| shell.app.close_book()));
    // The graphics driver can start again under a page. Everything drawn is gone then, and so the page starts again too.
    if let Ok(stage) = canvas("stage") {
        js::on(&stage, "webglcontextlost", |_: web_sys::Event| {
            js::after(1500, || {
                let _ = js::window().location().reload();
            });
        });
    }
}

fn key(event: &KeyboardEvent, pressed: bool) {
    let modifiers = held(event.ctrl_key(), event.alt_key(), event.shift_key(), event.meta_key());
    with(|shell| {
        shell.held = modifiers;
        let target = element(event);
        let presses = matches!(event.key().as_str(), " " | "Enter");
        let twin = target.as_ref().is_some_and(|target| target.closest("#twins").ok().flatten().is_some());
        if event.key() == "Escape" && shell.page.has_keys() && !shell.page.asks() {
            if pressed {
                shell.app.panel = Panel::None;
            }
            return;
        }
        // Tab goes from button to button by itself, and what it reached is pressed by the browser.
        if event.key() == "Tab" || shell.page.has_keys() || (presses && (twin || target.is_some_and(|target| shell.page.has(&target)))) {
            return;
        }
        let Some(key) = Key::from_name(&event.key()).or_else(|| Key::from_name(&event.code())) else { return };
        // The browser's own shortcuts stay its own.
        if modifiers.ctrl || modifiers.mac_cmd || (matches!(key, Key::F5 | Key::F12)) {
            return;
        }
        event.prevent_default();
        let by = match key {
            Key::ArrowDown => 0.25,
            Key::ArrowUp => -0.25,
            Key::PageDown => 1.0,
            Key::PageUp => -1.0,
            Key::End => 99.0,
            Key::Home => -99.0,
            _ => 0.0,
        };
        if by != 0.0 && shell.page.scrolls() {
            if pressed {
                shell.page.scroll(by);
            }
            return;
        }
        shell.events.push(Event::Key { key, physical_key: None, pressed, repeat: event.repeat(), modifiers });
        if pressed {
            shell.now();
        }
    });
}

/// Songs that are dropped on the page.
fn drops(window: &web_sys::Window) {
    let holds = |event: &DragEvent| event.data_transfer().is_some_and(|data| data.types().iter().any(|kind| kind == "Files"));
    js::on_active(window, "dragover", move |event: DragEvent| {
        event.prevent_default();
        with(|shell| shell.app.dropping = holds(&event));
    });
    js::on(window, "dragleave", |event: DragEvent| {
        if event.related_target().is_none() {
            with(|shell| shell.app.dropping = false);
        }
    });
    js::on_active(window, "drop", |event: DragEvent| {
        event.prevent_default();
        let Some(data) = event.data_transfer() else { return };
        with(|shell| shell.app.dropping = false);
        super::choose::dropped(&data, |places| with(|shell| shell.app.dropped(places)));
    });
}

/// The pointer carries a small light, and the edges of the HTML buttons near it catch it as the drawn ones do.
fn light(event: &PointerEvent) {
    let Ok(all) = js::document().query_selector_all("#start:not([data-gone]) .lit, dialog[open] .lit") else { return };
    let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    // All places first and only then what changes: one after the other the browser would work out the page anew for each.
    let places = (0..all.length()).filter_map(|i| all.get(i)).map(|item| {
        let item: HtmlElement = item.unchecked_into();
        let area = item.get_bounding_client_rect();
        let beside = |at: f64, from: f64, to: f64| (from - at).max(at - to).max(0.0);
        let near = beside(x, area.left(), area.right()).hypot(beside(y, area.top(), area.bottom())) < 150.0;
        (item, [x - area.left(), y - area.top()], near)
    });
    for (item, at, near) in places.collect::<Vec<_>>() {
        let style = item.style();
        if near {
            let _ = style.set_property("--x", &format!("{:.0}px", at[0]));
            let _ = style.set_property("--y", &format!("{:.0}px", at[1]));
        } else if style.get_property_value("--x").is_ok_and(|was| !was.is_empty()) {
            let _ = style.remove_property("--x");
            let _ = style.remove_property("--y");
        }
    }
}
