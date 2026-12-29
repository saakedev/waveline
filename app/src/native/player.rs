//! Plays songs: unwinds a file or makes a demo a few seconds ahead, hands it to the speakers, and tells the stage what
//! is leaving them at this very moment.

use std::collections::VecDeque;
use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use studio::demo::{self, Making};
use studio::queue::Kind;
use studio::reel::Reel;
use studio::survey::{Shape, Survey};
use studio::tail::Tail;

/// How many seconds of a file are unwound before they are needed.
const AHEAD: f64 = 4.0;
/// How often the speakers are fed.
const BEAT: Duration = Duration::from_millis(5);
/// How long starting and stopping take, so that neither clicks.
const FADE: f64 = 0.012;

fn open<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A song that is being unwound.
pub struct Supply {
    pub rate: u32,
    ring: Mutex<Ring>,
    /// Rings when there is room again, or when it has to jump.
    room: Condvar,
    dropped: AtomicBool,
    /// The song read to its end.
    pub shape: Mutex<Option<Arc<Shape>>>,
    /// How long it is, for as long as nobody has read it to its end.
    said: f64,
}

struct Ring {
    frames: VecDeque<[f32; 2]>,
    /// Which frame of the song is the first one here.
    start: u64,
    over: bool,
    jump: Option<u64>,
    /// Everything stays here, so going back needs no unwinding.
    keeps: bool,
}

/// What came of asking for sound.
struct Got {
    frames: Vec<[f32; 2]>,
    over: bool,
}

impl Supply {
    /// Opens a song and starts to unwind it. Says why when it can't.
    pub fn open(kind: &Kind) -> Result<Arc<Self>, String> {
        match kind {
            Kind::File(path) => {
                let reel = Reel::open(File::open(path).map_err(|_| "gone")?, path)?;
                let supply = Self::new(reel.rate(), reel.seconds(), false);
                let (mine, path) = (supply.clone(), path.clone());
                spawn("unwind", move || mine.unwind(reel));
                let mine = supply.clone();
                spawn("survey", move || {
                    super::crew::careful(|| {
                        if let Some(reel) = File::open(&path).ok().and_then(|file| Reel::open(file, &path).ok()) {
                            mine.survey(reel);
                        }
                    });
                });
                Ok(supply)
            }
            Kind::Demo(id) => {
                let demo = demo::find(id).ok_or("gone")?;
                let supply = Self::new(crate::sound::RATE, demo.seconds(), true);
                let mine = supply.clone();
                spawn("make", move || mine.make(demo));
                Ok(supply)
            }
        }
    }

    fn new(rate: u32, said: f64, keeps: bool) -> Arc<Self> {
        let ring = Ring { frames: VecDeque::new(), start: 0, over: false, jump: None, keeps };
        Arc::new(Self { rate, ring: Mutex::new(ring), room: Condvar::new(), dropped: AtomicBool::new(false), shape: Mutex::new(None), said })
    }

    pub fn seconds(&self) -> f64 {
        open(&self.shape).as_ref().map_or(self.said, |shape| shape.seconds)
    }

    /// Nobody wants it any more.
    pub fn drop_it(&self) {
        self.dropped.store(true, Ordering::SeqCst);
        self.room.notify_all();
    }

    fn dropped(&self) -> bool {
        self.dropped.load(Ordering::SeqCst)
    }

    fn unwind(&self, mut reel: Reel) {
        let most = (AHEAD * f64::from(self.rate)) as usize;
        while !self.dropped() {
            let jump = {
                let mut ring = open(&self.ring);
                while !self.dropped() && ring.jump.is_none() && (ring.over || ring.frames.len() >= most) {
                    ring = self.room.wait(ring).unwrap_or_else(PoisonError::into_inner);
                }
                ring.jump
            };
            // Treat a decoder panic as the end of this track so the queue can advance.
            let piece = super::crew::careful(|| {
                if let Some(to) = jump {
                    reel.seek(to as f64 / f64::from(self.rate));
                }
                reel.next()
            })
            .flatten();
            let mut ring = open(&self.ring);
            if ring.jump != jump {
                continue;
            }
            if let Some(to) = jump {
                ring.frames.clear();
                (ring.jump, ring.over, ring.start) = (None, false, to);
            }
            match piece {
                Some((_, piece)) => ring.frames.extend(piece),
                None => ring.over = true,
            }
        }
    }

    fn survey(&self, mut reel: Reel) {
        let mut survey = Survey::new(f64::from(reel.rate()));
        while let Some((_, piece)) = reel.next() {
            if self.dropped() {
                return;
            }
            survey.take(piece.iter().copied());
        }
        self.learn(survey, None);
    }

    fn make(&self, demo: &demo::Demo) {
        let mut making = Making::new(demo, f64::from(self.rate));
        let mut survey = Survey::new(f64::from(self.rate));
        while !making.done() {
            if self.dropped() {
                return;
            }
            let [left, right] = making.step();
            survey.take(left.iter().zip(right).map(|(left, right)| [*left, *right]));
            open(&self.ring).frames.extend(left.iter().zip(right).map(|(left, right)| [*left, *right]));
        }
        open(&self.ring).over = true;
        self.learn(survey, Some(demo.bpm));
    }

    fn learn(&self, survey: Survey, written: Option<f64>) {
        let mut shape = survey.finish(|| self.dropped());
        shape.tempo = written;
        *open(&self.shape) = Some(Arc::new(shape));
    }

    /// Goes to a frame.
    fn jump(&self, to: u64) {
        let mut ring = open(&self.ring);
        if !ring.keeps && (ring.start != to || ring.jump.is_some()) {
            ring.jump = Some(to);
            ring.frames.clear();
            self.room.notify_all();
        }
    }

    /// Up to `count` frames from `at` on.
    fn take(&self, at: u64, count: usize) -> Got {
        let mut ring = open(&self.ring);
        let from = at.wrapping_sub(ring.start) as usize;
        // While it jumps there is nothing to hear, and what is here belongs to another place.
        if ring.jump.is_some() || at < ring.start || (!ring.keeps && from > ring.frames.len()) {
            return Got { frames: vec![], over: false };
        }
        let to = (from + count).min(ring.frames.len());
        let frames: Vec<_> = if from < to { ring.frames.range(from..to).copied().collect() } else { vec![] };
        let over = ring.over && to >= ring.frames.len();
        if !ring.keeps {
            ring.frames.drain(..to);
            ring.start += to as u64;
            self.room.notify_all();
        }
        Got { frames, over }
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(work);
}

/// A piece of a song, for whoever records it: as it is, however loud it is played, and when its last frame was heard.
pub struct Sound {
    pub at: Instant,
    pub rate: u32,
    pub frames: Vec<[f32; 2]>,
}

/// What the speakers are told, and what they say back.
struct Desk {
    /// Whoever records.
    copies: Vec<Sender<Sound>>,
    supply: Option<Arc<Supply>>,
    playing: bool,
    volume: f64,
    /// Where to go on from, in frames, when that is not simply further.
    jump: Option<u64>,
    /// The frame that is heard now, and since when.
    heard: u64,
    since: Instant,
    /// The song came to its end by itself.
    ended: bool,
    /// Nothing is plugged in.
    mute: bool,
    closing: bool,
}

pub struct Player {
    desk: Arc<(Mutex<Desk>, Condvar)>,
}

impl Player {
    /// What is heard goes into `tail` as it leaves the speakers.
    pub fn new(tail: Arc<Mutex<Tail>>) -> Self {
        let desk = Desk {
            copies: vec![],
            supply: None,
            playing: false,
            volume: 0.8,
            jump: None,
            heard: 0,
            since: Instant::now(),
            ended: false,
            mute: false,
            closing: false,
        };
        let desk = Arc::new((Mutex::new(desk), Condvar::new()));
        let mine = desk.clone();
        spawn("speakers", move || platform::run(&mine, &tail));
        Self { desk }
    }

    fn with<T>(&self, change: impl FnOnce(&mut Desk) -> T) -> T {
        let done = change(&mut open(&self.desk.0));
        self.desk.1.notify_all();
        done
    }

    /// Puts another song on, or none.
    pub fn load(&self, supply: Option<Arc<Supply>>, play: bool) {
        self.with(|desk| {
            if let Some(old) = std::mem::replace(&mut desk.supply, supply) {
                old.drop_it();
            }
            desk.playing = play && desk.supply.is_some();
            (desk.jump, desk.heard, desk.ended) = (Some(0), 0, false);
        });
    }

    pub fn supply(&self) -> Option<Arc<Supply>> {
        open(&self.desk.0).supply.clone()
    }

    pub fn play(&self, on: bool) {
        self.with(|desk| {
            if on && std::mem::take(&mut desk.ended) {
                desk.jump = Some(0);
            }
            desk.playing = on && desk.supply.is_some();
        });
    }

    pub fn playing(&self) -> bool {
        open(&self.desk.0).playing
    }

    pub fn seek(&self, seconds: f64) {
        self.with(|desk| {
            let Some(supply) = &desk.supply else { return };
            let to = (seconds.clamp(0.0, (supply.seconds() - 0.05).max(0.0)) * f64::from(supply.rate)) as u64;
            supply.jump(to);
            (desk.jump, desk.heard, desk.ended) = (Some(to), to, false);
        });
    }

    pub fn volume(&self, volume: f64) {
        open(&self.desk.0).volume = volume;
    }

    /// Whatever is heard from now on goes there too, until nobody is there to take it.
    pub fn record(&self) -> Receiver<Sound> {
        let (to, sound) = channel();
        open(&self.desk.0).copies.push(to);
        sound
    }

    /// Where the song is, in seconds.
    pub fn position(&self) -> f64 {
        let desk = open(&self.desk.0);
        let Some(supply) = &desk.supply else { return 0.0 };
        let since = if desk.playing && desk.jump.is_none() { desk.since.elapsed().as_secs_f64().min(0.05) } else { 0.0 };
        desk.heard as f64 / f64::from(supply.rate) + since
    }

    /// True once for every song that came to its end.
    pub fn ended(&self) -> bool {
        let mut desk = open(&self.desk.0);
        desk.ended && std::mem::take(&mut desk.playing)
    }

    pub fn mute(&self) -> bool {
        open(&self.desk.0).mute
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.with(|desk| {
            desk.closing = true;
            if let Some(supply) = desk.supply.take() {
                supply.drop_it();
            }
        });
    }
}

/// Turns frames of a song into what the speakers get, and knows which of them have been heard.
struct Feed {
    supply: Arc<Supply>,
    /// The next frame to hand over.
    at: u64,
    /// Handed over and not heard yet.
    waiting: VecDeque<[f32; 2]>,
    level: f64,
    over: bool,
}

impl Feed {
    fn new(supply: Arc<Supply>, at: u64) -> Self {
        Self { supply, at, waiting: VecDeque::new(), level: 0.0, over: false }
    }

    /// The next `count` frames at most, as loud as they should be. `aim` is where the level goes.
    fn next(&mut self, count: usize, aim: f64) -> Vec<[f32; 2]> {
        let got = self.supply.take(self.at, count);
        self.at += got.frames.len() as u64;
        self.over = got.over;
        self.waiting.extend(&got.frames);
        let step = 1.0 / (FADE * f64::from(self.supply.rate));
        let mut frames = got.frames;
        for frame in &mut frames {
            self.level += (aim - self.level).clamp(-step, step);
            // Loudness is heard in steps that multiply, so half way up should sound half as loud.
            let level = (self.level * self.level) as f32;
            *frame = [frame[0] * level, frame[1] * level];
        }
        frames
    }

    /// Of all that was handed over, `left` are still on their way.
    fn heard(&mut self, left: usize, tail: &Mutex<Tail>) -> Vec<[f32; 2]> {
        let count = self.waiting.len().saturating_sub(left);
        let gone: Vec<_> = self.waiting.drain(..count).collect();
        if count > 0 {
            let mut tail = open(tail);
            gone.iter().for_each(|[left, right]| tail.push(*left, *right));
        }
        gone
    }

    fn place(&self) -> u64 {
        self.at.saturating_sub(self.waiting.len() as u64)
    }
}

/// Speakers that take what they get at the right speed.
trait Speakers {
    /// How many frames still wait in there. An error means they are gone.
    fn waiting(&self) -> Result<usize, ()>;
    fn write(&self, frames: &[[f32; 2]]) -> Result<(), ()>;
    /// Forgets what waits in there.
    fn flush(&self);
    /// Others may have taken their place.
    fn moved(&self) -> bool {
        false
    }
}

/// Plays for as long as it should, and comes back when it is paused, when the speakers are gone, or when another song
/// wants another speed.
fn play(speakers: &impl Speakers, desk: &(Mutex<Desk>, Condvar), tail: &Mutex<Tail>, supply: &Arc<Supply>) {
    let room = (f64::from(supply.rate) * 0.06) as usize;
    let mut feed: Option<Feed> = None;
    let mut looked = Instant::now();
    loop {
        let (aim, jump) = {
            let mut now = open(&desk.0);
            if now.closing || !now.supply.as_ref().is_some_and(|now| Arc::ptr_eq(now, supply)) {
                return;
            }
            (if now.playing { now.volume.clamp(0.0, 1.0) } else { 0.0 }, now.jump.take())
        };
        if let Some(to) = jump {
            speakers.flush();
            // After a jump it is on its way there already. After the end nobody has asked it to go back yet.
            supply.jump(to);
            feed = Some(Feed::new(supply.clone(), to));
        }
        let feed = feed.get_or_insert_with(|| {
            let at = open(&desk.0).heard;
            supply.jump(at);
            Feed::new(supply.clone(), at)
        });
        let Ok(waiting) = speakers.waiting() else { return };
        let gone = feed.heard(waiting, tail);
        let quiet = aim == 0.0 && feed.level == 0.0;
        {
            let mut now = open(&desk.0);
            if !gone.is_empty() {
                now.copies.retain(|to| to.send(Sound { at: Instant::now(), rate: supply.rate, frames: gone.clone() }).is_ok());
            }
            if now.jump.is_none() {
                (now.heard, now.since) = (feed.place(), Instant::now());
            }
            if feed.over && feed.waiting.is_empty() && now.playing {
                now.ended = true;
                return;
            }
            if quiet && !now.playing && waiting == 0 {
                return;
            }
        }
        // Once it has faded out, it waits for the last of that to be heard.
        if waiting < room && (!quiet || open(&desk.0).playing) {
            let frames = feed.next(room - waiting, aim);
            if speakers.write(&frames).is_err() {
                return;
            }
        }
        if looked.elapsed() > Duration::from_millis(500) {
            looked = Instant::now();
            if speakers.moved() {
                return;
            }
        }
        std::thread::sleep(BEAT);
    }
}

/// Waits until there is something to play, and says what.
fn wanted(desk: &(Mutex<Desk>, Condvar)) -> Option<Arc<Supply>> {
    let mut now = open(&desk.0);
    loop {
        if now.closing {
            return None;
        }
        if let Some(supply) = now.supply.clone().filter(|_| now.playing && !now.ended) {
            return Some(supply);
        }
        now = desk.1.wait(now).unwrap_or_else(PoisonError::into_inner);
    }
}

/// Keeps the time when nothing is plugged in, so a song still goes on and the picture with it.
struct Nothing {
    rate: f64,
    wrote: std::cell::Cell<usize>,
    began: Instant,
}

impl Speakers for Nothing {
    fn waiting(&self) -> Result<usize, ()> {
        Ok(self.wrote.get().saturating_sub((self.began.elapsed().as_secs_f64() * self.rate) as usize))
    }
    fn write(&self, frames: &[[f32; 2]]) -> Result<(), ()> {
        let waiting = self.waiting()?;
        let gone = (self.began.elapsed().as_secs_f64() * self.rate) as usize;
        self.wrote.set(gone + waiting + frames.len());
        Ok(())
    }
    fn flush(&self) {
        self.wrote.set(0);
    }
    fn moved(&self) -> bool {
        // Looks again for real ones now and then.
        self.began.elapsed() > Duration::from_secs(3)
    }
}

#[cfg(windows)]
mod platform {
    use super::{open, play, wanted, Desk, Nothing, Speakers};
    use crate::native::ear::{name, stereo};
    use std::sync::{Condvar, Mutex};
    use std::time::Instant;
    use studio::tail::Tail;
    use windows::core::{Result, HSTRING};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;

    pub fn run(desk: &(Mutex<Desk>, Condvar), tail: &Mutex<Tail>) {
        // SAFETY: COM is set up once for this thread, used only on it, and closed after everything made here is gone.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            // Music goes before other work, so a busy computer doesn't make it stutter.
            let _ = AvSetMmThreadCharacteristicsW(&HSTRING::from("Audio"), &mut 0);
            while let Some(supply) = wanted(desk) {
                let device = Device::open(supply.rate);
                open(&desk.0).mute = device.is_err();
                match device {
                    Ok(device) => play(&device, desk, tail, &supply),
                    Err(_) => play(&Nothing { rate: f64::from(supply.rate), wrote: 0.into(), began: Instant::now() }, desk, tail, &supply),
                }
            }
            CoUninitialize();
        }
    }

    struct Device {
        devices: IMMDeviceEnumerator,
        id: HSTRING,
        client: IAudioClient,
        render: IAudioRenderClient,
    }

    impl Device {
        unsafe fn open(rate: u32) -> Result<Self> {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let id = name(&device)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = stereo(rate);
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                2_000_000,
                0,
                &raw const format.Format,
                None,
            )?;
            let render = client.GetService()?;
            client.Start()?;
            Ok(Self { devices, id, client, render })
        }
    }

    impl Speakers for Device {
        fn waiting(&self) -> std::result::Result<usize, ()> {
            // SAFETY: the client lives as long as this does.
            unsafe { self.client.GetCurrentPadding() }.map(|count| count as usize).map_err(drop)
        }

        fn write(&self, frames: &[[f32; 2]]) -> std::result::Result<(), ()> {
            let count = frames.len() as u32;
            if count == 0 {
                return Ok(());
            }
            // SAFETY: the place handed out has room for exactly the frames that were asked for.
            unsafe {
                let place = self.render.GetBuffer(count).map_err(drop)?;
                std::ptr::copy_nonoverlapping(frames.as_ptr().cast::<u8>(), place, size_of_val(frames));
                // A test goes the whole way and stays silent.
                let flags = if cfg!(feature = "rehearsal") { AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 } else { 0 };
                self.render.ReleaseBuffer(count, flags).map_err(drop)
            }
        }

        fn flush(&self) {
            // SAFETY: stopping, forgetting and starting again is what this client is for.
            let _ = unsafe { self.client.Stop().and_then(|()| self.client.Reset()).and_then(|()| self.client.Start()) };
        }

        fn moved(&self) -> bool {
            // SAFETY: only asks which speakers are used now.
            unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|device| name(&device)) }.map_or(true, |now| now != self.id)
        }
    }

    impl Drop for Device {
        fn drop(&mut self) {
            // SAFETY: stopping twice would do no harm.
            let _ = unsafe { self.client.Stop() };
        }
    }
}

#[cfg(target_os = "macos")]
#[path = "mac/speakers.rs"]
mod platform;

#[cfg(target_os = "linux")]
#[path = "linux/speakers.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::{open, play, wanted, Desk, Nothing};
    use std::sync::{Condvar, Mutex};
    use std::time::Instant;
    use studio::tail::Tail;

    pub fn run(desk: &(Mutex<Desk>, Condvar), tail: &Mutex<Tail>) {
        while let Some(supply) = wanted(desk) {
            open(&desk.0).mute = true;
            play(&Nothing { rate: f64::from(supply.rate), wrote: 0.into(), began: Instant::now() }, desk, tail, &supply);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of sound for every step, each frame saying which one it is.
    fn counted(rate: u32, seconds: u64) -> Arc<Supply> {
        let supply = Supply::new(rate, seconds as f64, true);
        {
            let mut ring = open(&supply.ring);
            ring.frames.extend((0..u64::from(rate) * seconds).map(|i| [i as f32, -(i as f32)]));
            ring.over = true;
        }
        supply
    }

    #[test]
    fn hands_over_everything_once_and_knows_what_was_heard() {
        let tail = Mutex::new(Tail::new(64));
        let mut feed = Feed::new(counted(1000, 1), 0);
        let mut given = vec![];
        while !feed.over {
            given.extend(feed.next(70, 1.0));
            feed.heard(30, &tail);
        }
        assert_eq!((given.len(), feed.place()), (1000, 970));
        // It comes in softly, and then every frame is as it was.
        assert!(given[1][0].abs() < 1.0 && given[500] == [500.0, -500.0]);
        feed.heard(0, &tail);
        assert_eq!((feed.place(), open(&tail).count), (1000, 1000));
    }

    #[test]
    fn plays_to_the_end_without_speakers_and_says_so_once() {
        let tail = Arc::new(Mutex::new(Tail::new(64)));
        let desk = Desk {
            copies: vec![],
            supply: Some(counted(8000, 1)),
            playing: true,
            volume: 1.0,
            jump: Some(6400),
            heard: 0,
            since: Instant::now(),
            ended: false,
            mute: false,
            closing: false,
        };
        let player = Player { desk: Arc::new((Mutex::new(desk), Condvar::new())) };
        let supply = player.supply().expect("a song");
        let speakers = Nothing { rate: 8000.0, wrote: 0.into(), began: Instant::now() };
        play(&speakers, &player.desk, &tail, &supply);
        assert!(speakers.began.elapsed() > Duration::from_millis(180), "{:?}", speakers.began.elapsed());
        assert_eq!(open(&tail).count, 1600);
        assert!(player.ended() && !player.ended() && !player.playing());
        player.play(true);
        assert_eq!(open(&player.desk.0).jump, Some(0));
    }

    #[test]
    fn unwinds_ahead_and_jumps() {
        // Written in 16 bits, 8000 frames a second, for twenty seconds.
        let place = std::env::temp_dir().join(format!("waveline-test-{}.wav", std::process::id()));
        let count = 160_000u32;
        let mut file = [b"RIFF", &(36 + count * 4).to_le_bytes()[..], b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 2, 0]].concat();
        file.extend([&8000u32.to_le_bytes()[..], &32_000u32.to_le_bytes(), &[4, 0, 16, 0], b"data", &(count * 4).to_le_bytes()].concat());
        (0..count).for_each(|i| file.extend([(i % 30_000) as i16, 0].map(i16::to_le_bytes).concat()));
        std::fs::write(&place, file).expect("a file to test with");
        let supply = Supply::open(&Kind::File(place.to_string_lossy().into_owned())).expect("a song");
        let wait = |at: u64| {
            for _ in 0..400 {
                let got = supply.take(at, 10);
                if !got.frames.is_empty() || got.over {
                    return got;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("nothing came");
        };
        let number = |got: &Got| (got.frames[0][0] * 32_768.0).round() as i64;
        assert_eq!(number(&wait(0)), 0);
        assert!(open(&supply.ring).frames.len() < 8000 * 6);
        supply.jump(100_003);
        assert_eq!(number(&wait(100_003)), 10_003);
        supply.jump(50);
        assert_eq!(number(&wait(50)), 50);
        supply.jump(159_995);
        let got = wait(159_995);
        assert_eq!((got.frames.len(), number(&got)), (5, 9995));
        assert!(wait(160_000).over);
        for _ in 0..400 {
            if supply.seconds() == 20.0 && open(&supply.shape).is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(open(&supply.shape).is_some());

        // Played to its end and then once more, it begins again.
        let tail = Arc::new(Mutex::new(Tail::new(64)));
        let desk = Desk {
            copies: vec![],
            supply: Some(supply.clone()),
            playing: true,
            volume: 1.0,
            jump: Some(159_000),
            heard: 0,
            since: Instant::now(),
            ended: false,
            mute: false,
            closing: false,
        };
        let player = Player { desk: Arc::new((Mutex::new(desk), Condvar::new())) };
        let nothing = || Nothing { rate: 8000.0, wrote: 0.into(), began: Instant::now() };
        play(&nothing(), &player.desk, &tail, &supply);
        assert!(player.ended() && player.position() > 19.9);
        player.play(true);
        std::thread::scope(|scope| {
            scope.spawn(|| play(&nothing(), &player.desk, &tail, &supply));
            for _ in 0..400 {
                if (0.2..10.0).contains(&player.position()) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            let place = player.position();
            player.load(None, false);
            assert!((0.2..10.0).contains(&place), "it is at {place}");
        });
        let _ = std::fs::remove_file(place);
    }
}
