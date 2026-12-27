//! The parts of the page that are plain HTML: the start, which is there before Waveline has arrived, and what the browser
//! is about to ask.

use super::music::Music;
use super::notes::{self, Notes};
use super::{js, spotify, store};
use crate::app::{App, Panel};
use crate::sound::{Source, Trouble};
use egui::{Color32, Pos2};
use stage::lights::Stops;
use stage::skins::{Skin, SKINS};
use std::cell::Cell;
use std::rc::Rc;
use studio::queue::Kind;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{CanvasRenderingContext2d, Element, FontFaceSetLoadStatus, HtmlCanvasElement, HtmlDialogElement, HtmlElement, HtmlImageElement, Response};
use web_time::{Duration, Instant};

/// Where the code lives says how many people gave it a star.
const HUB: &str = "https://api.github.com/repos/saakedev/waveline";

/// What the large button says when there is no song of one's own.
const PLAY: &str = "Play a song";

/// How long the desk shows one thing before it goes on to the next.
const TURN: Duration = Duration::from_secs(7);
/// The keyboard and the mouse take their colours from this many parts of the sound.
const COLUMNS: usize = 24;

/// How long the song that comes with the page plays before it says that anything else could, too.
const YOURS: Duration = Duration::from_secs(22);

/// The large words at the top. Each letter listens to a pitch of its own, the first to the lowest.
#[derive(Default)]
struct Letters {
    /// Each with its pitch, and how far up and how colourful it was in the last picture.
    all: Vec<(HtmlElement, f64, [u8; 2])>,
    tried: bool,
}

/// The desk that shows what the app does, with what is on the stage in it.
struct Desk {
    place: Element,
    live: HtmlCanvasElement,
    brush: CanvasRenderingContext2d,
    /// The planet as a picture, which is all there is before the stage has drawn.
    still: Option<HtmlImageElement>,
    /// What can be shown, each with its name.
    things: Vec<(Element, String)>,
    showing: usize,
    since: Instant,
    /// Nobody has pressed one yet, so they take turns.
    turns: bool,
    seen: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Bring {
    No,
    Now,
    Failed,
}

/// The song that comes with the page: pressed and on its way, or the one in the queue that plays.
#[derive(Clone, Copy)]
enum Ours {
    Coming,
    Plays(u64),
}

pub struct Page {
    start: Element,
    desk: Desk,
    guide: HtmlDialogElement,
    last: Element,
    /// How it looked last, so that only what is new is written.
    shown: Option<bool>,
    behind: Option<bool>,
    song: Option<String>,
    /// The song that comes with this copy of the page, and how bringing it went.
    demo: Option<String>,
    brings: Rc<Cell<Bring>>,
    now: Color32,
    /// The parts of the start from top to bottom, each with the skin the planet puts on for it.
    parts: Vec<(Element, String)>,
    /// Which of them is being read.
    part: usize,
    /// What the planet wears for the part that is read, and whether somebody chose something themselves.
    wears: &'static Skin,
    picked: bool,
    worn: Option<&'static str>,
    music: Music,
    letters: Letters,
    stage: HtmlCanvasElement,
    /// What the planet is played on, once somebody does, and the ring that was struck last.
    notes: Option<Notes>,
    struck: Option<usize>,
    /// The words that ask for a song of one's own, since when the one of this page plays, and whether they were there.
    yours: Element,
    since: Option<Instant>,
    ours: Option<Ours>,
    asked: bool,
    /// Somebody just came back from Spotify's own page.
    back: bool,
}

fn find(what: &str) -> Element {
    js::document().query_selector(what).ok().flatten().unwrap_or_else(|| panic!("the page has no {what}"))
}

fn mark(what: &Element, name: &str, on: bool) {
    let _ = what.toggle_attribute_with_force(name, on);
}

fn every(what: &str) -> Vec<Element> {
    let Ok(all) = js::document().query_selector_all(what) else { return vec![] };
    (0..all.length()).filter_map(|at| all.get(at)?.dyn_into().ok()).collect()
}

/// Whoever is on a phone gets the address over to their computer, any way they like. Has to begin inside the press, and
/// says only what really happened.
fn send() {
    const PLACE: &str = "https://wavelineapp.com/";
    let hands = js::window().navigator();
    let ask = |to: &JsValue, name: &str, with: &JsValue| -> Option<js_sys::Promise> {
        js::get(to, name).dyn_into::<js_sys::Function>().ok()?.call1(to, with).ok()?.dyn_into().ok()
    };
    let what = js::object([("title", "Waveline".into()), ("text", "The music visualizer for my PC".into()), ("url", PLACE.into())]);
    let shared = ask(&hands, "share", &what);
    let copied = if shared.is_none() { ask(&js::get(&hands, "clipboard"), "writeText", &PLACE.into()) } else { None };
    spawn_local(async move {
        let went = |asked: Option<js_sys::Promise>| async { JsFuture::from(asked.ok_or(JsValue::NULL)?).await };
        if shared.is_some() {
            match went(shared).await {
                Ok(_) => return,
                // They looked at it and chose nothing.
                Err(why) if js::name_of(&why) == "AbortError" => return,
                Err(_) => {}
            }
        }
        let said = if went(copied).await.is_ok() { "Copied. Paste it to yourself." } else { "Open wavelineapp.com on your PC." };
        for place in every("[data-send]") {
            place.set_text_content(Some(said));
        }
    });
}

/// Without an answer the page just says nothing about it.
async fn count_stars() -> Result<(), JsValue> {
    let answer: Response = JsFuture::from(js::window().fetch_with_str(HUB)).await?.unchecked_into();
    let said = JsFuture::from(answer.json()?).await?;
    let Some(stars) = js::get(&said, "stargazers_count").as_f64() else { return Ok(()) };
    // The first few are not worth showing off with.
    if stars < 10.0 {
        return Ok(());
    }
    for place in every("[data-stars]") {
        place.set_text_content(Some(&short(stars)));
        mark(&place, "hidden", false);
    }
    Ok(())
}

/// 1240 is 1.2k, as GitHub writes it.
fn short(stars: f64) -> String {
    if stars < 1000.0 {
        format!("{stars:.0}")
    } else {
        format!("{:.1}k", stars / 1000.0).replace(".0k", "k")
    }
}

impl Letters {
    /// Every letter gets a place of its own, as wide as it was, so that one can grow without moving the others.
    fn part(&mut self) -> Result<(), JsValue> {
        let page = js::document();
        // Before the typeface is here they are all another width.
        if self.tried || page.fonts().status() != FontFaceSetLoadStatus::Loaded {
            return Ok(());
        }
        self.tried = true;
        let head = find("#hero h1");
        let (Some(text), words) = (head.first_child(), head.text_content().unwrap_or_default()) else { return Ok(()) };
        let size = page.default_view().and_then(|view| view.get_computed_style(&head).ok()?).and_then(|style| style.get_property_value("font-size").ok());
        let size: f64 = size.and_then(|size| size.trim_end_matches("px").parse().ok()).unwrap_or(100.0);
        let range = page.create_range()?;
        let mut widths = vec![];
        for (i, letter) in words.encode_utf16().enumerate() {
            range.set_start(&text, i as u32)?;
            range.set_end(&text, i as u32 + 1)?;
            widths.push((letter, range.get_bounding_client_rect().width() / size));
        }
        let many = widths.len() as f64;
        head.set_text_content(None);
        // Read aloud it is still one sentence.
        head.set_attribute("aria-label", &words)?;
        let mut word = page.create_element("span")?;
        for (i, (letter, wide)) in widths.into_iter().enumerate() {
            if letter == u16::from(b' ') {
                word.set_attribute("aria-hidden", "true")?;
                head.append_child(&word)?;
                head.append_child(&page.create_text_node(" "))?;
                word = page.create_element("span")?;
                continue;
            }
            let place: HtmlElement = page.create_element("i")?.unchecked_into();
            place.set_text_content(Some(&String::from_utf16_lossy(&[letter])));
            place.style().set_property("width", &format!("{wide:.4}em"))?;
            word.append_child(&place)?;
            self.all.push((place, (i as f64 + 0.5) / many, [0; 2]));
        }
        word.set_attribute("aria-hidden", "true")?;
        head.append_child(&word)?;
        Ok(())
    }

    /// Only ever stretches them, which costs a browser next to nothing. A letter this large that changes its weight has to be
    /// drawn again every time, and a phone can't keep up with that.
    fn move_to(&mut self, spectrum: &[f32], now: Color32) {
        for (letter, at, was) in &mut self.all {
            let at = *at;
            let heard = spectrum.get((at * spectrum.len() as f64) as usize).copied().unwrap_or(0.0);
            // What the planet always hears a little of leaves them where they are.
            let up = ((heard - 0.6) / 0.4).clamp(0.0, 1.0);
            // A colour is painted, so there are only a few of them.
            let is = [(up * 100.0) as u8, (up * 4.0).round() as u8];
            if is[0] != was[0] {
                let _ = letter.style().set_property("transform", &format!("scaleY({:.2})", 1.0 + up * 0.38));
            }
            if is[1] != was[1] {
                let tint = |own: u8, white: f32| white + (f32::from(own) - white) * f32::from(is[1]) * 0.15;
                let _ =
                    letter.style().set_property("color", &format!("rgb({:.0} {:.0} {:.0})", tint(now.r(), 255.0), tint(now.g(), 248.0), tint(now.b(), 238.0)));
            }
            *was = is;
        }
    }
}

impl Desk {
    fn new() -> Self {
        let live: HtmlCanvasElement = find("#live").unchecked_into();
        let brush = live.get_context("2d").ok().flatten().expect("a canvas to paint on").unchecked_into();
        let things = every(".thing").into_iter().filter_map(|thing| {
            let does = thing.query_selector("button").ok()??.get_attribute("data-do")?;
            Some((thing, does.strip_prefix("show ")?.to_string()))
        });
        let still = js::document().query_selector("#still img").ok().flatten().and_then(|still| still.dyn_into().ok());
        Self { place: find(".desk"), live, brush, still, things: things.collect(), showing: 0, since: Instant::now(), turns: true, seen: false }
    }

    fn show(&mut self, at: usize) {
        (self.showing, self.since) = (at, Instant::now());
        let _ = self.place.set_attribute("data-show", &self.things[at].1);
        for (i, (thing, _)) in self.things.iter().enumerate() {
            mark(thing, "data-on", i == at);
            if let Ok(Some(button)) = thing.query_selector("button") {
                let _ = button.set_attribute("aria-expanded", if i == at { "true" } else { "false" });
            }
        }
    }

    /// Whoever points at it or walks through it with the keys is still reading.
    fn tend(&mut self) {
        if self.turns
            && self.seen
            && self.since.elapsed() > TURN
            && !self.place.parent_element().is_some_and(|real| real.matches(":hover, :focus-within").unwrap_or(false))
        {
            self.show((self.showing + 1) % self.things.len());
        }
    }

    fn paint(&self, stage: &HtmlCanvasElement, lit: bool, stops: &Stops, spectrum: &[f32], level: f64) {
        let [wide, high] = [self.live.width(), self.live.height()].map(f64::from);
        if self.things[self.showing].1 == "lights" {
            let light = self.brush.create_linear_gradient(0.0, 0.0, wide, 0.0);
            for i in 0..COLUMNS {
                let part = i as f32 / (COLUMNS - 1) as f32;
                let heard = spectrum.get((part * spectrum.len() as f32 * 0.7) as usize).copied().unwrap_or(0.0);
                let colour = crate::theme::sample(stops, f64::from(part)).gamma_multiply((0.3 + level as f32 * 0.35 + heard * 0.6).min(1.0));
                let _ = light.add_color_stop(part, &format!("rgb({} {} {})", colour.r(), colour.g(), colour.b()));
            }
            self.brush.set_fill_style_canvas_gradient(&light);
            return self.brush.fill_rect(0.0, 0.0, wide, high);
        }
        // As much of the middle as fits.
        let from = [stage.width(), stage.height()].map(f64::from);
        let part = (from[0] / wide).min(from[1] / high);
        let size = [wide * part, high * part];
        if !lit {
            // The picture lies over the stage on the page, and here it lies over the same part of it.
            let Some(still) = self.still.as_ref().filter(|still| still.complete() && still.natural_width() > 0) else { return };
            let (all, own) = (stage.get_bounding_client_rect(), still.get_bounding_client_rect());
            let by = [from[0] / all.width().max(1.0) / part, from[1] / all.height().max(1.0) / part];
            let at = [(own.left() - all.left()) * by[0] - (from[0] - size[0]) / 2.0 / part, (own.top() - all.top()) * by[1] - (from[1] - size[1]) / 2.0 / part];
            self.brush.set_fill_style_str("#000");
            self.brush.fill_rect(0.0, 0.0, wide, high);
            let _ = self.brush.draw_image_with_html_image_element_and_dw_and_dh(still, at[0], at[1], own.width() * by[0], own.height() * by[1]);
            return;
        }
        let _ = self.brush.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            stage,
            (from[0] - size[0]) / 2.0,
            (from[1] - size[1]) / 2.0,
            size[0],
            size[1],
            0.0,
            0.0,
            wide,
            high,
        );
    }
}

/// Whoever follows a link in Instagram or TikTok gets a small browser of theirs, with no address bar to allow anything in.
fn inside_an_app() -> bool {
    let name = js::window().navigator().user_agent().unwrap_or_default();
    ["Instagram", "FBAN", "FBAV", "TikTok", "musical_ly", "BytedanceWebview"].iter().any(|app| name.contains(app))
}

fn skin(id: &str) -> Option<&'static Skin> {
    SKINS.iter().find(|skin| skin.id == id)
}

impl Page {
    pub fn new() -> Self {
        spawn_local(async {
            let _ = count_stars().await;
        });
        Self {
            start: find("#start"),
            desk: Desk::new(),
            guide: find("#guide").unchecked_into(),
            last: find("#start [data-do=play] strong"),
            shown: None,
            behind: None,
            song: None,
            demo: find("#start [data-do=play]").get_attribute("data-song").filter(|song| !song.is_empty()),
            brings: Rc::new(Cell::new(Bring::No)),
            now: Color32::TRANSPARENT,
            parts: every("#start [data-look]").into_iter().map(|part| (part.clone(), part.get_attribute("data-look").unwrap_or_default())).collect(),
            part: 0,
            wears: &SKINS[0],
            picked: false,
            worn: None,
            music: Music::new(),
            letters: Letters::default(),
            stage: find("#stage").unchecked_into(),
            notes: None,
            struck: None,
            yours: find("#yours"),
            since: None,
            ours: None,
            asked: false,
            back: spotify::start(),
        }
    }

    /// Whether what the pointer or the keys reach is HTML and not something that is drawn.
    pub fn has(&self, target: &Element) -> bool {
        target.closest("#start button, #start a, dialog, #music, #yours").ok().flatten().is_some()
    }

    /// Whether the start is what the wheel and the arrow keys move.
    pub fn scrolls(&self) -> bool {
        self.shown == Some(true) && self.behind == Some(false) && !self.asks()
    }

    /// Moves the start by so many of its own heights.
    pub fn scroll(&self, by: f64) {
        self.start.scroll_by_with_x_and_y(0.0, by * f64::from(self.start.client_height()));
    }

    pub fn asks(&self) -> bool {
        self.guide.open() || self.music.asks()
    }

    /// Whether the keys belong to something in the HTML.
    pub fn has_keys(&self) -> bool {
        self.asks() || self.music.has_keys()
    }

    pub fn open_music(&self, app: &mut App) {
        self.music.open(app);
    }

    /// Once a picture.
    pub fn show(&mut self, app: &mut App, now: Color32) {
        let shown = !app.is_on() && !app.show.dark;
        if self.shown.replace(shown) != Some(shown) {
            mark(&self.start, "data-gone", !shown);
            mark(&self.start, "inert", !shown);
            if !shown {
                self.guide.close();
                // The song has the floor now.
                if let Some(notes) = self.notes.take() {
                    notes.close();
                }
                app.touch.borrow_mut().point(None);
            }
            self.tell(shown);
        }
        // What is drawn lies over it, so nothing under that may be pressed.
        let behind = app.panel != Panel::None || app.ask.is_some() || app.dropping;
        if self.behind.replace(behind) != Some(behind) {
            mark(&self.start, "data-behind", behind);
        }
        if shown {
            self.read(app);
            if self.part == 0 {
                let _ = self.letters.part();
                self.letters.move_to(&app.frame.spectrum, now);
            }
        }
        self.offer(app);
        // Without it there are the ones Waveline plays by itself.
        if self.brings.get() == Bring::Failed && self.demo.take().is_some() {
            self.last.set_text_content(Some(PLAY));
            app.play_demo();
        }
        // Songs from an earlier visit are still in the queue.
        let song = app.songs.queue.current().filter(|track| matches!(track.kind, Kind::File(_))).map(|track| track.title.clone());
        if self.song != song {
            self.last.set_text_content(Some(&song.as_ref().map_or(PLAY.into(), |title| format!("Play “{title}”"))));
            // What it is called is nobody else's business, so whoever counts presses is told that it is somebody's own.
            if let Ok(Some(button)) = self.last.closest("button") {
                mark(&button, "data-own", song.is_some());
            }
            self.song = song;
        }
        // Every change of it makes the browser look at the whole page again, so the ones nobody can see are left out.
        let far = |a: u8, b: u8| a.abs_diff(b) > 3;
        if shown && (far(self.now.r(), now.r()) || far(self.now.g(), now.g()) || far(self.now.b(), now.b())) {
            self.now = now;
            let root: web_sys::HtmlElement = js::document().document_element().expect("a page").unchecked_into();
            let _ = root.style().set_property("--now", &format!("rgb({} {} {})", now.r(), now.g(), now.b()));
        }
        if self.back && (spotify::is_on() || spotify::problem().is_some()) {
            self.back = false;
            if spotify::problem().is_some() {
                self.music.show_login();
            } else {
                app.panel = Panel::Music;
            }
        }
        self.music.show(app);
        if let Some((source, why)) = app.trouble.take() {
            self.trouble(app, &source, why);
        }
    }

    /// Once the song that comes with the page had its moment, it asks for one of theirs. Once, and never over anything else.
    fn offer(&mut self, app: &App) {
        let song = app.songs.queue.current().map(|track| track.id).filter(|_| app.is_own() && app.songs.playing());
        if let (Some(Ours::Coming), Some(id)) = (self.ours, song) {
            (self.ours, self.since) = (Some(Ours::Plays(id)), Some(Instant::now()));
        }
        // Stopped, or on to another one: whatever plays from then on is theirs.
        let still = matches!(self.ours, Some(Ours::Plays(id)) if app.is_own() && app.songs.queue.current().is_some_and(|track| track.id == id));
        if matches!(self.ours, Some(Ours::Plays(_))) && !still {
            (self.ours, self.since) = (None, None);
        }
        let plays = still && song.is_some() && app.panel == Panel::None;
        if plays && !self.asked && self.since.is_some_and(|since| since.elapsed() > YOURS) {
            self.asked = true;
            mark(&self.yours, "data-on", true);
            mark(&self.yours, "inert", false);
        } else if !plays && self.yours.has_attribute("data-on") {
            self.leave_be();
        }
    }

    fn leave_be(&self) {
        mark(&self.yours, "data-on", false);
        mark(&self.yours, "inert", true);
    }

    /// How high on the planet a place on the screen is, from 0 at the bottom to 1 at the top.
    fn height(&self, at: Pos2) -> Option<f64> {
        let place = self.stage.get_bounding_client_rect();
        let (wide, high) = (place.width().max(1.0), place.height().max(1.0));
        // The same steps as in planet.glsl, the other way round: halves of the height, up being up.
        let mut x = ((f64::from(at.x) - place.left()) / wide * 2.0 - 1.0) * wide / high;
        let mut y = 1.0 - (f64::from(at.y) - place.top()) / high * 2.0 - 0.05;
        if wide < high {
            let small = wide / high * 1.25;
            (x, y) = (x / small, y / small);
        }
        // Seen from somewhere else, it is somewhere else.
        let [right, up, near] = stage::lead::lead().view;
        let far = (2.1 - near) / 2.1;
        (x, y) = (x * far - right, y * far - up);
        const ROUND: f64 = 0.54;
        // What sounds stands up out of it, so a little beside it counts as well.
        if x.hypot(y) > ROUND * 1.2 {
            return None;
        }
        let lean = 0.44f64;
        let up = (y * lean.cos() - x * lean.sin()) / ROUND;
        Some((up * 0.5 + 0.5).clamp(0.0, 0.999))
    }

    /// The pointer is there, or nowhere. The planet is an instrument while nothing else plays. Says whether a ring was
    /// struck.
    pub fn touch(&mut self, app: &App, at: Option<Pos2>, pressed: bool) -> bool {
        let plays = self.shown == Some(true) && self.behind == Some(false) && !self.asks() && self.parts[self.part].0.id() != "app";
        let note = at.filter(|_| plays).and_then(|at| self.height(at)).map(notes::note);
        // Rings rise where the notes are, so what is seen and what is heard are the same.
        let middle = |note: usize| (note as f64 + 0.5) / notes::NOTES as f64;
        app.touch.borrow_mut().point(note.map(middle));
        mark(&self.start, "data-near", note.is_some());
        let Some(note) = note.filter(|_| pressed) else {
            self.struck = None;
            return false;
        };
        // Held down, every ring sounds once on the way.
        if self.struck.replace(note) == Some(note) {
            return false;
        }
        app.touch.borrow_mut().strike(middle(note));
        mark(&self.start, "data-played", true);
        if self.notes.is_none() {
            self.notes = Notes::new().ok();
        }
        if let Some(notes) = &self.notes {
            let _ = notes.strike(note, app.show.settings.volume);
        }
        true
    }

    /// The page itself knows what is being read, because that decides where the planet is.
    fn tell(&self, shown: bool) {
        let Some(root) = js::document().document_element() else { return };
        let _ = if shown { root.set_attribute("data-part", &self.parts[self.part].0.id()) } else { root.remove_attribute("data-part") };
    }

    /// The planet changes with what is being read. What somebody chose themselves stays on, except where it does not belong.
    fn read(&mut self, app: &mut App) {
        let (top, high) = (self.start.scroll_top(), self.start.client_height().max(1));
        let part = self.parts.iter().rposition(|(part, _)| part.unchecked_ref::<HtmlElement>().offset_top() < top + high * 3 / 5).unwrap_or(0);
        if part != self.part {
            self.part = part;
            mark(&self.start, "data-down", part > 0);
            self.tell(true);
            self.desk.since = Instant::now();
        }
        let (own, meant) = (app.show.lead(), skin(&self.parts[part].1));
        self.wears = meant.filter(|meant| !self.picked || meant.spooky && !own.spooky).unwrap_or(own);
        let place = self.desk.place.get_bounding_client_rect();
        self.desk.seen = place.top() < f64::from(high) && place.bottom() > 0.0;
        self.desk.tend();
        if self.worn != Some(self.wears.id) {
            self.worn = Some(self.wears.id);
            for look in every("#start .look") {
                let on = look.get_attribute("data-do").is_some_and(|does| does.strip_prefix("wear ") == self.worn);
                let _ = look.set_attribute("aria-pressed", if on { "true" } else { "false" });
            }
        }
    }

    /// What the planet wears while nothing is on.
    pub fn wears(&self) -> &'static Skin {
        self.wears
    }

    /// The desk shows what the stage does, or the picture of the planet for as long as the stage is not `lit`. Once a
    /// picture.
    pub fn paint(&self, app: &App, stage: &HtmlCanvasElement, lit: bool) {
        if self.shown == Some(true) && self.desk.seen {
            self.desk.paint(stage, lit, &app.stops, &app.frame.spectrum, app.frame.level);
        }
    }

    fn trouble(&self, app: &mut App, source: &Source, why: Trouble) {
        if *source == Source::Microphone {
            return app.say(match why {
                Trouble::Refused | Trouble::Failed if inside_an_app() => {
                    "This app keeps the microphone to itself. Open the page in Safari or Chrome, from the menu at the top."
                }
                Trouble::Refused => "The microphone is blocked. Allow it in your browser’s address bar, then try again.",
                Trouble::Missing => "No microphone was found. Connect one and try again.",
                Trouble::Taken => "Another app is using the microphone. Close it and try again.",
                Trouble::Ended => "The microphone disconnected.",
                _ => "The microphone could not start. Check it and try again.",
            });
        }
        if *source == Source::Here {
            return app.say(match why {
                Trouble::Silent => "The sound was left out. Try again and keep “Also share tab audio” on.",
                Trouble::Ended => "Waveline can’t hear Spotify any more.",
                _ => "Waveline can’t hear Spotify until this tab is shared.",
            });
        }
        self.explain(match why {
            Trouble::First => "",
            Trouble::Silent if *source == Source::Tab => "That tab came without its sound. Choose it again and switch on “Also share tab audio”.",
            Trouble::Silent => "The computer’s sound was left out. Choose the screen again and switch on “Also share system audio”.",
            Trouble::Refused => "Nothing was shared. Choose when you are ready.",
            Trouble::Ended => "The sharing stopped. Choose again to carry on.",
            _ => "This browser would not share the tab. Try again, or use Chrome or Edge.",
        });
    }

    /// What the browser's own window will ask, shown before it opens.
    fn explain(&self, trouble: &str) {
        let words = find("#guide .trouble");
        words.set_text_content(Some(trouble));
        mark(&words, "hidden", trouble.is_empty());
        if !self.guide.open() {
            let _ = self.guide.show_modal();
        }
    }

    /// Somebody pressed something in the HTML. Runs inside that press, because the browser only asks then.
    pub fn press(&mut self, app: &mut App, what: &str) {
        if self.music.press(app, what) {
            return;
        }
        if let Some(skin) = what.strip_prefix("wear ").and_then(skin) {
            self.picked = true;
            app.show.set_scene("planet");
            return app.show.wear(skin);
        }
        if let Some(at) = what.strip_prefix("show ").and_then(|id| self.desk.things.iter().position(|(_, name)| name == id)) {
            self.desk.turns = false;
            return self.desk.show(at);
        }
        if let Some(about) = what.strip_prefix("ask ") {
            for part in every("#works [data-about]") {
                let on = part.get_attribute("data-about").as_deref() == Some(about);
                mark(&part, "data-on", on);
                if part.tag_name() == "BUTTON" {
                    let _ = part.set_attribute("aria-pressed", if on { "true" } else { "false" });
                }
            }
            return;
        }
        // That one says there what came of it.
        if self.yours.has_attribute("data-on") && what != "send" {
            self.leave_be();
            self.ours = None;
            if what == "files" {
                return app.choose_instead();
            }
        }
        match what {
            "send" => send(),
            "top" => self.start.set_scroll_top(0),
            "tab" => app.listen(Source::Tab),
            "choose" => {
                store::write("guided", "yes");
                app.listen(Source::Tab);
            }
            "computer" => app.listen(Source::Everything),
            "files" => {
                self.ours = None;
                app.choose(false);
            }
            "microphone" => app.listen(Source::Microphone),
            "play" if self.song.is_some() => app.play_songs(),
            "play" => match &self.demo {
                Some(place) if self.brings.get() == Bring::No => {
                    self.brings.set(Bring::Now);
                    self.ours = Some(Ours::Coming);
                    self.last.set_text_content(Some("One moment…"));
                    let (place, brings, to) = (place.clone(), self.brings.clone(), app.await_song());
                    spawn_local(async move {
                        brings.set(if super::choose::bring(&place, to).await.is_ok() { Bring::No } else { Bring::Failed });
                    });
                }
                Some(_) if self.brings.get() == Bring::Now => {}
                _ => app.play_demo(),
            },
            "close" => self.guide.close(),
            _ => {}
        }
    }
}
