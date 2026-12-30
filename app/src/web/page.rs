//! The parts of the page that are plain HTML: the start, which is there before Waveline has arrived, and what the browser
//! is about to ask.

use super::music::Music;
use super::notes::{self, Notes};
use super::{js, spotify, store};
use crate::app::{App, Look, Panel};
use crate::sound::{Source, Trouble};
use egui::{Color32, Pos2};
use stage::camera;
use stage::skins::{Skin, SKINS};
use std::cell::Cell;
use std::rc::Rc;
use studio::queue::Kind;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Element, FontFaceSetLoadStatus, HtmlCanvasElement, HtmlDialogElement, HtmlElement, Response};
use web_time::{Duration, Instant};

/// Where the code lives says how many people gave it a star.
const HUB: &str = "https://api.github.com/repos/saakedev/waveline";

/// What the large button says when there is no song of one's own.
const PLAY: &str = "Play a song";

/// What the browser's history calls the step onto something that is on.
const DEEP: &str = "on";

/// How long the song that comes with the page plays before it says that anything else could, too.
const YOURS: Duration = Duration::from_secs(22);

/// The large words at the top. Each letter listens to a pitch of its own, the first to the lowest.
#[derive(Default)]
struct Letters {
    /// Each with its pitch, and how far up and how colourful it was in the last picture.
    all: Vec<(HtmlElement, f64, [u8; 2])>,
    tried: bool,
}

/// Where the planet is looked at from: right, up and nearer.
type View = [f64; 3];

/// Where the planet hangs for a part of the start.
enum Place {
    /// The same everywhere, for a wide picture and for a tall one.
    At([View; 2]),
    /// In the middle of a box that holds nothing else, and as large as fits. So the stylesheet says where.
    In(Element),
}

/// A part of the start: what the planet wears for it, and where it hangs.
struct Part {
    all: HtmlElement,
    look: String,
    place: Place,
    /// Drums are laid under it, because it is about them.
    drums: bool,
}

impl Part {
    fn new(all: Element) -> Self {
        let says = |name: &str| all.get_attribute(name).unwrap_or_default();
        let numbers = |name: &str| -> Option<View> {
            let mut all = says(name).split(',').map(|number| number.trim().parse().ok()).collect::<Option<Vec<f64>>>()?.into_iter();
            Some([all.next()?, all.next()?, all.next()?])
        };
        let place = match (numbers("data-view"), all.query_selector(".orb").ok().flatten()) {
            (Some(wide), _) => Place::At([wide, numbers("data-tall").unwrap_or(wide)]),
            (None, Some(orb)) => Place::In(orb),
            (None, None) => Place::At([[0.0; 3]; 2]),
        };
        Self { look: says("data-look"), place, drums: all.has_attribute("data-drums"), all: all.unchecked_into() }
    }

    /// Where the planet has to be looked at from right now, in a window of this size.
    fn view(&self, wide: f64, high: f64) -> View {
        match &self.place {
            Place::At(views) => views[usize::from(wide < high)],
            Place::In(orb) => {
                let place = orb.get_bounding_client_rect();
                let at = [(place.left() + place.right()) / wide - 1.0, 1.0 - (place.top() + place.bottom()) / high];
                camera::fill(at, place.width().min(place.height()) / high, wide, high)
            }
        }
    }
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
    /// The parts of the start from top to bottom.
    parts: Vec<Part>,
    /// Which of them is being read.
    part: usize,
    /// What the planet wears for the part that is read, and whether somebody chose something themselves.
    wears: &'static Skin,
    picked: bool,
    worn: Option<&'static str>,
    music: Music,
    letters: Letters,
    stage: HtmlCanvasElement,
    /// The planet as a picture, which is all there is before the stage has drawn, and how it was moved last.
    still: HtmlElement,
    moved: String,
    /// Whether the dark skins are the ones on show.
    spooky: bool,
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
    let what = js::object([("title", "Waveline".into()), ("text", "The music visualizer for my computer".into()), ("url", PLACE.into())]);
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
        let said = if went(copied).await.is_ok() { "Copied. Paste it to yourself." } else { "Open wavelineapp.com on your computer." };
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

/// Something is on, or the start is back: a step onwards in the browser's history, or the one back again.
fn step(shown: bool, first: bool) {
    let Ok(history) = js::window().history() else { return };
    let _ = match (shown, Page::deep()) {
        (false, false) => history.push_state(&DEEP.into(), ""),
        // Loaded again while something was on. There is nothing to go back from any more.
        (true, true) if first => history.replace_state(&JsValue::NULL, ""),
        (true, true) => history.back(),
        _ => Ok(()),
    };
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
            guide: find("#guide").unchecked_into(),
            last: find("#start [data-do=play] strong"),
            shown: None,
            behind: None,
            song: None,
            demo: find("#start [data-do=play]").get_attribute("data-song").filter(|song| !song.is_empty()),
            brings: Rc::new(Cell::new(Bring::No)),
            now: Color32::TRANSPARENT,
            parts: every("#start [data-look]").into_iter().map(Part::new).collect(),
            part: 0,
            wears: &SKINS[0],
            picked: false,
            worn: None,
            music: Music::new(),
            letters: Letters::default(),
            stage: find("#stage").unchecked_into(),
            still: find("#still").unchecked_into(),
            moved: String::new(),
            spooky: false,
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

    /// Whether what is on is a step of its own in the browser's history, so that Back leads to the start.
    pub fn deep() -> bool {
        js::window().history().and_then(|history| history.state()).is_ok_and(|state| state == DEEP)
    }

    /// Back to the top of the start.
    pub fn home(&self, app: &mut App) {
        app.panel = Panel::None;
        app.ask = None;
        app.leave();
        self.start.set_scroll_top(0);
    }

    /// Once a picture.
    pub fn show(&mut self, app: &mut App, now: Color32) {
        let shown = !app.is_on() && !app.show.dark;
        let was = self.shown.replace(shown);
        if was != Some(shown) {
            step(shown, was.is_none());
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
    fn height(&self, app: &App, at: Pos2) -> Option<f64> {
        let place = self.stage.get_bounding_client_rect();
        let (wide, high) = (place.width().max(1.0), place.height().max(1.0));
        let at = [(f64::from(at.x) - place.left()) / wide * 2.0 - 1.0, 1.0 - (f64::from(at.y) - place.top()) / high * 2.0];
        camera::pitch(at, wide, high, app.frame.view)
    }

    /// The pointer is there, or nowhere. The planet is an instrument while nothing else plays. Says whether a ring was
    /// struck.
    pub fn touch(&mut self, app: &App, at: Option<Pos2>, pressed: bool) -> bool {
        let plays = self.shown == Some(true) && self.behind == Some(false) && !self.asks();
        let note = at.filter(|_| plays).and_then(|at| self.height(app, at)).map(notes::note);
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
        let _ = if shown { root.set_attribute("data-part", &self.parts[self.part].all.id()) } else { root.remove_attribute("data-part") };
    }

    /// The planet changes with what is being read. What somebody chose themselves stays on.
    fn read(&mut self, app: &mut App) {
        let (top, high) = (self.start.scroll_top(), self.start.client_height().max(1));
        let part = self.parts.iter().rposition(|part| part.all.offset_top() < top + high * 3 / 5).unwrap_or(0);
        if part != self.part {
            self.part = part;
            mark(&self.start, "data-down", part > 0);
            self.tell(true);
        }
        self.fly(app, f64::from(top), f64::from(high));
        if self.spooky != app.show.settings.spooky {
            self.haunt(app.show.settings.spooky);
        }
        let own = app.show.lead();
        self.wears = skin(&self.parts[part].look).filter(|_| !self.picked).unwrap_or(own);
        if self.worn != Some(self.wears.id) {
            self.worn = Some(self.wears.id);
            for look in every("#start .look") {
                let on = look.get_attribute("data-do").is_some_and(|does| does.strip_prefix("wear ") == self.worn);
                let _ = look.set_attribute("aria-pressed", if on { "true" } else { "false" });
            }
        }
    }

    /// Shows the dark skins or the others, by the same switch the app has.
    fn haunt(&mut self, spooky: bool) {
        self.spooky = spooky;
        mark(&find("#looks"), "data-spooky", spooky);
        let _ = find("#looks [role=switch]").set_attribute("aria-checked", if spooky { "true" } else { "false" });
    }

    /// Sends the camera to where the planet belongs. Where one part fills the window it hangs in its place there, and
    /// goes along with it. On the way to the next part it is on its way to the next place.
    fn fly(&mut self, app: &App, top: f64, high: f64) {
        let wide = f64::from(self.start.client_width().max(1));
        // From where on a part fills the window, and until when.
        let fills = |part: &Part| {
            let from = f64::from(part.all.offset_top());
            (from, (from + f64::from(part.all.offset_height()) - high).max(from))
        };
        let at = self.parts.iter().rposition(|part| fills(part).0 <= top + 0.5).unwrap_or(0);
        let (here, next) = (&self.parts[at], self.parts.get(at + 1));
        let mut view = here.view(wide, high);
        if let Some(next) = next {
            let (left, comes) = (fills(here).1, fills(next).0);
            let way = (top - left) / (comes - left).max(1.0);
            if way > 0.0 {
                view = camera::between(view, next.view(wide, high), way);
            }
        }
        app.look.set(Look { from: view, drums: self.parts[self.part].drums, at_once: false });
        self.shift(view, wide, high);
    }

    /// The picture of the planet goes along until the stage is there, and on a browser that never draws the stage by
    /// itself it is all there is.
    fn shift(&mut self, view: View, wide: f64, high: f64) {
        let Place::At(first) = &self.parts[0].place else { return };
        let ((from, small), (to, large)) = (camera::seen(first[usize::from(wide < high)], wide, high), camera::seen(view, wide, high));
        let by = large / small;
        let dots = |at: [f64; 2]| [(at[0] + 1.0) / 2.0 * wide, (1.0 - at[1]) / 2.0 * high];
        let (from, to) = (dots(from), dots(to));
        let moved = format!("translate({:.0}px, {:.0}px) scale({by:.3})", to[0] - from[0] * by, to[1] - from[1] * by);
        if moved != self.moved {
            let _ = self.still.style().set_property("transform", &moved);
            self.moved = moved;
        }
    }

    /// What the planet wears while nothing is on.
    pub fn wears(&self) -> &'static Skin {
        self.wears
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
            // Scrolling can put a skin on before the first tap. Toggle the
            // visible one, including a second tap before the next frame.
            self.wears = if self.wears.id == skin.id { &SKINS[0] } else { skin };
            return app.show.wear(self.wears);
        }
        if let Some(show) = what.strip_prefix("show ") {
            let _ = find("#app").set_attribute("data-show", show);
            for thing in every(".thing") {
                let Ok(Some(button)) = thing.query_selector("button") else { continue };
                let on = button.get_attribute("data-do").as_deref() == Some(what);
                mark(&thing, "data-on", on);
                let _ = button.set_attribute("aria-expanded", if on { "true" } else { "false" });
            }
            return;
        }
        if what == "spook" {
            let on = !app.show.settings.spooky;
            app.show.set_spooky(on);
            self.haunt(on);
            return self.press(app, if on { "wear haunted" } else { "wear bare" });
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
