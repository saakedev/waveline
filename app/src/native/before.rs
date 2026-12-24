//! Keeps the last thirty seconds, for whoever notices too late that something was worth keeping. It lies in memory as short
//! videos one after the other, and the oldest is always thrown away. Saving joins them; nothing is written before that.

use super::clip::{settle, Camera, Desk, Shot, Track, PACE};
use super::player::Sound;
use stage::gl::Gl;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// How much can be saved, and how long each of the short videos is, in seconds.
pub const KEPT: f64 = 30.0;
const PART: f64 = 5.0;
/// Without a picture for this long, what comes next is another moment. A computer that was busy for a second is no reason
/// to forget what came before: the last picture stays until the next one.
const GAP: f64 = 3.0;
/// What is older than this is no longer what has just been on.
const OLD: f64 = 60.0;

/// What a video that was saved is, or why it could not be.
pub struct Saved {
    pub place: Result<PathBuf, String>,
    pub silent: bool,
}

/// What is in a short video, or why there is none. It is empty until the video is finished.
type Bytes = Arc<OnceLock<Result<Arc<Vec<u8>>, String>>>;

/// A short video, and where it lies in time.
#[derive(Clone)]
struct Part {
    from: f64,
    long: f64,
    bytes: Bytes,
}

/// Writes one short video, on a thread of its own. Opening an encoder can take a second, so the next one is always open
/// already while this one still writes, and no picture is lost in between.
#[cfg(windows)]
struct Writer {
    pictures: SyncSender<(f64, Vec<u8>)>,
    bytes: Bytes,
}

#[cfg(windows)]
impl Writer {
    /// `wake` rings when it is ready.
    fn new(size: [usize; 2], back: &Sender<Vec<u8>>, wake: Option<Sender<()>>) -> Result<Self, String> {
        use super::clip::platform::Film;
        let (pictures, come) = sync_channel::<(f64, Vec<u8>)>(4);
        let (bytes, back) = (Bytes::default(), back.clone());
        let done = bytes.clone();
        let write = move || -> windows::core::Result<Vec<u8>> {
            let mut film = Film::new(None, size, None)?;
            if let Some(wake) = wake {
                let _ = wake.send(());
            }
            // Nothing ever came when Waveline is closed or the shape changes.
            let Ok(mut next) = come.recv() else { return Ok(vec![]) };
            loop {
                film.picture(next.0, &next.1)?;
                let _ = back.send(next.1);
                next = match come.recv() {
                    Ok(next) => next,
                    Err(_) => return film.bytes(),
                };
            }
        };
        let thread = std::thread::Builder::new().name("part".into()).spawn(move || {
            let _ = done.set(write().map(Arc::new).map_err(|error| error.to_string()));
        });
        thread.map(|_| Self { pictures, bytes }).map_err(|error| error.to_string())
    }

    /// Why it stopped, if it did.
    fn fault(&self) -> Result<(), String> {
        self.bytes.get().map_or(Ok(()), |bytes| bytes.as_ref().map(drop).map_err(Clone::clone))
    }
}

pub struct Before {
    camera: Camera,
    asks: Sender<PathBuf>,
    saved: Receiver<Saved>,
    /// Upright, for phones.
    pub tall: bool,
}

impl Before {
    pub fn new(gl: Gl, tall: bool, sound: Receiver<Sound>) -> std::io::Result<Self> {
        let (camera, desk) = Camera::new(gl, if tall { [1080.0, 1920.0] } else { [1920.0, 1080.0] })?;
        let (asks, asked) = channel();
        let (tell, saved) = channel();
        std::thread::Builder::new().name("before".into()).spawn(move || {
            if let Err(why) = keep(&desk, &sound, &asked, &tell) {
                let _ = tell.send(Saved { place: Err(why), silent: false });
            }
        })?;
        Ok(Self { camera, asks, saved, tall })
    }

    pub fn take(&mut self, from: Option<glow::Framebuffer>, size: [i32; 2], now: Instant) {
        self.camera.take(from, size, now);
    }

    /// Seconds that can be saved now.
    pub fn kept(&self, now: Instant) -> f64 {
        self.camera.since(now).min(KEPT)
    }

    /// `place` is the folder and the name without its ending.
    pub fn save(&mut self, place: PathBuf) {
        self.camera.arrive(true);
        let _ = self.asks.send(place);
    }

    pub fn saved(&self) -> Option<Saved> {
        self.saved.try_recv().ok()
    }
}

/// The parts that make up the last seconds, oldest first. They have to follow each other, and not be long gone.
fn last(parts: &VecDeque<Part>, now: f64) -> Vec<Part> {
    let mut all: Vec<Part> = vec![];
    let mut long = 0.0;
    for part in parts.iter().rev() {
        let follows = all.last().is_none_or(|next| next.from - (part.from + part.long) < GAP);
        if long >= KEPT || !follows || now - part.from > OLD {
            break;
        }
        long += part.long;
        all.push(part.clone());
    }
    all.reverse();
    all
}

#[cfg(windows)]
fn keep(Desk { shots, back, wake, size }: &Desk, sound: &Receiver<Sound>, asked: &Receiver<PathBuf>, tell: &Sender<Saved>) -> Result<(), String> {
    let mut parts: VecDeque<Part> = VecDeque::new();
    let mut heard: VecDeque<Sound> = VecDeque::new();
    let mut spare = Writer::new(*size, back, Some(wake.clone()))?;
    // What is being written, when it began and when it ends so far. A part lasts until the next one, or sound and picture
    // would drift apart.
    let mut open: Option<(Writer, f64, f64)> = None;
    let mut first: Option<Instant> = None;
    // Letting go of a writer finishes its video.
    let close = |open: &mut Option<(Writer, f64, f64)>, parts: &mut VecDeque<Part>| {
        if let Some((writer, from, end)) = open.take() {
            parts.push_back(Part { from, long: end - from, bytes: writer.bytes });
            while parts.len() > (KEPT / PART) as usize + 2 {
                parts.pop_front();
            }
        }
    };
    loop {
        match shots.recv_timeout(Duration::from_millis(100)) {
            Ok(Shot { began, at, dots }) => {
                first = Some(began);
                if let Some((_, from, end)) = &mut open {
                    let follows = at - *end < GAP;
                    if follows {
                        *end = at;
                    }
                    if at - *from >= PART - 0.5 / PACE || !follows {
                        close(&mut open, &mut parts);
                    }
                }
                if open.is_none() {
                    open = Some((std::mem::replace(&mut spare, Writer::new(*size, back, None)?), at, at));
                }
                if let Some((writer, from, end)) = &mut open {
                    if writer.pictures.send((at - *from, dots)).is_err() {
                        writer.fault()?;
                    }
                    *end = at + 1.0 / PACE;
                }
            }
            Err(RecvTimeoutError::Timeout) => spare.fault()?,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        heard.extend(sound.try_iter());
        while heard.front().is_some_and(|sound| sound.at.elapsed().as_secs_f64() > OLD + PART) {
            heard.pop_front();
        }
        for place in asked.try_iter() {
            close(&mut open, &mut parts);
            let now = first.map_or(0.0, |first| first.elapsed().as_secs_f64());
            let (all, heard, tell) = (last(&parts, now), heard.iter().map(copy).collect::<Vec<_>>(), tell.clone());
            // Joining takes a moment, and in the meantime the next moment has begun.
            let joined = std::thread::Builder::new().name("saving".into()).spawn(move || {
                let _ = tell.send(join(&all, first, &heard, &place));
            });
            joined.map_err(|error| error.to_string())?;
        }
    }
}

#[cfg(not(windows))]
fn keep(_: &Desk, _: &Receiver<Sound>, _: &Receiver<PathBuf>, _: &Sender<Saved>) -> Result<(), String> {
    Err("not here yet".into())
}

#[cfg(windows)]
fn copy(sound: &Sound) -> Sound {
    Sound { at: sound.at, rate: sound.rate, frames: sound.frames.clone() }
}

#[cfg(windows)]
fn join(parts: &[Part], began: Option<Instant>, heard: &[Sound], place: &std::path::Path) -> Saved {
    let (Some(began), Some(first), Some(last)) = (began, parts.first(), parts.last()) else {
        return Saved { place: Err(NOTHING.into()), silent: true };
    };
    let track = track(began + Duration::from_secs_f64(first.from), last.from + last.long - first.from, heard);
    // The newest part may still be on its way.
    let all: Result<Vec<_>, String> = parts.iter().map(|part| part.bytes.wait().clone().map(|bytes| (bytes, part.long))).collect();
    let all = match all {
        Ok(all) => all,
        Err(why) => return Saved { place: Err(why), silent: true },
    };
    let sound = track.as_ref().map(|track| (track.frames.as_slice(), Track::RATE));
    let place = settle("before", place, |file| super::clip::platform::join(&all, sound, file).map_err(|error| error.to_string()));
    Saved { place, silent: track.is_none() }
}

/// There was no picture yet.
pub const NOTHING: &str = "nothing yet";

/// The sound of so many seconds from `began` on, if there was any.
fn track(began: Instant, seconds: f64, heard: &[Sound]) -> Option<Track> {
    let end = began + Duration::from_secs_f64(seconds);
    let mut track = Track::new();
    for sound in heard {
        let long = Duration::from_secs_f64(sound.frames.len() as f64 / f64::from(sound.rate));
        if sound.at > began && sound.at < end + long {
            track.take(sound, began);
        }
    }
    let any = track.frames.iter().flatten().any(|value| value.abs() > 0.001);
    track.close(seconds);
    any.then_some(track)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(from: f64, long: f64) -> Part {
        Part { from, long, bytes: Bytes::default() }
    }

    #[test]
    fn it_saves_half_a_minute_and_nothing_from_long_ago() {
        let all: VecDeque<_> = (0..8).map(|i| part(f64::from(i) * 5.0, 5.0)).collect();
        let saved = last(&all, 40.0);
        assert_eq!((saved.len(), saved[0].from), (6, 10.0));
        // Before the gap it was something else.
        let all: VecDeque<_> = [part(0.0, 5.0), part(30.0, 5.0), part(35.0, 2.0)].into();
        assert_eq!(last(&all, 37.0).len(), 2);
        assert!(last(&all, 300.0).is_empty());
    }

    #[test]
    fn sound_runs_on_over_the_seams() {
        let began = Instant::now();
        let piece = |i: u32| Sound { at: began + Duration::from_millis(u64::from(i) * 100 + 70), rate: 48_000, frames: vec![[0.5; 2]; 4_800] };
        let heard: Vec<_> = (0..120).map(piece).collect();
        let track = track(began + Duration::from_secs(2), 8.0, &heard).unwrap();
        assert_eq!(track.frames.len(), 8 * 48_000);
        // It comes up once and goes down once, and never in between.
        assert!(track.frames[400..7 * 48_000].iter().all(|frame| frame[0] == 0.5));
        assert!(super::track(began, 1.0, &[]).is_none());
    }
}
