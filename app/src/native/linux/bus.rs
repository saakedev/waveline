//! What a Linux desktop and Waveline tell each other over its bus: the song that plays here, for the panel, the lock
//! screen and the keys for music; that the screen must stay on; and what a second Waveline was opened with.

use crate::native::clock::Call;
use crate::playing::{Cover, Press, Song, COVER};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use zbus::blocking::{connection::Builder, Connection};
use zbus::fdo::RequestNameFlags;
use zbus::zvariant::{ObjectPath, Value};
use zbus::{block_on, interface};

/// A test must never talk to the Waveline somebody uses, so it goes by another name.
const NAME: &str = if cfg!(feature = "rehearsal") { "dev.saake.WavelineRehearsal" } else { WINDOW };
/// The name of the file in the applications menu. By it the desktop finds the icon, and knows whose window this is.
pub const WINDOW: &str = if crate::native::TRIAL { "dev.saake.WavelineTest" } else { "dev.saake.Waveline" };
const DOOR: &str = "/dev/saake/Waveline";
const PLAYER: &str = "/org/mpris/MediaPlayer2";
const PLAYER_NAME: &str = "org.mpris.MediaPlayer2.waveline";
/// Whoever does not answer in this time is not waited for.
const PATIENCE: Duration = Duration::from_secs(3);

fn open<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The bus, for as long as Waveline runs.
struct Bus {
    news: Sender<News>,
    calls: Mutex<Receiver<Call>>,
    pressed: Mutex<Receiver<Press>>,
    now: Arc<Mutex<Now>>,
}

static BUS: OnceLock<Bus> = OnceLock::new();

/// What the desktop has to hear of. A thread of its own says it, so that no picture waits for an answer.
enum News {
    /// Another song, or it was paused, or its cover came.
    Song(Option<Arc<Cover>>),
    /// It goes on from somewhere else.
    Jumped(i64),
    /// Nothing of Waveline's own is on any more.
    Gone,
    Awake(bool),
}

/// The song as anybody on the bus may ask for it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Now {
    id: String,
    title: String,
    artist: String,
    playing: bool,
    next: bool,
    duration: f64,
    /// Where it was, and when.
    place: Option<(f64, Instant)>,
    /// The file its cover is in.
    art: Option<PathBuf>,
    volume: f64,
}

impl Now {
    fn position(&self) -> f64 {
        let Some((place, at)) = self.place else { return 0.0 };
        let now = place + if self.playing { at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            now.min(self.duration)
        } else {
            now
        }
    }

    /// The bus wants a path, and `own 12` is none.
    fn track(&self) -> ObjectPath<'static> {
        let number: String = self.id.chars().filter(char::is_ascii_digit).collect();
        ObjectPath::try_from(format!("{DOOR}/song/{}", if number.is_empty() { "0" } else { &number })).expect("letters and digits only")
    }
}

fn micros(seconds: f64) -> i64 {
    (seconds * 1e6) as i64
}

/// Whether Waveline is open already. Then that one gets what this one was opened with, and comes up.
pub fn already(given: &[PathBuf], quiet: bool) -> bool {
    let (calls, inbox) = channel();
    let (presses, pressed) = channel();
    let now = Arc::new(Mutex::new(Now { volume: 1.0, ..Now::default() }));
    let made = Builder::session().and_then(|bus| {
        bus.method_timeout(PATIENCE)
            .serve_at(DOOR, Door(calls.clone()))?
            .serve_at(PLAYER, Root(calls.clone()))?
            .serve_at(PLAYER, Face { now: now.clone(), presses, calls })?
            .build()
    });
    // Without a bus there is nobody to tell and nobody to ask.
    let Ok(bus) = made else { return false };
    let first = bus.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()).is_ok();
    if !first {
        if quiet && given.is_empty() {
            return true;
        }
        let places: Vec<Vec<u8>> = given.iter().map(|place| whole(place).as_os_str().as_bytes().to_vec()).collect();
        let word = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
        // The first one hangs or is just ending. Then this one opens after all.
        if bus.call_method(Some(NAME), DOOR, Some(NAME_OF_DOOR), "Open", &(places, word)).is_ok() {
            return true;
        }
    }
    let (news, told) = channel();
    let theirs = now.clone();
    let _ = std::thread::Builder::new().name("bus".into()).spawn(move || speak(&bus, &theirs, &told));
    let _ = BUS.set(Bus { news, calls: Mutex::new(inbox), pressed: Mutex::new(pressed), now });
    false
}

/// Says something where the desktop shows its messages, when there is no window to say it in.
pub fn excuse(words: &str) {
    let Ok(bus) = Builder::session().and_then(|bus| bus.method_timeout(PATIENCE).build()) else { return };
    let (name, path) = ("org.freedesktop.Notifications", "/org/freedesktop/Notifications");
    let said = ("Waveline", 0u32, "waveline", "Waveline", words, Vec::<String>::new(), HashMap::<String, Value<'_>>::new(), 0i32);
    let _ = bus.call_method(Some(name), path, Some(name), "Notify", &said);
}

/// The other one may have been started somewhere else.
fn whole(place: &Path) -> PathBuf {
    std::path::absolute(place).unwrap_or_else(|_| place.to_path_buf())
}

/// What was asked for from outside the window since the last time.
pub fn calls() -> Vec<Call> {
    BUS.get().map(|bus| open(&bus.calls).try_iter().collect()).unwrap_or_default()
}

/// Nobody touches the computer while they watch, so the screen must not go dark over it.
pub fn awake(dark: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WAS: AtomicBool = AtomicBool::new(false);
    if WAS.swap(dark, Ordering::Relaxed) != dark {
        if let Some(bus) = BUS.get() {
            let _ = bus.news.send(News::Awake(dark));
        }
    }
}

/// Tells the desktop which song Waveline plays, and hears which keys were pressed.
pub struct Told {
    bus: &'static Bus,
    covered: bool,
}

impl Told {
    pub fn new() -> Option<Self> {
        Some(Self { bus: BUS.get()?, covered: false })
    }

    /// The keys somebody has pressed since the last time.
    pub fn pressed(&self) -> Vec<Press> {
        open(&self.bus.pressed).try_iter().collect()
    }

    pub fn volume(&self, volume: f64) {
        open(&self.bus.now).volume = volume;
    }

    /// Once a picture. Without a song of its own Waveline leaves the keys to whoever plays.
    pub fn tell(&mut self, song: Option<&Song>) {
        let mut now = open(&self.bus.now);
        let Some(song) = song else {
            if !std::mem::take(&mut now.id).is_empty() {
                now.place = None;
                let _ = self.bus.news.send(News::Gone);
            }
            return;
        };
        let place = song.position();
        let jumped = now.place.is_some() && (place - now.position()).abs() > 1.0;
        let new = now.id != song.id;
        let changed = new
            || (now.playing, now.next, now.duration, self.covered) != (song.playing, song.next, song.duration, song.cover.is_some())
            || now.title != song.title;
        now.place = Some((place, Instant::now()));
        if changed {
            now.id.clone_from(&song.id);
            now.title.clone_from(&song.title);
            now.artist.clone_from(&song.artist);
            (now.playing, now.next, now.duration) = (song.playing, song.next, song.duration);
            self.covered = song.cover.is_some();
            let _ = self.bus.news.send(News::Song(song.cover.clone()));
        }
        if jumped && !new {
            let _ = self.bus.news.send(News::Jumped(micros(place)));
        }
    }
}

/// Says what is new until Waveline ends.
fn speak(bus: &Connection, now: &Mutex<Now>, news: &Receiver<News>) {
    let (mut named, mut stays) = (None::<String>, None::<u32>);
    for what in news {
        match what {
            News::Song(cover) => {
                if named.is_none() {
                    // Another one that somehow runs as well has the plain name.
                    let other = format!("{PLAYER_NAME}.instance{}", std::process::id());
                    named = [PLAYER_NAME.to_string(), other]
                        .into_iter()
                        .find(|name| bus.request_name_with_flags(name.as_str(), RequestNameFlags::DoNotQueue.into()).is_ok());
                }
                draw(now, cover.as_deref());
                let _ = changed(bus);
            }
            News::Jumped(to) => {
                let _ = jumped(bus, to);
            }
            News::Gone => {
                if let Some(name) = named.take() {
                    let _ = bus.release_name(name);
                }
                draw(now, None);
            }
            News::Awake(true) if stays.is_none() => {
                let why = ("Waveline", "Music fills the screen");
                let said = bus.call_method(Some(SAVER), SAVER_PATH, Some(SAVER), "Inhibit", &why);
                stays = said.ok().and_then(|said| said.body().deserialize().ok());
            }
            News::Awake(false) => {
                if let Some(number) = stays.take() {
                    let _ = bus.call_method(Some(SAVER), SAVER_PATH, Some(SAVER), "UnInhibit", &number);
                }
            }
            News::Awake(true) => {}
        }
    }
}

const SAVER: &str = "org.freedesktop.ScreenSaver";
const SAVER_PATH: &str = "/org/freedesktop/ScreenSaver";

/// Everything about the song at once: a desktop reads it together anyway.
fn changed(bus: &Connection) -> zbus::Result<()> {
    let face = bus.object_server().interface::<_, Face>(PLAYER)?;
    let (face, to) = (face.get(), face.signal_emitter());
    block_on(async {
        face.metadata_changed(to).await?;
        face.playback_status_changed(to).await?;
        face.can_go_next_changed(to).await
    })
}

fn jumped(bus: &Connection, to: i64) -> zbus::Result<()> {
    let face = bus.object_server().interface::<_, Face>(PLAYER)?;
    block_on(Face::seeked(face.signal_emitter(), to))
}

/// Puts the cover into a file the desktop can read, in the folder that is emptied when somebody signs out, and takes the
/// one before away. Each song has a file of its own, or the old picture would be shown again.
fn draw(now: &Mutex<Now>, cover: Option<&Cover>) {
    let track = open(now).track();
    let file = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_absolute()).zip(cover).and_then(|(folder, cover)| {
        let number = track.rsplit('/').next().unwrap_or("0").to_string();
        let file = folder.join(format!("waveline-{}-{number}.png", std::process::id()));
        image::save_buffer(&file, &cover.dots, COVER, COVER, image::ExtendedColorType::Rgba8).ok().map(|()| file)
    });
    let old = std::mem::replace(&mut open(now).art, file.clone());
    if let Some(old) = old.filter(|old| Some(old) != file.as_ref()) {
        let _ = std::fs::remove_file(old);
    }
}

/// Leaves no picture behind.
pub fn tidy() {
    if let Some(art) = BUS.get().and_then(|bus| open(&bus.now).art.take()) {
        let _ = std::fs::remove_file(art);
    }
}

/// What lets the window come to the front, from whoever asked for that last.
static WORD: Mutex<String> = Mutex::new(String::new());

/// It is good for one time.
pub fn word() -> String {
    std::mem::take(&mut open(&WORD))
}

/// Where a second Waveline knocks.
struct Door(Sender<Call>);

const NAME_OF_DOOR: &str = "dev.saake.Waveline";

#[interface(name = "dev.saake.Waveline")]
impl Door {
    fn open(&self, places: Vec<Vec<u8>>, word: String) {
        *open(&WORD) = word;
        let places: Vec<PathBuf> = places.into_iter().map(|place| OsString::from_vec(place).into()).collect();
        let _ = self.0.send(if places.is_empty() { Call::Up } else { Call::Given(places) });
    }
}

struct Root(Sender<Call>);

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {
        let _ = self.0.send(Call::Up);
    }
    fn quit(&self) {
        let _ = self.0.send(Call::Quit);
    }
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Waveline"
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        WINDOW
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![]
    }
}

struct Face {
    now: Arc<Mutex<Now>>,
    presses: Sender<Press>,
    calls: Sender<Call>,
}

impl Face {
    fn press(&self, what: Press) {
        let _ = self.presses.send(what);
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Face {
    fn next(&self) {
        self.press(Press::Next);
    }
    fn previous(&self) {
        self.press(Press::Previous);
    }
    fn pause(&self) {
        self.press(Press::Play(false));
    }
    fn play_pause(&self) {
        self.press(Press::Toggle);
    }
    fn stop(&self) {
        self.press(Press::Play(false));
    }
    fn play(&self) {
        self.press(Press::Play(true));
    }
    fn seek(&self, by: i64) {
        let (place, long) = {
            let now = open(&self.now);
            (now.position() + by as f64 / 1e6, now.duration)
        };
        // Past the end is the next song, as the desktops agreed.
        self.press(if long > 0.0 && place > long { Press::Next } else { Press::Seek(place.max(0.0)) });
    }
    fn set_position(&self, track: ObjectPath<'_>, to: i64) {
        let (mine, long) = {
            let now = open(&self.now);
            (now.track(), now.duration)
        };
        let to = to as f64 / 1e6;
        // Meant for a song that is over by now, or for no place in this one.
        if track == mine && to >= 0.0 && (long <= 0.0 || to <= long) {
            self.press(Press::Seek(to));
        }
    }
    fn open_uri(&self, _uri: &str) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::NotSupported("Open the file with Waveline instead.".into()))
    }
    #[zbus(signal)]
    async fn seeked(to: &zbus::object_server::SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        let now = open(&self.now);
        match (now.id.is_empty(), now.playing) {
            (true, _) => "Stopped",
            (_, true) => "Playing",
            _ => "Paused",
        }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<&'static str, Value<'static>> {
        let now = open(&self.now);
        if now.id.is_empty() {
            return HashMap::new();
        }
        let mut all: HashMap<&'static str, Value<'static>> = HashMap::from([("mpris:trackid", now.track().into()), ("xesam:title", now.title.clone().into())]);
        if !now.artist.is_empty() {
            all.insert("xesam:artist", vec![now.artist.clone()].into());
        }
        if now.duration > 0.0 {
            all.insert("mpris:length", micros(now.duration).into());
        }
        if let Some(art) = &now.art {
            all.insert("mpris:artUrl", format!("file://{}", art.display()).into());
        }
        all
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micros(open(&self.now).position())
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn volume(&self) -> f64 {
        open(&self.now).volume
    }
    #[zbus(property)]
    fn set_volume(&self, volume: f64) {
        if volume.is_finite() {
            let _ = self.calls.send(Call::Loud((volume.clamp(0.0, 1.0) * 100.0).round() as u8));
        }
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        open(&self.now).next
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> (Face, Receiver<Press>, Receiver<Call>) {
        let ((presses, pressed), (calls, called)) = (channel(), channel());
        let place = Some((12.0, Instant::now()));
        let now = Now { id: "own 7".into(), title: "Señal".into(), duration: 90.0, place, volume: 0.5, ..Now::default() };
        (Face { now: Arc::new(Mutex::new(now)), presses, calls }, pressed, called)
    }

    #[test]
    fn the_desktop_reads_the_song() {
        let (face, ..) = face();
        assert_eq!((face.playback_status(), face.position()), ("Paused", 12_000_000));
        let words = face.metadata();
        assert_eq!(words["mpris:trackid"], ObjectPath::try_from("/dev/saake/Waveline/song/7").unwrap().into());
        assert_eq!((&words["xesam:title"], &words["mpris:length"]), (&Value::from("Señal"), &Value::from(90_000_000i64)));
        // What nobody knows is left out rather than empty.
        assert!(!words.contains_key("xesam:artist") && !words.contains_key("mpris:artUrl"));
        open(&face.now).id.clear();
        assert_eq!((face.playback_status(), face.metadata().len()), ("Stopped", 0));
    }

    #[test]
    fn what_the_desktop_asks_for_is_passed_on() {
        let (face, pressed, called) = face();
        face.play_pause();
        face.seek(-20_000_000);
        face.seek(80_000_000);
        let mine = open(&face.now).track();
        face.set_position(mine.clone(), 30_000_000);
        // Past the end, before the start, and for a song that is over.
        face.set_position(mine.clone(), 91_000_000);
        face.set_position(mine, -1);
        face.set_position(ObjectPath::try_from("/dev/saake/Waveline/song/6").unwrap(), 1_000_000);
        let all: Vec<Press> = pressed.try_iter().collect();
        assert_eq!(all, [Press::Toggle, Press::Seek(0.0), Press::Next, Press::Seek(30.0)]);
        face.set_volume(f64::NAN);
        face.set_volume(7.0);
        face.set_volume(0.25);
        assert_eq!(called.try_iter().collect::<Vec<_>>(), [Call::Loud(100), Call::Loud(25)]);
    }

    #[test]
    fn a_song_name_from_another_folder_stays_whole() {
        assert!(whole(Path::new("song.mp3")).is_absolute());
        assert_eq!(whole(Path::new("/a/b.mp3")), Path::new("/a/b.mp3"));
    }
}
