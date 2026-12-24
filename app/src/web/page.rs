//! The parts of the page that are plain HTML: the start, which is there before Waveline has arrived, and what the browser
//! is about to ask.

use super::music::Music;
use super::{js, spotify, store};
use crate::app::{App, Panel};
use crate::sound::{Source, Trouble};
use egui::Color32;
use stage::lights::Stops;
use stage::skins::{Skin, SKINS};
use std::cell::Cell;
use std::rc::Rc;
use studio::queue::Kind;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlDialogElement, HtmlElement, Response};
use web_time::{Duration, Instant};

/// Where the code lives says how many people gave it a star.
const HUB: &str = "https://api.github.com/repos/saakedev/waveline";

/// How long the desk shows one thing before it goes on to the next.
const TURN: Duration = Duration::from_secs(7);
/// The keyboard and the mouse take their colours from this many parts of the sound.
const COLUMNS: usize = 24;

/// The desk that shows what the app does, with what is on the stage in it.
struct Desk {
    place: Element,
    live: HtmlCanvasElement,
    brush: CanvasRenderingContext2d,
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

impl Desk {
    fn new() -> Self {
        let live: HtmlCanvasElement = find("#live").unchecked_into();
        let brush = live.get_context("2d").ok().flatten().expect("a canvas to paint on").unchecked_into();
        let things = every(".thing").into_iter().filter_map(|thing| {
            let does = thing.query_selector("button").ok()??.get_attribute("data-do")?;
            Some((thing, does.strip_prefix("show ")?.to_string()))
        });
        Self { place: find(".desk"), live, brush, things: things.collect(), showing: 0, since: Instant::now(), turns: true, seen: false }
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

    fn paint(&self, stage: &HtmlCanvasElement, stops: &Stops, spectrum: &[f32], level: f64) {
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
            last: find("#start [data-do=play] span"),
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
            back: spotify::start(),
        }
    }

    /// Whether what the pointer or the keys reach is HTML and not something that is drawn.
    pub fn has(&self, target: &Element) -> bool {
        target.closest("#start button, #start a, dialog, #music").ok().flatten().is_some()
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
        }
        // Without it there are the ones Waveline plays by itself.
        if self.brings.get() == Bring::Failed && self.demo.take().is_some() {
            self.last.set_text_content(Some("Play a demo"));
            app.play_demo();
        }
        // Songs from an earlier visit are still in the queue.
        let song = app.songs.queue.current().filter(|track| matches!(track.kind, Kind::File(_))).map(|track| track.title.clone());
        if self.song != song {
            self.last.set_text_content(Some(&song.as_ref().map_or("Play a demo".into(), |title| format!("Play “{title}”"))));
            self.song = song;
        }
        if shown && self.now != now {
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

    /// The desk shows what the stage does. Once a picture.
    pub fn paint(&self, app: &App, stage: &HtmlCanvasElement) {
        if self.shown == Some(true) && self.desk.seen {
            self.desk.paint(stage, &app.stops, &app.frame.spectrum, app.frame.level);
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
        match what {
            "top" => self.start.set_scroll_top(0),
            "tab" => app.listen(Source::Tab),
            "choose" => {
                store::write("guided", "yes");
                app.listen(Source::Tab);
            }
            "computer" => app.listen(Source::Everything),
            "files" => app.choose(false),
            "microphone" => app.listen(Source::Microphone),
            "play" if self.song.is_some() => app.play_songs(),
            "play" => match &self.demo {
                Some(place) if self.brings.get() == Bring::No => {
                    self.brings.set(Bring::Now);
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
