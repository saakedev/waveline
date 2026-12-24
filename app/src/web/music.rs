//! Choosing something from Spotify: playlists, liked songs and search. It is HTML, because somebody types in it.

use super::js;
use super::spotify::{self, Pick};
use super::store;
use crate::app::{App, Panel};
use crate::sound::Source;
use std::cell::RefCell;
use studio::spotify::{Kind, Page, Problem, Repeat, Shelf, Track};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlDialogElement, HtmlElement, HtmlInputElement};

const HEART: &str =
    "M12 20.300C5.5 15.6 3 12.4 3 8.9 3 6.1 5.1 4 7.7 4c1.7 0 3.3.9 4.3 2.400C13 4.9 14.6 4 16.3 4 18.9 4 21 6.1 21 8.900c0 3.5-2.5 6.7-9 11.400z";
const NOTES: &str = "M4 7h11M4 12h11M4 17h7M19 8v8.500M19 16.500a2 2 0 1 1-4 0 2 2 0 0 1 4 0z";
const ADD: &str = "M12 5.500v13M5.5 12h13";
const BACK: &str = "M14.5 5.5 8 12l6.5 6.5";
const PLAY: &str = "M8 5.200v13.600L19 12z";

/// A list that is being read.
struct List<T> {
    page: Page<T>,
    busy: bool,
    /// Spotify won't show what is in it.
    closed: bool,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self { page: Page { items: vec![], next: None }, busy: false, closed: false }
    }
}

#[derive(Default)]
struct Room {
    shelves: List<Shelf>,
    asked: bool,
    open: Option<(Shelf, List<Track>)>,
    words: String,
    found: Option<(Vec<Track>, Vec<Shelf>)>,
    /// Counts what was typed, so that only the answer to the last of it shows.
    typed: u32,
    /// Something here has to be drawn again.
    stale: bool,
}

thread_local! {
    static ROOM: RefCell<Room> = RefCell::default();
}

fn with<T>(run: impl FnOnce(&mut Room) -> T) -> T {
    ROOM.with_borrow_mut(|room| {
        room.stale = true;
        run(room)
    })
}

pub struct Music {
    panel: Element,
    body: Element,
    login: HtmlDialogElement,
    hearing: HtmlDialogElement,
    shown: bool,
    news: u32,
    warmed: bool,
}

fn find(what: &str) -> Element {
    js::document().query_selector(what).ok().flatten().unwrap_or_else(|| panic!("the page has no {what}"))
}

fn make(kind: &str, class: &str) -> Element {
    let made = js::document().create_element(kind).expect("an element");
    if !class.is_empty() {
        made.set_class_name(class);
    }
    made
}

/// Names come from anywhere, so they are only ever put in as text.
fn words(kind: &str, class: &str, text: &str) -> Element {
    let made = make(kind, class);
    made.set_text_content(Some(text));
    let _ = made.set_attribute("dir", "auto");
    made
}

fn button(class: &str, does: &str, label: &str) -> Element {
    let made = make("button", class);
    let _ = made.set_attribute("type", "button");
    let _ = made.set_attribute("data-do", does);
    if !label.is_empty() {
        let _ = made.set_attribute("aria-label", label);
        let _ = made.set_attribute("title", label);
    }
    made
}

fn icon(path: &str, solid: bool) -> Element {
    let made = make("span", "sign");
    let solid = if solid { " solid" } else { "" };
    made.set_inner_html(&format!("<svg class=\"icon{solid}\" viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"{path}\"/></svg>"));
    made
}

fn put(into: &Element, parts: impl IntoIterator<Item = Element>) {
    for part in parts {
        let _ = into.append_child(&part);
    }
}

fn picture(class: &str, url: &str, instead: &str) -> Element {
    let frame = make("span", class);
    let _ = frame.set_attribute("aria-hidden", "true");
    if url.is_empty() {
        put(&frame, [icon(instead, false)]);
    } else {
        let image = make("img", "");
        for (name, value) in [("alt", ""), ("loading", "lazy"), ("src", url)] {
            let _ = image.set_attribute(name, value);
        }
        put(&frame, [image]);
    }
    frame
}

fn clock(seconds: f64) -> String {
    studio::queue::clock(seconds)
}

fn song(track: &Track, i: usize, now: &str) -> Element {
    let row = make("li", "song");
    let _ = row.toggle_attribute_with_force("data-on", !now.is_empty() && track.uri == now);
    let main = button("song-main", &format!("song {i}"), "");
    let names = make("span", "song-words");
    put(&names, [words("strong", "", &track.title), words("span", "", &track.artist)]);
    put(&main, [picture("song-art", &track.small, NOTES), names, words("span", "song-time", &clock(track.seconds))]);
    let next = button("round", &format!("next {i}"), &format!("Play {} next", track.title));
    put(&next, [icon(ADD, false)]);
    put(&row, [main, next]);
    row
}

fn songs(all: &[Track]) -> Element {
    let now = spotify::now().map(|song| song.id).unwrap_or_default();
    let list = make("ol", "songs");
    put(&list, all.iter().enumerate().map(|(i, track)| song(track, i, &now)));
    list
}

fn shelf(shelf: &Shelf, i: usize) -> Element {
    let made = button("shelf", &format!("shelf {i}"), "");
    let about = match shelf.kind {
        Kind::Saved => "Everything you’ve liked".to_string(),
        Kind::Playlist if shelf.count > 0 => format!("{} songs", shelf.count),
        _ => shelf.by.clone(),
    };
    let instead = if shelf.kind == Kind::Saved { HEART } else { NOTES };
    put(&made, [picture("shelf-art", &shelf.art, instead), words("strong", "", &shelf.title), words("span", "", &about)]);
    made
}

fn shelves(all: &[Shelf]) -> Element {
    let made = make("div", "shelves");
    put(&made, all.iter().enumerate().map(|(i, one)| shelf(one, i)));
    made
}

fn fine(text: &str) -> Element {
    words("p", "fine", text)
}

fn chip(does: &str, text: &str) -> Element {
    let made = button("chip lit", does, "");
    made.set_text_content(Some(text));
    made
}

/// What to do about it.
fn advice(problem: Problem) -> &'static str {
    match problem {
        Problem::Cancelled => "Nothing was connected. Log in again when you are ready.",
        Problem::Mismatch => "That login took too long or began in another tab. Try once more.",
        Problem::NotInvited => "This Spotify account isn’t on the guest list. Whoever runs this Waveline can add it by its email address.",
        Problem::Premium => "Spotify only plays here for Premium accounts.",
        Problem::SignedOut => "Spotify ended this login. It does that every six months. Log in again to carry on.",
        Problem::Quota => "This Spotify app has used up its share for now. Try again later.",
        Problem::Offline => "Spotify could not be reached. Check your connection and try again.",
        Problem::Busy => "Spotify asked Waveline to slow down. It carries on in a moment.",
        Problem::Unsupported => "This browser can’t run Spotify’s player. Use Chrome or Edge on a computer.",
        Problem::Song => "Spotify could not play that one.",
    }
}

fn more(from: u32) {
    with(|room| (room.asked, room.shelves.busy) = (true, true));
    spawn_local(async move {
        let page = spotify::shelves(from).await;
        with(|room| {
            let list = &mut room.shelves;
            (list.busy, list.closed) = (false, page.is_none());
            if let Some(page) = page {
                list.page.items.extend(page.items);
                list.page.next = page.next;
            }
        });
    });
}

fn more_songs(shelf: Shelf, from: u32) {
    with(|room| {
        if from == 0 {
            room.open = Some((shelf.clone(), List::default()));
        }
        if let Some((_, list)) = &mut room.open {
            list.busy = true;
        }
    });
    spawn_local(async move {
        let page = spotify::songs(&shelf, from).await;
        with(|room| {
            // Another one may be open by now.
            let Some((_, list)) = room.open.as_mut().filter(|(open, _)| open.id == shelf.id) else { return };
            (list.busy, list.closed) = (false, page.is_none());
            if let Some(page) = page {
                list.page.items.extend(page.items);
                list.page.next = page.next;
            }
        });
    });
}

/// Waits for a pause in the typing: Spotify counts every question.
fn typed(words: String) {
    let words = words.trim().to_string();
    let mine = with(|room| {
        room.typed += 1;
        room.words.clone_from(&words);
        if words.chars().count() < 2 {
            room.found = None;
        }
        room.open = None;
        room.typed
    });
    if words.chars().count() < 2 {
        return;
    }
    js::after(380, move || {
        if ROOM.with_borrow(|room| room.typed) == mine {
            spawn_local(async move {
                let found = spotify::search(&words).await;
                with(|room| {
                    if room.typed == mine {
                        room.found = Some(found);
                    }
                });
            });
        }
    });
}

impl Music {
    pub fn new() -> Self {
        js::on(&find("#music input"), "input", |event: Event| {
            if let Some(field) = event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok()) {
                typed(field.value());
            }
        });
        if let Some(home) = find("#login input[readonly]").dyn_ref::<HtmlInputElement>() {
            home.set_value(&spotify::home());
        }
        Self {
            panel: find("#music"),
            body: find("#music .list"),
            login: find("#login").unchecked_into(),
            hearing: find("#hearing").unchecked_into(),
            shown: false,
            news: 0,
            warmed: false,
        }
    }

    pub fn asks(&self) -> bool {
        self.login.open() || self.hearing.open()
    }

    /// Whether somebody types in it or goes through it with the keys.
    pub fn has_keys(&self) -> bool {
        self.shown && js::document().active_element().is_some_and(|one| self.panel.contains(Some(&one)))
    }

    /// The way to the music: the list, or the login if there is none yet.
    pub fn open(&self, app: &mut App) {
        if spotify::is_on() {
            app.open(Panel::Music);
        } else {
            self.show_login();
        }
    }

    pub fn show_login(&self) {
        let ready = spotify::ready();
        let _ = self.login.toggle_attribute_with_force("data-ready", ready);
        let _ = find("#login details").toggle_attribute_with_force("open", !ready);
        self.tell();
        if !self.login.open() {
            let _ = self.login.show_modal();
        }
    }

    fn tell(&self) {
        let trouble = spotify::problem().map_or("", advice);
        for place in ["#login .trouble", "#music .trouble"] {
            let place = find(place);
            place.set_text_content(Some(trouble));
            let _ = place.toggle_attribute_with_force("hidden", trouble.is_empty());
        }
    }

    /// Once a picture.
    pub fn show(&mut self, app: &mut App) {
        for words in spotify::says() {
            app.say(words);
        }
        let news = spotify::news();
        let fresh = std::mem::replace(&mut self.news, news) != news;
        if fresh {
            self.tell();
            if app.panel == Panel::Music && !spotify::is_on() {
                app.panel = Panel::None;
                self.show_login();
            }
        }
        let shown = app.panel == Panel::Music;
        if shown != std::mem::replace(&mut self.shown, shown) {
            let _ = self.panel.toggle_attribute_with_force("hidden", !shown);
            if shown {
                with(|_| {});
                if !std::mem::replace(&mut self.warmed, true) {
                    spotify::warm();
                }
                // A keyboard that slides in over the lists would only be in the way.
                if js::window().inner_width().ok().and_then(|wide| wide.as_f64()).is_some_and(|wide| wide > 760.0) {
                    let _ = find("#music input").unchecked_into::<HtmlElement>().focus();
                }
            }
        }
        if shown && !ROOM.with_borrow(|room| room.asked) {
            more(0);
        }
        if shown && (fresh || ROOM.with_borrow_mut(|room| std::mem::take(&mut room.stale))) {
            self.draw(app);
        }
    }

    fn draw(&self, app: &App) {
        // Whoever goes through it with the keys stays where they were.
        let held = js::document().active_element().filter(|one| self.body.contains(Some(one))).and_then(|one| one.get_attribute("data-do"));
        self.body.set_inner_html("");
        ROOM.with_borrow(|room| self.fill(room, app));
        if let Some(does) = held {
            if let Some(one) = self.body.query_selector(&format!("[data-do=\"{does}\"]")).ok().flatten() {
                let _ = one.unchecked_into::<HtmlElement>().focus();
            }
        }
    }

    fn fill(&self, room: &Room, app: &App) {
        let body = &self.body;
        if let Some((shelf, list)) = &room.open {
            let head = make("div", "shelf-head");
            let back = button("round", "shelves", "Back to all music");
            put(&back, [icon(BACK, false)]);
            let names = make("div", "");
            put(&names, [words("h3", "", &shelf.title), words("span", "", &shelf.by)]);
            put(&head, [back, names]);
            if !list.page.items.is_empty() {
                let play = button("play lit", "all", &format!("Play {}", shelf.title));
                put(&play, [icon(PLAY, true)]);
                put(&head, [play]);
            }
            put(body, [head, songs(&list.page.items)]);
            match () {
                () if list.busy => put(body, [fine("Getting the songs")]),
                () if list.closed && !shelf.uri.is_empty() => put(body, [fine("Spotify won’t list these songs here."), chip("all", "Play it anyway")]),
                () if list.closed => put(body, [fine("Spotify won’t list these songs here.")]),
                () if list.page.items.is_empty() => put(body, [fine("There is nothing in here that can be played.")]),
                () if list.page.next.is_some() => put(body, [chip("songs", "Show more")]),
                () => {}
            }
            return;
        }
        if room.words.chars().count() >= 2 {
            match &room.found {
                Some((tracks, lists)) if tracks.is_empty() && lists.is_empty() => {
                    put(body, [fine(&format!("Nothing on Spotify is called “{}”.", room.words))]);
                }
                Some((tracks, lists)) => put(body, [songs(tracks), shelves(lists)]),
                None => put(body, [fine("Looking")]),
            }
            return;
        }
        // What plays on a phone can carry on here.
        if let Some((track, device)) = spotify::elsewhere().filter(|_| !app.is_on()) {
            let away = button("away lit", "move", "");
            let names = make("span", "song-words");
            put(&names, [words("strong", "", &format!("Move “{}” here", track.title)), words("span", "", &format!("Playing on {device}"))]);
            put(&away, [picture("song-art", &track.small, NOTES), names]);
            put(body, [away]);
        }
        let all: Vec<Shelf> = std::iter::once(Shelf::saved()).chain(room.shelves.page.items.iter().cloned()).collect();
        put(body, [shelves(&all)]);
        if room.shelves.busy {
            put(body, [fine("Getting your playlists")]);
        } else if room.shelves.page.next.is_some() {
            put(body, [chip("more", "Show more")]);
        }
        let next = spotify::up_next();
        if !next.is_empty() {
            let row = make("div", "row");
            let (shuffle, repeat) = spotify::follows();
            let toggle = |does: &str, text: &str, on: bool| {
                let made = chip(does, text);
                let _ = made.set_attribute("aria-pressed", if on { "true" } else { "false" });
                made
            };
            put(&row, shuffle.map(|on| toggle("shuffle", "Shuffle", on)));
            put(&row, repeat.map(|how| toggle("repeat", if how == Repeat::One { "Repeat this song" } else { "Repeat" }, how != Repeat::Off)));
            let list = make("ol", "songs");
            put(
                &list,
                next.iter().take(8).map(|track| {
                    let (row, names) = (make("li", "song"), make("span", "song-words"));
                    let main = make("div", "song-main");
                    put(&names, [words("strong", "", &track.title), words("span", "", &track.artist)]);
                    put(&main, [picture("song-art", &track.small, NOTES), names, words("span", "song-time", &clock(track.seconds))]);
                    put(&row, [main]);
                    row
                }),
            );
            put(body, [words("h3", "", "Next on Spotify"), row, list]);
        }
        let out = button("link", "disconnect", "");
        out.set_text_content(Some("Disconnect Spotify"));
        put(body, [out]);
    }

    /// Somebody pressed something. Runs inside that press. Says whether it was meant for this.
    pub fn press(&self, app: &mut App, what: &str) -> bool {
        let (what, i) = what.split_once(' ').map_or((what, 0), |(what, i)| (what, i.parse().unwrap_or(0)));
        match what {
            "spotify" => self.open(app),
            "log-in" => spotify::log_in(),
            "use-app" => {
                let id = find("#login input[name=app]").unchecked_into::<HtmlInputElement>().value();
                if spotify::use_app(&id) {
                    self.show_login();
                } else {
                    let place = find("#login .trouble");
                    place.set_text_content(Some("A Client ID is 32 letters and numbers. It is on the app’s own page."));
                    let _ = place.remove_attribute("hidden");
                }
            }
            "close-login" => self.login.close(),
            "close-hearing" => self.hearing.close(),
            "close-music" => app.panel = Panel::None,
            "hear" => {
                store::write("heard", "yes");
                self.hearing.close();
                app.listen(Source::Here);
            }
            "disconnect" => {
                spotify::log_out();
                app.panel = Panel::None;
                with(|room| *room = Room::default());
            }
            "more" => {
                if let Some(from) = with(|room| room.shelves.page.next) {
                    more(from);
                }
            }
            "songs" => {
                let next = with(|room| room.open.as_ref().and_then(|(shelf, list)| Some((shelf.clone(), list.page.next?))));
                if let Some((shelf, from)) = next {
                    more_songs(shelf, from);
                }
            }
            "shelves" => with(|room| room.open = None),
            "shelf" => {
                let shelf = with(|room| match &room.found {
                    Some((_, lists)) if room.words.chars().count() >= 2 => lists.get(i).cloned(),
                    _ if i == 0 => Some(Shelf::saved()),
                    _ => room.shelves.page.items.get(i - 1).cloned(),
                });
                if let Some(shelf) = shelf {
                    more_songs(shelf, 0);
                }
            }
            "song" | "next" => {
                let track = with(|room| Some(self.listed(room)?.get(i)?.clone()));
                match track {
                    Some(track) if what == "next" => spotify::add(&track),
                    // The one that is on stops and goes on.
                    Some(track) if spotify::now().is_some_and(|song| song.id == track.uri) => spotify::press(&crate::playing::Press::Toggle),
                    Some(track) => self.play(app, with(|room| self.pick(room, i, &track))),
                    None => {}
                }
            }
            "all" => {
                let pick = with(|room| {
                    let (shelf, list) = room.open.as_ref()?;
                    let songs = list.page.items.iter().map(|track| track.uri.clone()).collect();
                    Some(if shelf.uri.is_empty() { Pick::Songs(songs) } else { Pick::Shelf(shelf.uri.clone(), None) })
                });
                if let Some(pick) = pick {
                    self.play(app, pick);
                }
            }
            "shuffle" | "repeat" => {
                let (shuffle, repeat) = spotify::follows();
                let (shuffle, repeat) = (shuffle.unwrap_or(false), repeat.unwrap_or_default());
                spotify::follow(shuffle != (what == "shuffle"), if what == "repeat" { repeat.next() } else { repeat });
            }
            "move" => self.play(app, Pick::Move),
            _ => return false,
        }
        true
    }

    fn listed<'a>(&self, room: &'a Room) -> Option<&'a [Track]> {
        match (&room.open, &room.found) {
            (Some((_, list)), _) => Some(&list.page.items),
            (None, Some((tracks, _))) => Some(tracks),
            _ => None,
        }
    }

    /// The song, and what follows it in the same list. The liked songs have no address, so they are sent one by one.
    fn pick(&self, room: &Room, i: usize, track: &Track) -> Pick {
        match &room.open {
            Some((shelf, _)) if !shelf.uri.is_empty() => Pick::Shelf(shelf.uri.clone(), Some(track.uri.clone())),
            _ => Pick::Songs(self.listed(room).unwrap_or_default().iter().skip(i).map(|track| track.uri.clone()).collect()),
        }
    }

    fn play(&self, app: &mut App, pick: Pick) {
        spotify::wait_with(pick);
        match () {
            () if app.is_on() && app.ear.source() == Some(&Source::Here) => spotify::begin(),
            // The browser is about to ask something that sounds stranger than it is.
            () if store::read("heard").is_none() => drop(self.hearing.show_modal()),
            () => app.listen(Source::Here),
        }
    }
}
