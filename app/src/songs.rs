//! Somebody's own songs and the ones Waveline makes: the queue, what is being opened, and the covers that go with them.

use crate::here::crew::{Crew, Place};
use crate::here::player::{Player, Supply};
use crate::here::store::Paper;
use crate::playing::{Cover, Song};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use studio::demo::{self, DEMOS};
use studio::queue::{Kind, Queue, Repeat, Track};
use studio::survey::Shape;
use studio::tail::Tail;
use web_time::{Duration, Instant};

/// Covers kept at once, and how many files are looked into at a time.
const COVERS: usize = 200;
const LOOKS: usize = 3;

/// What was finished away from the picture.
pub enum Coming {
    Found(Found),
    Opened(u64, Result<Arc<Supply>, String>),
    Cover(u64, Option<Cover>),
}

/// What was in the files and folders somebody gave.
#[derive(Default)]
pub struct Found {
    pub songs: Vec<Track>,
    /// The names of files that look like a song and can't be opened as one.
    pub broken: Vec<String>,
    /// Files of another kind, not counting what lies beside the songs of a folder.
    pub others: usize,
    pub play: bool,
}

/// The song that is being opened.
struct Opening {
    resume: Option<f64>,
    id: u64,
    play: bool,
    /// It came up in its turn: when it can't be opened, the next one gets a try.
    onward: bool,
}

/// Both the player and the controls edit the queue, including its repeat setting.
/// Remember any mutable access so a quiet two seconds need no new copy of the library.
pub struct SavedQueue {
    queue: Queue,
    needs_check: bool,
}

impl std::ops::Deref for SavedQueue {
    type Target = Queue;

    fn deref(&self) -> &Queue {
        &self.queue
    }
}

impl std::ops::DerefMut for SavedQueue {
    fn deref_mut(&mut self) -> &mut Queue {
        self.needs_check = true;
        &mut self.queue
    }
}

pub struct Songs {
    pub queue: SavedQueue,
    pub player: Player,
    crew: Crew,
    covers: HashMap<u64, Option<Arc<Cover>>>,
    /// How many covers are being fetched.
    looking: usize,
    loaded: Option<u64>,
    opening: Option<Opening>,
    /// Songs that could not be opened since the last one that could.
    failures: usize,
    paper: Paper,
    written: String,
    looked: Instant,
}

impl Songs {
    pub fn new(tail: Arc<Mutex<Tail>>, mut paper: Paper, chance: Box<dyn FnMut() -> f64>) -> Self {
        let mut queue = Queue::new(chance);
        let restored = paper.read(|text| queue.read(text));
        let written = queue.write();
        let queue = SavedQueue { queue, needs_check: false };
        let (covers, looked) = (HashMap::new(), Instant::now());
        let mut songs =
            Self { queue, player: Player::new(tail), crew: Crew::new(), covers, looking: 0, loaded: None, opening: None, failures: 0, paper, written, looked };
        // The first time, the demos are there to be tried.
        if !restored {
            songs.all_demos();
        }
        songs
    }

    pub fn playing(&self) -> bool {
        self.player.playing() || self.opening.as_ref().is_some_and(|opening| opening.play)
    }

    pub fn opening(&self) -> bool {
        self.opening.is_some()
    }

    /// The built-in songs are in a new queue even before anyone presses Play. A paused song,
    /// an import or a file anywhere in the queue should still postpone an automatic restart.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn holds_update(&self) -> bool {
        let tracks = self.queue.tracks();
        self.loaded.is_some()
            || self.opening()
            || self.playing()
            || self.crew.finding()
            || tracks.len() > DEMOS.len()
            || tracks.iter().any(|track| !matches!(&track.kind, Kind::Demo(id) if demo::find(id).is_some()))
    }

    /// Nothing is plugged in to play it through.
    pub fn mute(&self) -> bool {
        self.player.mute()
    }

    pub fn volume(&self, volume: f64) {
        self.player.volume(volume);
    }

    /// Samples a second of what plays.
    pub fn rate(&self) -> Option<f64> {
        self.player.supply().map(|supply| f64::from(supply.rate))
    }

    /// The song read to its end, once that is done.
    pub fn shape(&self) -> Option<Arc<Shape>> {
        self.player.supply()?.shape.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn position(&self) -> f64 {
        self.player.position()
    }

    /// Finds the songs among files and folders.
    pub fn add(&mut self, places: Vec<Place>, play: bool) {
        self.crew.find(places, play);
    }

    pub fn play_demo(&mut self, id: &str) {
        if let Some(id) = self.add_demo(id) {
            self.pick(id);
        }
    }

    fn add_demo(&mut self, id: &str) -> Option<u64> {
        let demo = demo::find(id)?;
        let (kind, seconds) = (Kind::Demo(id.to_string()), demo.seconds());
        let track = Track { id: 0, kind, title: demo.title.into(), artist: "Waveline".into(), album: String::new(), seconds };
        self.queue.add(vec![track]).first().copied()
    }

    pub fn all_demos(&mut self) {
        for demo in &DEMOS {
            self.add_demo(demo.id);
        }
    }

    pub fn has_all_demos(&self) -> bool {
        DEMOS.iter().all(|demo| self.queue.tracks().iter().any(|track| track.kind == Kind::Demo(demo.id.into())))
    }

    /// Plays a song of the queue.
    pub fn pick(&mut self, id: u64) {
        if self.queue.select(id) {
            self.open(true, false);
        }
    }

    /// A one-time handoff from the previous executable, after the saved queue is read.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub fn resume(&mut self, handoff: &str) -> bool {
        let mut fields = handoff.split(',');
        let Some(id) = fields.next().and_then(|v| v.parse::<u64>().ok()) else { return false };
        let Some(at) = fields.next().and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v >= 0.0) else { return false };
        let Some(play) = fields.next().and_then(|v| v.parse::<bool>().ok()) else { return false };
        if fields.next().is_some() || self.queue.current().is_none_or(|t| t.id != id) {
            return false;
        }
        self.open(play, false);
        if let Some(opening) = &mut self.opening {
            opening.resume = Some(at);
        }
        true
    }

    /// Goes on where it was, or begins with the current song.
    pub fn play(&mut self) {
        self.open(true, false);
    }

    pub fn pause(&mut self) {
        self.player.play(false);
        if let Some(opening) = &mut self.opening {
            opening.play = false;
        }
    }

    pub fn toggle(&mut self) {
        if self.playing() {
            self.pause()
        } else {
            self.play()
        }
    }

    pub fn next(&mut self) {
        if self.queue.go_on(false) {
            self.again();
        }
    }

    pub fn previous(&mut self) {
        // The first press goes back to the start of the song, like every player.
        if self.player.position() > 3.0 {
            self.player.seek(0.0);
        } else {
            self.queue.go_back();
            self.again();
        }
    }

    pub fn seek(&self, seconds: f64) {
        self.player.seek(seconds);
    }

    /// Takes a song out. What was playing gives way to the next one.
    pub fn remove(&mut self, id: u64) {
        let (played, current) = (self.playing(), self.queue.current().map(|track| track.id));
        if self.queue.remove(id) && current == Some(id) {
            self.stop();
            if played && self.queue.current().is_some() {
                self.open(true, true);
            }
        }
    }

    fn stop(&mut self) {
        self.player.load(None, false);
        (self.loaded, self.opening) = (None, None);
    }

    /// Plays the current song from its start, also when it is the same one again.
    fn again(&mut self) {
        if self.loaded.is_some() && self.loaded == self.queue.current().map(|track| track.id) {
            self.player.seek(0.0);
        }
        self.open(true, true);
    }

    fn open(&mut self, play: bool, onward: bool) {
        let Some(track) = self.queue.current().cloned() else { return };
        if !onward {
            self.failures = 0;
        }
        if self.loaded == Some(track.id) {
            self.opening = None;
            self.player.play(play);
            return;
        }
        if self.opening.as_ref().is_none_or(|opening| opening.id != track.id) {
            // The one before is gone at once, so nobody waits with the wrong music on.
            self.player.load(None, false);
            self.loaded = None;
            self.crew.open(track.id, track.kind);
        }
        self.opening = Some(Opening { id: track.id, play, onward, resume: None });
    }

    /// Once a picture. Gives what has to be said about it, and whether music began.
    pub fn update(&mut self) -> (Vec<String>, bool) {
        let (mut said, mut began) = (vec![], false);
        while let Some(coming) = self.crew.done() {
            match coming {
                Coming::Found(found) => {
                    let play = found.play;
                    let (ids, words) = self.take(found);
                    said.extend(words);
                    if let Some(first) = ids.first().filter(|_| play) {
                        self.pick(*first);
                        began = true;
                    }
                }
                Coming::Opened(id, supply) => {
                    let Some(opening) = self.opening.take_if(|opening| opening.id == id) else {
                        if let Ok(supply) = supply {
                            supply.drop_it();
                        }
                        continue;
                    };
                    match supply {
                        Ok(supply) => {
                            self.failures = 0;
                            self.player.load(Some(supply), opening.play && opening.resume.is_none());
                            if let Some(at) = opening.resume {
                                self.player.seek(at);
                                self.player.play(opening.play);
                            }
                            self.loaded = Some(id);
                        }
                        Err(why) => said.push(self.missed(&opening, &why)),
                    }
                }
                Coming::Cover(id, cover) => {
                    self.looking -= 1;
                    self.covers.insert(id, cover.map(Arc::new));
                }
            }
        }
        if self.player.ended() && self.queue.go_on(true) {
            self.again();
        }
        if let (Some(id), Some(shape)) = (self.loaded, self.shape()) {
            if self.queue.find(id).is_some_and(|track| (track.seconds - shape.seconds).abs() > 0.05) {
                self.queue.learn(id, |track| track.seconds = shape.seconds);
            }
        }
        self.keep(false);
        (said, began)
    }

    /// Puts what was found into the queue, and says what there is to say about it.
    fn take(&mut self, found: Found) -> (Vec<u64>, Option<String>) {
        let (count, before) = (found.songs.len(), self.queue.tracks().len());
        let ids = self.queue.add(found.songs);
        let added = self.queue.tracks().len() - before;
        let words = match (added, found.broken.len()) {
            (0, 0) if count == 0 && found.others > 0 => "That is not a song Waveline knows. Try MP3, WAV, FLAC, OGG, Opus or M4A.".into(),
            (0, 0) if count == 0 => "There are no songs in there.".into(),
            (0, 0) if found.play => return (ids, None),
            (0, 0) if count == 1 => "That song is in the queue already.".into(),
            (0, 0) => "Those songs are in the queue already.".into(),
            (0, 1) => unopened(&found.broken[0]),
            (0, broken) => format!("{broken} files could not be opened."),
            (1, 0) if found.play => return (ids, None),
            (1, 0) => format!("Added {}.", self.queue.tracks()[before].title),
            (added, 0) => format!("Added {added} songs."),
            (1, broken) => format!("Added 1 song. {broken} could not be opened."),
            (added, broken) => format!("Added {added} songs. {broken} could not be opened."),
        };
        (ids, Some(words))
    }

    fn missed(&mut self, opening: &Opening, why: &str) -> String {
        self.failures += 1;
        let path = match self.queue.find(opening.id).map(|track| &track.kind) {
            Some(Kind::File(path)) => path.clone(),
            _ => String::new(),
        };
        if opening.onward && opening.play && self.failures < self.queue.tracks().len() && self.queue.go_on(true) {
            self.open(true, true);
        }
        match why {
            "gone" => format!("“{}” is no longer where it was. Add it again.", studio::queue::name(&path)),
            _ => unopened(&path),
        }
    }

    /// What is on, the way anything that plays is described.
    pub fn song(&mut self) -> Option<Song> {
        let track = self.queue.current()?.clone();
        let cover = self.cover(track.id);
        let seconds = self.player.supply().map(|supply| supply.seconds()).filter(|seconds| *seconds > 0.0).unwrap_or(track.seconds);
        let more = self.queue.tracks().len() > 1;
        Some(Song::own(track.id, track.title, track.artist, cover, self.playing(), [self.player.position(), seconds], more))
    }

    /// The cover of a song, fetched from its file the first time somebody looks.
    pub fn cover(&mut self, id: u64) -> Option<Arc<Cover>> {
        if let Some(cover) = self.covers.get(&id) {
            return cover.clone();
        }
        if self.looking >= LOOKS {
            return None;
        }
        if self.covers.len() >= COVERS {
            self.covers.clear();
        }
        self.covers.insert(id, None);
        if let Some(Kind::File(path)) = self.queue.find(id).map(|track| track.kind.clone()) {
            self.looking += 1;
            self.crew.cover(id, path);
        }
        None
    }

    /// Writes the queue down when it has changed, at most every other second unless it is the last chance.
    pub fn keep(&mut self, now: bool) {
        if !now && self.looked.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.looked = Instant::now();
        if !now && !self.queue.needs_check {
            return;
        }
        self.queue.needs_check = false;
        let text = self.queue.write();
        if text != self.written {
            self.paper.write(&text);
            self.written = text;
        }
    }

    pub fn step_repeat(&mut self) {
        self.queue.repeat = self.queue.repeat.next();
    }

    /// What plays after this, or nothing. Repeating one song means the same again.
    pub fn after(&self, upcoming: &[u64]) -> Option<u64> {
        match self.queue.repeat {
            Repeat::One => self.queue.current().map(|track| track.id),
            _ => upcoming.first().copied(),
        }
    }
}

fn unopened(path: &str) -> String {
    format!("“{}” could not be opened. The file may be damaged.", studio::queue::name(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn untouched_demos_let_an_idle_update_through() {
        let mut songs = Songs::new(Arc::new(Mutex::new(Tail::new(64))), Paper::none(), Box::new(|| 0.5));
        let first = songs.queue.current().unwrap().clone();
        assert!(!songs.holds_update());
        songs.opening = Some(Opening { id: first.id, play: false, onward: false, resume: None });
        assert!(songs.holds_update());
        songs.opening = None;
        songs.loaded = Some(first.id);
        assert!(songs.holds_update());
        songs.loaded = None;
        let next = songs.queue.tracks()[1].id;
        songs.queue.remove(next);
        songs.queue.add(vec![Track { kind: Kind::File("mine.wav".into()), ..first.clone() }]);
        assert_eq!(songs.queue.current(), Some(&first));
        assert!(songs.holds_update());
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64", feature = "rehearsal"))]
    #[test]
    fn restart_only_resumes_the_current_track_at_a_valid_position() {
        let mut songs = Songs::new(Arc::new(Mutex::new(Tail::new(64))), Paper::none(), Box::new(|| 0.5));
        let id = songs.queue.current().unwrap().id;
        assert!(!songs.resume(&format!("{id},NaN,true")));
        assert!(!songs.resume(&format!("{},2,true", id + 1)));
        assert!(songs.resume(&format!("{id},12.5,false")));
        assert_eq!(songs.opening.as_ref().unwrap().resume, Some(12.5));
        assert!(!songs.playing());
    }

    #[test]
    fn checking_the_queue_waits_for_an_edit_but_closing_never_waits() {
        let mut songs = Songs::new(Arc::new(Mutex::new(Tail::new(64))), Paper::none(), Box::new(|| 0.5));
        // A first visit adds demos after the empty queue was read.
        assert_ne!(songs.written, songs.queue.write());
        songs.keep(true);
        let id = songs.queue.current().unwrap().id;
        assert_eq!(songs.written, songs.queue.write());
        assert!(!songs.queue.needs_check);

        songs.queue.learn(id, |track| track.seconds += 1.0);
        songs.keep(false);
        assert_ne!(songs.written, songs.queue.write());
        songs.looked -= Duration::from_secs(2);
        songs.keep(false);
        assert_eq!(songs.written, songs.queue.write());
        assert!(!songs.queue.needs_check);

        songs.step_repeat();
        assert!(songs.queue.needs_check);
        songs.keep(true);
        assert_eq!(songs.written, songs.queue.write());
    }

    #[test]
    fn says_what_became_of_what_was_added() {
        let mut songs = Songs::new(Arc::new(Mutex::new(Tail::new(64))), Paper::none(), Box::new(|| 0.5));
        let track = |name: &str| Track { kind: Kind::File(name.into()), title: name.into(), id: 0, artist: String::new(), album: String::new(), seconds: 1.0 };
        let mut say = |songs_: &[&str], broken: usize, others, play| {
            let songs_ = songs_.iter().map(|name| track(name)).collect();
            songs.take(Found { songs: songs_, broken: vec!["/x/bad.mp3".to_string(); broken], others, play }).1.unwrap_or_default()
        };
        assert_eq!(say(&["a"], 0, 0, false), "Added a.");
        assert_eq!(say(&["b"], 0, 0, true), "");
        assert_eq!(say(&["a", "b"], 0, 0, false), "Those songs are in the queue already.");
        assert_eq!(say(&["a", "c", "d"], 1, 0, true), "Added 2 songs. 1 could not be opened.");
        assert_eq!(say(&[], 1, 0, true), "“bad.mp3” could not be opened. The file may be damaged.");
        assert_eq!(say(&[], 0, 1, true), "That is not a song Waveline knows. Try MP3, WAV, FLAC, OGG, Opus or M4A.");
        assert_eq!(say(&[], 0, 0, true), "There are no songs in there.");
    }
}
