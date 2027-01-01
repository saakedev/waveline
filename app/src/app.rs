//! Everything there is to know while Waveline is open, apart from how it looks.

use crate::here::choose::choose;
use crate::here::crew::Place;
use crate::here::desk::Desk;
use crate::here::ear::{unasked, Ear, Players, ASKS};
use crate::here::store::Store;
use crate::here::told::Told;
use crate::playing::{Cover, Just, Press, Song};
use crate::songs::Songs;
use crate::sound::{Device, Player, Source, State, Trouble, RATE};
use crate::{COMPUTER, MAC};
use stage::camera::Camera;
use stage::lights::Stops;
use stage::skins::Skin;
use stage::song::{Drums, Touch};
use stage::{Engine, Frame};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, PoisonError};
use studio::feel::Feeler;
use studio::show::Show;
use studio::tail::{Tail, LONGEST};
use web_time::{Duration, Instant};

/// What the computer calls Spotify.
pub const SPOTIFY: &str = if cfg!(target_os = "macos") {
    "Spotify"
} else if cfg!(target_os = "linux") {
    "spotify"
} else {
    "spotify.exe"
};
/// Where the code lives, and where a star is given.
pub const HUB: &str = "https://github.com/saakedev/waveline";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    None,
    /// The scenes and skins.
    Look,
    /// Light, trails and textures one by one.
    Mix,
    /// What is listened to.
    Hear,
    Queue,
    Settings,
    Keys,
    /// Choosing something from Spotify, which only the page can play itself.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Music,
}

/// Where the start looks at the planet from, and whether drums that nobody hears run over it there.
#[derive(Clone, Copy, Default)]
pub struct Look {
    pub from: [f64; 3],
    pub drums: bool,
    /// Where every picture has to be asked for, the camera is there without a flight.
    pub at_once: bool,
}

/// A question that has to be answered before anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Before the picture goes to another screen.
    Wall,
    /// Before a dark room is filled with this for the first time: TV mode, or a trip of so many minutes.
    Dark(Option<u32>),
    /// Before it moves behind the icons of the desktop.
    Backdrop,
    /// Before it takes the screen by itself, after so many minutes without anybody.
    Away(u32),
    Strobe,
}

pub struct Note {
    pub text: String,
    pub until: Instant,
    pub offer: Option<Offer>,
}

/// What can be done about a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Put the last song that was taken out back.
    Undo,
    /// Open the folder a file is in.
    Show(PathBuf),
    /// Opens the page that says what is new in this version.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    News,
    /// Close, and come back as the newer Waveline. A page is always the newest there is.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Renew,
    /// Open the settings of the computer, at the place where it says what Waveline may do. Only a Mac has that.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Allow(&'static str),
}

/// A video of the picture that is being made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clipping {
    /// So many seconds are still to come.
    Left(f64),
    Saving,
}

/// What is on, and what can be done about it from here.
pub struct On {
    pub title: String,
    pub detail: String,
    pub cover: Option<Arc<Cover>>,
    /// Only for something that has a name.
    pub song: Option<Song>,
}

/// Called with the window, for what only the window can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    FullScreen(bool),
    ToggleFullScreen,
    /// Another window with only the picture, for a TV.
    Wall(bool),
    /// Starts a video of the picture, or ends it early.
    Clip,
    /// What Spotify has, on the page.
    Music,
    /// Back to the start, from the name at the top.
    Home,
    /// Turns the window into a small one that stays on top, or back.
    Small,
    /// Saves what has just been on.
    Before,
    /// Opens when somebody signs in, or not any more.
    Starts(bool),
    /// Ends, and lets the newer one take over.
    Renew,
    Close,
    /// The top of the window was pressed twice, where the system decides what that does.
    Bar,
}

/// What Waveline can do beyond its window on the kind of computer it runs on. What it can't do there is not shown at
/// all, and no key asks for it.
pub struct Can {
    /// Open when somebody signs in.
    pub starts: bool,
    /// Go on when its window is closed.
    pub stays: bool,
    /// Move behind the icons of the desktop.
    pub backdrop: bool,
    /// Take the screen when nobody is there.
    pub away: bool,
    /// Become a small player that stays on top.
    pub small: bool,
    /// Save a video of the picture, and with that the last thirty seconds.
    pub clip: bool,
    /// Light up keyboards and mice.
    pub lamps: bool,
}

/// What an installed Waveline does beyond its window, as far as the controls show it. The window keeps it up to date.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home {
    /// The window is the small player.
    pub small: bool,
    /// Whether the shortcuts from anywhere work: the one for the window, and the one for the last thirty seconds.
    pub keys: [bool; 2],
    /// Seconds of what has just been on that can still be saved.
    pub kept: Option<f64>,
    /// The keyboards, mice and strips that glow along.
    pub lamps: Vec<String>,
    /// It opens when somebody signs in.
    pub starts: bool,
    /// It is installed, so it can put a newer one in its place.
    pub updates: bool,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub check_now: bool,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub update_status: String,
    /// The version of a newer Waveline that is ready to move in.
    pub newer: Option<String>,
    /// How much of the top of the window, from the left, the buttons of the system take up. Only a Mac has those.
    pub lights: f32,
}

pub struct App {
    pub show: Show,
    pub ear: Ear,
    pub songs: Songs,
    /// What is on is one of `songs`, not something that is listened to.
    own: bool,
    /// Seconds until the song breaks open, for the stage.
    ahead: Rc<Cell<f64>>,
    rate: f64,
    chosen: (Sender<Vec<Place>>, Receiver<Vec<Place>>),
    /// Whether the songs that are being chosen are played at once.
    plays: bool,
    /// Files are held over the window.
    pub dropping: bool,
    /// How loud it was before it was silenced.
    loud: f64,
    desk: Desk,
    /// What Windows shows of the songs here. The window makes it.
    pub told: Option<Told>,
    store: Store,
    live: Rc<Cell<bool>>,
    /// Nothing is on and somebody looks at the start: the stage moves to a song nobody hears.
    pub ghost: Rc<Cell<bool>>,
    /// Where it is looked at from meanwhile. Once music is on, it hangs where it always did.
    pub look: Rc<Cell<Look>>,
    /// Whoever plays the planet by hand meanwhile.
    pub touch: Rc<RefCell<Touch>>,
    hearing: Rc<RefCell<Feeler>>,
    /// The last picture's music and colours, for whatever moves with it.
    pub frame: Frame,
    pub stops: Stops,
    pub panel: Panel,
    pub ask: Option<Ask>,
    pub note: Option<Note>,
    /// The scene or skin that was picked in TV mode, and when.
    pub named: Option<(String, Instant)>,
    /// The scene that was chosen and is not on yet, and since when.
    coming: Option<(&'static str, Instant)>,
    holds: bool,
    pub wishes: Vec<Wish>,
    pub clip: Option<Clipping>,
    pub home: Home,
    /// How long it has been silent, in seconds.
    pub silent: f64,
    /// Why something could not be listened to, until somebody has been told.
    pub trouble: Option<(Source, Trouble)>,
    players: Players,
    song: Option<Song>,
    just: Just,
    pub recent: Vec<Song>,
    cover: String,
    /// The song whose name is up in large letters, and since when.
    pub title: Option<(Song, Instant)>,
    titled: String,
}

impl App {
    /// `given` are songs somebody opened Waveline with.
    pub fn new(store: Store, given: Vec<Place>) -> Self {
        let show = Show::new(store.settings(), Box::new(chance(seed())));
        let ear = Ear::new();
        let songs = Songs::new(ear.share(), store.paper("queue.json"), Box::new(chance(seed())));
        let mut app = Self {
            show,
            songs,
            own: false,
            ahead: Rc::new(Cell::new(f64::INFINITY)),
            rate: f64::from(RATE),
            chosen: channel(),
            told: None,
            plays: false,
            dropping: false,
            loud: 0.7,
            ear,
            desk: Desk::new(),
            store,
            live: Rc::default(),
            ghost: Rc::default(),
            look: Rc::default(),
            touch: Rc::default(),
            hearing: Rc::new(RefCell::new(Feeler::new(f64::from(RATE)))),
            frame: Frame::default(),
            stops: [[1.0; 3]; 5],
            panel: Panel::None,
            ask: None,
            note: None,
            named: None,
            coming: None,
            holds: false,
            wishes: vec![],
            clip: None,
            home: Home::default(),
            silent: 0.0,
            trouble: None,
            players: Players::default(),
            song: None,
            just: Just::default(),
            recent: vec![],
            cover: String::new(),
            title: None,
            titled: String::new(),
        };
        // Those come before anything it did last time.
        if !given.is_empty() {
            app.songs.add(given, true);
            return app;
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if std::env::var("WAVELINE_RESUME").is_ok_and(|handoff| app.songs.resume(&handoff)) {
            app.turn_to_songs();
            return app;
        }
        // Somebody who opened it to see the music has already said so once.
        // Where somebody is asked first, that must not happen out of nowhere.
        if let Some(source) = Source::from_kept(&app.show.settings.hears).filter(|source| !ASKS && unasked(source)) {
            app.listen(source);
        }
        app
    }

    /// What the stage asks before every picture: what is heard, and whether anything is.
    pub fn reader(&self) -> impl FnMut(&mut Frame, f64) -> bool + 'static {
        let (live, hearing, sound, ahead) = (self.live.clone(), self.hearing.clone(), self.ear.share(), self.ahead.clone());
        let mut tail = Tail::new(LONGEST * 4);
        let (ghost, touch, mut greeting) = (self.ghost.clone(), self.touch.clone(), stage::song::greeting());
        let (look, mut camera, mut drums) = (self.look.clone(), Camera::default(), Drums::default());
        move |frame, now| {
            let look = if live.get() || !ghost.get() { Look { at_once: look.get().at_once, ..Look::default() } } else { look.get() };
            frame.view = camera.fly(look.from, now, look.at_once);
            if live.get() {
                tail.catch_up(&sound.lock().unwrap_or_else(PoisonError::into_inner));
                hearing.borrow_mut().read(&tail, frame, now);
            }
            frame.ahead = ahead.get();
            if live.get() || !ghost.get() {
                return live.get();
            }
            let greets = greeting(frame, now);
            drums.lay(frame, now, look.drums);
            touch.borrow_mut().lay(frame, now);
            greets
        }
    }

    pub fn tempo(&self) -> Option<f64> {
        // Whoever wrote the song knows better than anybody who listens to it.
        let known = self.songs.shape().filter(|_| self.own).and_then(|shape| shape.tempo);
        known.or_else(|| self.hearing.borrow().tempo())
    }

    /// Before any music there is the planet, moving as if there were some. Whoever is choosing a scene sees that one instead.
    pub fn start_front(&mut self, starts: bool, skin: Option<&'static Skin>) {
        let starts = starts && !self.is_on() && !self.show.dark;
        self.ghost.set(starts);
        self.show.front = (starts && !matches!(self.panel, Panel::Look | Panel::Mix | Panel::Settings)).then(|| skin.unwrap_or_else(|| self.show.lead()));
    }

    pub fn is_on(&self) -> bool {
        self.live.get()
    }

    /// Whether one of the songs here is on.
    pub fn is_own(&self) -> bool {
        self.own && self.live.get()
    }

    /// One of the songs here is what is on from now on.
    pub fn turn_to_songs(&mut self) {
        if !self.is_own() {
            self.ear.stop();
            self.hearing.borrow_mut().forget();
            self.show.settings.hears.clear();
            (self.own, self.song, self.silent) = (true, None, 0.0);
            self.live.set(true);
        }
    }

    pub fn play_demo(&mut self) {
        self.turn_to_songs();
        self.songs.play_demo(studio::demo::DEMOS[0].id);
    }

    /// Plays a song of the queue, or stops and goes on with it when it is the one that is on.
    pub fn pick(&mut self, id: u64) {
        if self.is_own() && self.songs.queue.current().is_some_and(|track| track.id == id) {
            return self.songs.toggle();
        }
        self.turn_to_songs();
        self.songs.pick(id);
    }

    pub fn play_songs(&mut self) {
        self.turn_to_songs();
        self.songs.play();
    }

    /// Asks for files, or for a folder. They are played at once when nothing else is on.
    pub fn choose(&mut self, folder: bool) {
        self.plays = !self.is_on();
        choose(folder, &self.chosen.0);
    }

    /// The same, and what is on makes room for it.
    pub fn choose_instead(&mut self) {
        self.choose(false);
        self.plays = true;
    }

    /// A song is on its way and is to be played when it is here.
    #[cfg(target_arch = "wasm32")]
    pub fn await_song(&mut self) -> std::sync::mpsc::Sender<Vec<Place>> {
        self.plays = true;
        self.chosen.0.clone()
    }

    /// Files or folders were let go over the window.
    pub fn dropped(&mut self, places: Vec<Place>) {
        self.songs.add(places, self.panel != Panel::Queue || (self.is_on() && !self.is_own()));
    }

    pub fn loud(&mut self, volume: f64) {
        self.show.settings.volume = volume.clamp(0.0, 1.0);
    }

    pub fn silence(&mut self) {
        let volume = self.show.settings.volume;
        if volume > 0.0 {
            self.loud = volume;
            self.loud(0.0);
        } else {
            self.loud(self.loud);
        }
    }

    pub fn listen(&mut self, source: Source) {
        if !ASKS {
            self.turn_to(&source);
        }
        self.ear.listen(source);
    }

    /// What is listened to is what is on from now on.
    fn turn_to(&mut self, source: &Source) {
        self.songs.pause();
        self.own = false;
        self.hearing.borrow_mut().forget();
        self.desk.press(Press::Only(if let Source::App(program) = source { Some(program.clone()) } else { None }));
        self.show.settings.hears = source.kept();
        self.live.set(true);
        self.silent = 0.0;
        self.song = None;
        (self.title, self.show.cover) = (None, None);
        (self.titled, self.cover) = (String::new(), String::new());
    }

    /// Back to the start.
    pub fn leave(&mut self) {
        self.songs.pause();
        self.own = false;
        self.ear.stop();
        self.live.set(false);
        self.show.settings.hears.clear();
        self.song = None;
        self.title = None;
        self.go_light();
    }

    pub fn open(&mut self, panel: Panel) {
        self.panel = if self.panel == panel { Panel::None } else { panel };
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.note = Some(Note { text: text.into(), until: Instant::now() + Duration::from_secs(5), offer: None });
    }

    /// In TV mode nothing else says what a button on the remote has picked.
    pub fn name_it(&mut self, name: &str) {
        if self.show.dark {
            self.named = Some((name.into(), Instant::now()));
        }
    }

    /// Starts a video of what is on, or ends it early.
    pub fn toggle_clip(&mut self) {
        match self.clip {
            Some(Clipping::Saving) => {}
            None if !self.is_on() => self.say("Play something first. Then a clip can be saved of it."),
            _ => self.wishes.push(Wish::Clip),
        }
    }

    /// What a clip of what is on now is called after.
    pub fn clip_title(&self) -> String {
        self.on().and_then(|on| on.song).filter(|_| self.is_own()).map_or_else(|| "live".to_string(), |song| song.title)
    }

    /// Saves what has just been on, or begins to keep it when nobody asked for that yet.
    pub fn save_before(&mut self) {
        if self.show.settings.own.before {
            self.wishes.push(Wish::Before);
        } else {
            self.show.settings.own.before = true;
            self.say("From now on Waveline remembers the last 30 seconds. Press B whenever something was worth keeping.");
        }
    }

    pub fn clipped(&mut self, done: Result<Option<PathBuf>, String>, silent: bool) {
        match done {
            Ok(file) => {
                let text = if silent { "Clip saved without sound, because music from elsewhere is not yours to copy." } else { "Clip saved in your videos." };
                self.note = Some(Note { text: text.into(), until: Instant::now() + Duration::from_secs(9), offer: file.map(Offer::Show) });
            }
            Err(why) => {
                eprintln!("the clip could not be saved: {why}");
                self.say("The clip could not be saved. Try again.");
            }
        }
    }

    /// Takes a song out of the queue, and offers it back.
    pub fn remove(&mut self, id: u64) {
        let Some(title) = self.songs.queue.find(id).map(|track| track.title.clone()) else { return };
        self.songs.remove(id);
        self.note = Some(Note { text: format!("Removed {title}."), until: Instant::now() + Duration::from_secs(6), offer: Some(Offer::Undo) });
    }

    /// Stands still with this on, for its picture. Nothing is heard and nobody's own apps are looked at.
    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    pub fn pose(&mut self, source: Source, song: Option<Song>, players: Vec<Player>, devices: Vec<Device>) {
        self.ear.pretend(source);
        self.players.pretend(players, devices);
        self.song = song;
        self.live.set(true);
    }

    /// The apps that have a sound open.
    pub fn players(&mut self) -> Vec<Player> {
        self.players.look()
    }

    /// What is plugged in and can be listened to.
    pub fn devices(&self) -> Vec<Device> {
        self.players.devices()
    }

    /// What an app is called, by the name of its program.
    pub fn called(&self, program: &str) -> String {
        let known = self.players.known().into_iter().find(|player| player.program == program);
        known.map(|player| player.name).unwrap_or_else(|| {
            let mut letters = program.trim_end_matches(".exe").chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        })
    }

    /// The song of another app, if it is the one to show.
    fn shown_from_app(&self) -> Option<&Song> {
        self.song.as_ref().filter(|song| song.shown_from_app(self.silent) || self.just.paused(song))
    }

    pub fn on(&self) -> Option<On> {
        if self.is_own() {
            let song = self.song.clone()?;
            let detail = if song.artist.is_empty() { "Unknown artist".to_string() } else { song.artist.clone() };
            let detail = match () {
                () if self.songs.opening() => "Opening".into(),
                () if self.songs.mute() => "Connect speakers or headphones to hear it".into(),
                () => detail,
            };
            return Some(On { title: song.title.clone(), detail, cover: song.cover.clone(), song: Some(song) });
        }
        let source = self.ear.source().filter(|_| self.live.get())?;
        if let Some(song) = self.shown_from_app().cloned() {
            let detail = if song.artist.is_empty() { "Unknown artist".to_string() } else { song.artist.clone() };
            return Some(On { title: song.title.clone(), detail, cover: song.cover.clone(), song: Some(song) });
        }
        let (title, there) = match source {
            Source::Everything | Source::Mix => (format!("Listening to this {COMPUTER}"), "anywhere".to_string()),
            Source::App(program) => (format!("Listening to {}", self.called(program)), "there".to_string()),
            Source::Tab => ("Listening to a tab".to_string(), "there".to_string()),
            Source::Here => ("Spotify".to_string(), String::new()),
            Source::Microphone => ("Listening to the microphone".to_string(), String::new()),
            Source::Device(device) => (format!("Listening to {}", device.parts().0), "there".to_string()),
        };
        let waits = self.ear.state() == State::Waiting;
        let detail = match source {
            _ if self.ear.state() == State::Asked && MAC => "If your Mac asks, let Waveline listen and it lights up.".to_string(),
            _ if self.ear.state() == State::Asked => "One moment.".to_string(),
            Source::App(program) if waits => format!("{} isn’t open yet. Open it, press play and it lights up.", self.called(program)),
            Source::Microphone if waits => "No microphone was found. Connect one and it carries on.".to_string(),
            Source::Device(device) if waits => format!("{} isn’t plugged in. Connect it and it carries on.", device.parts().0),
            Source::Everything | Source::Mix if waits => "No speakers or headphones were found. Connect some and it carries on.".to_string(),
            Source::Microphone if self.silent > 3.0 => "It’s quiet in here.".to_string(),
            Source::Device(_) if self.silent > 3.0 && source.comes_in() => "Nothing comes in yet. Play something into it and it lights up.".to_string(),
            Source::Here if self.silent > 3.0 => "Choose something to play.".to_string(),
            _ if self.silent > 3.0 => format!("Nothing is playing yet. Press play {there} and it lights up."),
            _ => "Live".to_string(),
        };
        Some(On { title, detail, cover: None, song: None })
    }

    pub fn press(&mut self, what: Press) {
        if !self.is_own() {
            #[cfg(target_arch = "wasm32")]
            return self.desk.press(what);
            #[cfg(not(target_arch = "wasm32"))]
            {
                if let Some(song) = self.on().and_then(|on| on.song) {
                    let allowed = match what {
                        Press::Raise => song.raise.is_some(),
                        Press::Next => song.next,
                        Press::Previous => song.previous,
                        Press::Seek(_) => song.seeks,
                        Press::Toggle | Press::Play(_) => song.toggles,
                        Press::Only(_) => false,
                    };
                    if allowed {
                        self.desk.press_for(what, &song.id);
                    }
                }
                return;
            }
        }
        match what {
            Press::Toggle => self.songs.toggle(),
            Press::Play(true) => self.songs.play(),
            Press::Play(false) => self.songs.pause(),
            Press::Next => self.songs.next(),
            Press::Previous => self.songs.previous(),
            Press::Seek(to) => self.songs.seek(to),
            Press::Raise | Press::Only(_) => {}
        }
    }

    pub fn go_dark(&mut self, trip: Option<u32>) {
        if !self.show.settings.warned {
            self.ask = Some(Ask::Dark(trip));
            return;
        }
        self.panel = Panel::None;
        self.note = None;
        match trip {
            Some(minutes) => self.show.start_trip(minutes),
            None => self.show.set_dark(true),
        }
        self.wishes.push(Wish::FullScreen(true));
    }

    /// The picture on another screen, or not any more.
    pub fn toggle_wall(&mut self) {
        if !self.show.wall && !self.show.settings.warned {
            self.ask = Some(Ask::Wall);
            return;
        }
        self.wishes.push(Wish::Wall(!self.show.wall));
    }

    /// The picture behind the icons of the desktop, or not any more.
    pub fn toggle_backdrop(&mut self) {
        if !self.show.settings.own.backdrop && !self.show.settings.warned {
            self.ask = Some(Ask::Backdrop);
            return;
        }
        self.show.settings.own.backdrop = !self.show.settings.own.backdrop;
    }

    /// After how many minutes without anybody music gets the whole screen.
    pub fn set_away(&mut self, after: Option<u32>) {
        match after {
            Some(minutes) if !self.show.settings.warned => self.ask = Some(Ask::Away(minutes)),
            _ => self.show.settings.own.away = after,
        }
    }

    pub fn go_light(&mut self) {
        if self.show.dark {
            self.show.set_dark(false);
            self.wishes.push(Wish::FullScreen(false));
        }
    }

    /// Once a picture, after the stage has listened and drawn.
    pub fn update(&mut self, engine: &mut Engine) {
        self.tend();
        self.frame.clone_from(engine.frame());
        self.stops = engine.stops();
        self.silent = if self.live.get() && self.frame.level < 0.004 { self.silent + self.frame.dt } else { 0.0 };
        self.song =
            if self.is_own() { self.songs.song() } else { self.desk.now().filter(|_| self.live.get() && !self.ear.source().is_some_and(Source::comes_in)) };
        self.just.follow(self.song.as_ref(), self.silent, Instant::now());
        #[cfg(not(target_arch = "wasm32"))]
        if self.ear.follow_song(self.song.as_ref(), &mut self.players) {
            self.hearing.borrow_mut().forget();
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        crate::native::desk::showing(self.shown_from_app().filter(|_| self.ear.source().is_some()).map(|song| song.id.as_str()));
        let now = self.song.clone().filter(|song| song.playing);
        if let Some(song) = now.as_ref().filter(|s| !s.own) {
            // Keep the current track and the previous thirty, only until the app closes.
            if let Some(last) = self.recent.first_mut().filter(|last| last.id == song.id) {
                if last.cover.is_none() {
                    last.cover.clone_from(&song.cover);
                }
            } else {
                self.recent.insert(0, song.clone());
                self.recent.truncate(31);
            }
        }
        if let Some(song) = &self.song {
            // The cover can come a moment after the name.
            let worn = format!("{}{}", song.id, song.cover.is_some());
            if worn != self.cover {
                self.cover = worn;
                self.show.cover = song.cover.as_ref().and_then(|cover| cover.light.clone());
            }
        }
        if let Some(song) = now.as_ref().filter(|song| song.id != self.titled) {
            self.titled.clone_from(&song.id);
            self.title = Some((song.clone(), Instant::now()));
        }
        if self.note.as_ref().is_some_and(|note| note.until < Instant::now()) {
            self.note = None;
        }
        self.show.update(engine, now.as_ref().map(|song| song.id.as_str()));
        self.wait();
        self.store.keep(&self.show.settings, false);
    }

    /// A scene that takes its time says so, for as long as it does. Nobody has to wonder whether a key was heard.
    fn wait(&mut self) {
        let Some(scene) = self.show.coming() else { return self.coming = None };
        let since = self.coming.filter(|(id, _)| *id == scene.id).map(|(_, since)| since).unwrap_or_else(|| {
            self.holds = false;
            Instant::now()
        });
        self.coming = Some((scene.id, since));
        let late = since.elapsed() > Duration::from_millis(700);
        if late && self.show.settings.held {
            // It can't come before the picture moves again. Said once, so that the picture is not covered for as long.
            if !std::mem::replace(&mut self.holds, true) {
                self.say(format!("The picture is frozen. Press H and {} comes on.", scene.name));
            }
            return;
        }
        let said = format!("{} is getting ready.", scene.name);
        let free = self.note.as_ref().is_none_or(|note| note.offer.is_none() && note.text.ends_with("is getting ready."));
        if late && free {
            self.note = Some(Note { text: said, until: Instant::now() + Duration::from_millis(600), offer: None });
        }
    }

    /// What goes on whether or not anybody sees the window.
    pub fn tend(&mut self) {
        if let Ok(places) = self.chosen.1.try_recv() {
            if !places.is_empty() {
                self.songs.add(places, self.plays);
            }
        }
        self.songs.volume(self.show.settings.volume);
        self.ear.volume(self.show.settings.volume);
        match self.ear.answer() {
            Some(Ok(source)) => self.turn_to(&source),
            Some(Err((source, why))) => {
                // Where it began before anybody was asked, it is over as well.
                if why == Trouble::Ended || !ASKS {
                    self.leave();
                }
                self.trouble = Some((source, why));
            }
            None => {}
        }
        let (said, began) = self.songs.update();
        if began {
            self.turn_to_songs();
        }
        if let Some(words) = said.into_iter().last() {
            self.say(words);
        }
        if self.is_own() && self.songs.queue.current().is_none() {
            self.leave();
        }
        for press in self.told.as_ref().map(Told::pressed).unwrap_or_default() {
            self.press(press);
        }
        let song = if self.is_own() { self.songs.song() } else { None };
        if let Some(told) = &mut self.told {
            told.tell(song.as_ref());
            #[cfg(target_os = "linux")]
            told.volume(self.show.settings.volume);
        }
        let rate = self.songs.rate().filter(|_| self.is_own()).unwrap_or_else(|| self.ear.rate());
        if rate != self.rate {
            self.rate = rate;
            *self.hearing.borrow_mut() = Feeler::new(rate);
        }
        let playing = self.is_own() && self.songs.playing();
        let shape = self.songs.shape().filter(|_| playing);
        self.ahead.set(shape.map_or(f64::INFINITY, |shape| shape.ahead(self.songs.position())));
    }

    /// Writes down what has not been written down yet.
    pub fn close_book(&mut self) {
        self.songs.keep(true);
        self.store.keep(&self.show.settings, true);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn close(&mut self) {
        self.close_book();
        self.ear.stop();
    }
}

fn seed() -> u64 {
    let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64);
    now | 1
}

/// Good enough to pick a scene with.
pub fn chance(mut state: u64) -> impl FnMut() -> f64 {
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chance_is_spread_out() {
        let mut chance = chance(12345);
        let all: Vec<f64> = (0..10_000).map(|_| chance()).collect();
        assert!(all.iter().all(|value| (0.0..1.0).contains(value)));
        assert!((all.iter().sum::<f64>() / 10_000.0 - 0.5).abs() < 0.02);
    }

    /// The song the big button plays or pauses, and whether it is playing. Nothing when it stops listening.
    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    fn button(app: &mut App, song: Option<Song>, silent: f64, now: Instant) -> Option<(String, bool)> {
        (app.song, app.silent) = (song, silent);
        app.just.follow(app.song.as_ref(), silent, now);
        app.on().unwrap().song.filter(|song| song.toggles).map(|song| (song.title, song.playing))
    }

    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    fn listening() -> (App, Instant) {
        let mut app = App::new(crate::native::store::Store::temporary(), vec![]);
        app.pose(Source::Everything, None, vec![], vec![]);
        (app, Instant::now())
    }

    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    fn paused(words: &str) -> Option<Song> {
        Song::made_up(words).map(|song| Song { playing: false, ..song })
    }

    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    #[test]
    fn a_song_that_was_just_paused_can_be_played_again_at_once() {
        let (mut app, start) = listening();
        let at = |seconds| start + Duration::from_secs_f64(seconds);
        assert_eq!(button(&mut app, Song::made_up("One/Ann/200"), 0.0, at(0.0)), Some(("One".into(), true)));
        // The last of the sound dies away, then it is quiet, and a slow computer counts the quiet too slowly.
        for (seconds, silent) in [(0.1, 0.0), (1.0, 0.1), (2.0, 0.3), (3.5, 0.6), (8.0, 1.4), (9.0, 1.6), (60.0, 50.0)] {
            assert_eq!(button(&mut app, paused("One/Ann/200"), silent, at(seconds)), Some(("One".into(), false)), "after {seconds} s");
        }
    }

    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    #[test]
    fn a_paused_song_leaves_when_something_else_is_heard() {
        let (mut app, start) = listening();
        let at = |seconds| start + Duration::from_secs_f64(seconds);
        button(&mut app, Song::made_up("One/Ann/200"), 0.0, at(0.0));
        assert!(button(&mut app, paused("One/Ann/200"), 0.0, at(2.9)).is_some());
        assert_eq!(button(&mut app, paused("One/Ann/200"), 0.0, at(3.1)), None);
        // And a short gap in what is heard does not bring it back.
        assert_eq!(button(&mut app, paused("One/Ann/200"), 0.5, at(4.0)), None);
        assert!(button(&mut app, paused("One/Ann/200"), 1.6, at(6.0)).is_some());
    }

    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    #[test]
    fn with_no_song_there_the_button_stops_listening() {
        let (mut app, start) = listening();
        assert_eq!(button(&mut app, None, 0.0, start), None);
        // One that was paused before Waveline listened, while something else is heard.
        assert_eq!(button(&mut app, paused("One/Ann/200"), 0.0, start), None);
        // The player is closed right after the pause.
        button(&mut app, Song::made_up("One/Ann/200"), 0.0, start);
        assert!(button(&mut app, paused("One/Ann/200"), 0.0, start).is_some());
        assert_eq!(button(&mut app, None, 0.0, start), None);
    }

    #[cfg(all(feature = "rehearsal", not(target_arch = "wasm32")))]
    #[test]
    fn a_song_that_starts_takes_over_from_the_one_just_paused() {
        let (mut app, start) = listening();
        button(&mut app, Song::made_up("One/Ann/200"), 0.0, start);
        assert!(button(&mut app, paused("One/Ann/200"), 0.0, start).is_some());
        assert_eq!(button(&mut app, Song::made_up("Two/Ben/200"), 0.0, start), Some(("Two".into(), true)));
        // The first one is no longer the one that was just paused.
        assert_eq!(button(&mut app, paused("One/Ann/200"), 0.0, start), None);
    }
}
