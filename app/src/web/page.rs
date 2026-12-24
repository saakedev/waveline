//! The parts of the page that are plain HTML: the start, which is there before Waveline has arrived, and what the browser
//! is about to ask.

use super::music::Music;
use super::{js, spotify, store};
use crate::app::{App, Panel};
use crate::sound::{Source, Trouble};
use egui::Color32;
use studio::queue::Kind;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlDialogElement};

pub struct Page {
    start: Element,
    guide: HtmlDialogElement,
    last: Element,
    /// How it looked last, so that only what is new is written.
    shown: Option<bool>,
    behind: Option<bool>,
    song: Option<String>,
    now: Color32,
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

impl Page {
    pub fn new() -> Self {
        Self {
            start: find("#start"),
            guide: find("#guide").unchecked_into(),
            last: find("#start [data-do=play] strong"),
            shown: None,
            behind: None,
            song: None,
            now: Color32::TRANSPARENT,
            music: Music::new(),
            back: spotify::start(),
        }
    }

    /// Whether what the pointer or the keys reach is HTML and not something that is drawn.
    pub fn has(&self, target: &Element) -> bool {
        target.closest("#start button, #start a, dialog, #music").ok().flatten().is_some()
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
        }
        // What is drawn lies over it, so nothing under that may be pressed.
        let behind = app.panel != Panel::None || app.ask.is_some() || app.dropping;
        if self.behind.replace(behind) != Some(behind) {
            mark(&self.start, "data-behind", behind);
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

    fn trouble(&self, app: &mut App, source: &Source, why: Trouble) {
        if *source == Source::Microphone {
            return app.say(match why {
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
    pub fn press(&self, app: &mut App, what: &str) {
        if self.music.press(app, what) {
            return;
        }
        match what {
            "tab" => app.listen(Source::Tab),
            "choose" => {
                store::write("guided", "yes");
                app.listen(Source::Tab);
            }
            "computer" => app.listen(Source::Everything),
            "files" => app.choose(false),
            "microphone" => app.listen(Source::Microphone),
            "play" if self.song.is_some() => app.play_songs(),
            "play" => app.play_demo(),
            "close" => self.guide.close(),
            _ => {}
        }
    }
}
