//! Plays songs through the browser. Sound is handed over a little ahead, each piece to begin where the one before it
//! ends, and the browser's own clock says which of it has been heard.

use super::crew;
use super::js::{self, list};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use studio::survey::Shape;
use studio::tail::Tail;
use wasm_bindgen::JsValue;
use web_sys::{AudioBufferSourceNode, AudioContext, AudioContextOptions, AudioContextState, GainNode, MediaStream, MediaStreamAudioDestinationNode};

/// How far ahead sound is handed over, in seconds. Longer while nobody sees the page, because a browser lets a page like
/// that think less often.
const ROOM: f64 = 0.45;
const LONG_ROOM: f64 = 2.5;
/// How much is handed over at once.
const PIECE: f64 = 0.1;
/// How long starting and stopping take, so that neither clicks.
const FADE: f64 = 0.012;

fn open<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A song that is being unwound beside the page.
pub struct Supply {
    which: u32,
    pub rate: u32,
    ring: Mutex<Ring>,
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
    /// Counts the jumps: what was sent before one belongs to another place.
    turn: u32,
    /// Everything stays here, so going back needs no unwinding.
    keeps: bool,
    /// Up to where the other side knows that it was heard.
    told: u64,
}

impl Supply {
    pub fn new(which: u32, rate: u32, said: f64, keeps: bool) -> Arc<Self> {
        let ring = Ring { frames: VecDeque::new(), start: 0, over: false, turn: 0, keeps, told: 0 };
        Arc::new(Self { which, rate, ring: Mutex::new(ring), shape: Mutex::new(None), said })
    }

    pub fn seconds(&self) -> f64 {
        open(&self.shape).as_ref().map_or(self.said, |shape| shape.seconds)
    }

    /// Nobody wants it any more.
    pub fn drop_it(&self) {
        crew::forget(self.which);
    }

    pub fn fill(&self, turn: u32, sound: &[f32]) {
        let mut ring = open(&self.ring);
        if ring.turn == turn {
            ring.frames.extend(sound.as_chunks::<2>().0);
        }
    }

    pub fn end(&self, turn: u32) {
        let mut ring = open(&self.ring);
        ring.over |= ring.turn == turn;
    }

    pub fn learn(&self, shape: Shape) {
        *open(&self.shape) = Some(Arc::new(shape));
    }

    /// Goes to a frame.
    fn jump(&self, to: u64) {
        let mut ring = open(&self.ring);
        if ring.keeps || ring.start == to {
            return;
        }
        ring.turn += 1;
        ring.frames.clear();
        (ring.start, ring.told, ring.over) = (to, to, false);
        crew::ask(list(["jump".into(), self.which.into(), ring.turn.into(), (to as f64).into()]));
    }

    /// Up to `count` frames from `at` on, and whether they are the last ones.
    fn take(&self, at: u64, count: usize) -> (Vec<[f32; 2]>, bool) {
        let mut ring = open(&self.ring);
        let from = at.wrapping_sub(ring.start) as usize;
        if at < ring.start || from > ring.frames.len() {
            return (vec![], false);
        }
        let to = (from + count).min(ring.frames.len());
        let frames = ring.frames.range(from..to).copied().collect();
        let over = ring.over && to == ring.frames.len();
        if !ring.keeps {
            ring.frames.drain(..to);
            ring.start += to as u64;
            if ring.start - ring.told > u64::from(self.rate) / 4 {
                ring.told = ring.start;
                crew::ask(list(["heard".into(), self.which.into(), (ring.start as f64).into()]));
            }
        }
        (frames, over)
    }
}

/// The browser's sound, at the speed of one song.
struct Speakers {
    context: AudioContext,
    /// What plays between two jumps. It fades by itself, so that a jump does not click.
    take: GainNode,
    /// How loud it is.
    loud: GainNode,
    pieces: VecDeque<(AudioBufferSourceNode, f64)>,
    /// When the next piece begins, on the clock of the context.
    next: f64,
    clip: Option<MediaStreamAudioDestinationNode>,
}

impl Speakers {
    fn new(rate: u32) -> Result<Self, JsValue> {
        let how = AudioContextOptions::new();
        how.set_sample_rate(rate as f32);
        // Long enough that a busy page does not make it stutter.
        js::set(&how, "latencyHint", "playback");
        let context = AudioContext::new_with_context_options(&how)?;
        let (take, loud) = (context.create_gain()?, context.create_gain()?);
        take.connect_with_audio_node(&loud)?;
        loud.connect_with_audio_node(&context.destination())?;
        loud.gain().set_value(0.0);
        Ok(Self { context, take, loud, pieces: VecDeque::new(), next: 0.0, clip: None })
    }

    /// Up to which moment sound has reached the ear.
    fn heard(&self) -> f64 {
        let late = js::number(&js::get(&self.context, "outputLatency"));
        self.context.current_time() - if late.is_finite() { late.min(0.5) } else { 0.0 }
    }

    fn write(&mut self, frames: &[[f32; 2]], rate: f32) -> Result<(), JsValue> {
        let buffer = self.context.create_buffer(2, frames.len() as u32, rate)?;
        for side in 0..2 {
            let alone: Vec<f32> = frames.iter().map(|frame| frame[side]).collect();
            buffer.copy_to_channel(&alone, side as i32)?;
        }
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        source.connect_with_audio_node(&self.take)?;
        source.start_with_when(self.next)?;
        self.next += frames.len() as f64 / f64::from(rate);
        self.pieces.push_back((source, self.next));
        Ok(())
    }

    /// Forgets what waits in there.
    fn flush(&mut self) -> Result<(), JsValue> {
        let now = self.context.current_time();
        self.take.gain().set_target_at_time(0.0, now, FADE / 4.0)?;
        for (source, _) in self.pieces.drain(..) {
            #[expect(deprecated, reason = "the same thing under its other name needs a cast")]
            let _ = source.stop_with_when(now + FADE);
        }
        self.take = self.context.create_gain()?;
        self.take.gain().set_value_at_time(0.0, now)?;
        self.take.gain().linear_ramp_to_value_at_time(1.0, now + FADE * 2.0)?;
        self.take.connect_with_audio_node(&self.loud)?;
        if let Some(clip) = &self.clip {
            self.take.connect_with_audio_node(clip)?;
        }
        self.next = now + FADE;
        Ok(())
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        let _ = self.context.close();
    }
}

struct Desk {
    supply: Option<Arc<Supply>>,
    speakers: Option<Speakers>,
    playing: bool,
    volume: f64,
    /// The next frame to hand over.
    at: u64,
    /// Handed over and not heard yet.
    waiting: VecDeque<[f32; 2]>,
    /// When it has faded out far enough to stop the clock.
    stops: Option<f64>,
    /// The last frame was handed over.
    over: bool,
    ended: bool,
}

impl Desk {
    /// Starts the clock if it should run and the browser still waits for somebody to touch the page.
    fn rouse(&self) {
        if let Some(speakers) = self.speakers.as_ref().filter(|speakers| self.playing && speakers.context.state() == AudioContextState::Suspended) {
            let _ = speakers.context.resume();
        }
    }
}

pub struct Player {
    tail: Arc<Mutex<Tail>>,
    desk: Rc<RefCell<Desk>>,
}

impl Player {
    /// What is heard goes into `tail` as it leaves the speakers.
    pub fn new(tail: Arc<Mutex<Tail>>) -> Self {
        let desk = Desk { supply: None, speakers: None, playing: false, volume: 0.8, at: 0, waiting: VecDeque::new(), stops: None, over: false, ended: false };
        let desk = Rc::new(RefCell::new(desk));
        // Safari only starts the sound inside a press, and a song that was just picked is ready a moment after it. So the
        // next one starts it, wherever it is.
        for name in ["pointerup", "keydown"] {
            let desk = desk.clone();
            js::on(&js::document(), name, move |_: web_sys::Event| {
                if let Ok(desk) = desk.try_borrow() {
                    desk.rouse();
                }
            });
        }
        Self { tail, desk }
    }

    /// Puts another song on, or none.
    pub fn load(&self, supply: Option<Arc<Supply>>, play: bool) {
        {
            let desk = &mut *self.desk.borrow_mut();
            if let Some(old) = std::mem::replace(&mut desk.supply, supply) {
                old.drop_it();
            }
            // Songs of another speed need another clock.
            let rate = desk.supply.as_ref().map(|supply| supply.rate as f32);
            if rate.is_some() && desk.speakers.as_ref().map(|speakers| speakers.context.sample_rate()) != rate {
                desk.speakers = None;
            }
        }
        self.go_to(0);
        self.play(play);
    }

    pub fn supply(&self) -> Option<Arc<Supply>> {
        self.desk.borrow().supply.clone()
    }

    fn go_to(&self, frame: u64) {
        let desk = &mut *self.desk.borrow_mut();
        if let Some(speakers) = &mut desk.speakers {
            let _ = speakers.flush();
        }
        desk.waiting.clear();
        (desk.at, desk.over, desk.ended) = (frame, false, false);
        if let Some(supply) = &desk.supply {
            supply.jump(frame);
        }
    }

    pub fn play(&self, on: bool) {
        if on && self.desk.borrow().ended {
            self.go_to(0);
        }
        let desk = &mut *self.desk.borrow_mut();
        desk.playing = on && desk.supply.is_some();
        if desk.playing {
            if let (None, Some(supply)) = (&desk.speakers, &desk.supply) {
                desk.speakers = Speakers::new(supply.rate).ok();
            }
        }
        let Some(speakers) = &desk.speakers else { return };
        let now = speakers.context.current_time();
        if desk.playing {
            desk.stops = None;
            let _ = speakers.context.resume();
        } else if desk.stops.is_none() {
            desk.stops = Some(now + FADE * 3.0);
        }
        let _ = speakers.loud.gain().cancel_scheduled_values(now);
        let _ = speakers.loud.gain().set_target_at_time(if desk.playing { level(desk.volume) } else { 0.0 }, now, FADE / 2.0);
    }

    pub fn playing(&self) -> bool {
        self.desk.borrow().playing
    }

    pub fn seek(&self, seconds: f64) {
        let Some(supply) = self.supply() else { return };
        self.go_to((seconds.clamp(0.0, (supply.seconds() - 0.05).max(0.0)) * f64::from(supply.rate)) as u64);
    }

    pub fn volume(&self, volume: f64) {
        let desk = &mut *self.desk.borrow_mut();
        if desk.volume != volume {
            desk.volume = volume;
            if let Some(speakers) = desk.speakers.as_ref().filter(|_| desk.playing) {
                let _ = speakers.loud.gain().set_target_at_time(level(volume), speakers.context.current_time(), FADE);
            }
        }
    }

    /// The song as it is, however loud it is played, for a recorder.
    pub fn record(&self) -> Option<MediaStream> {
        let desk = &mut *self.desk.borrow_mut();
        let speakers = desk.speakers.as_mut()?;
        if speakers.clip.is_none() {
            let clip = speakers.context.create_media_stream_destination().ok()?;
            speakers.take.connect_with_audio_node(&clip).ok()?;
            speakers.clip = Some(clip);
        }
        speakers.clip.as_ref().map(MediaStreamAudioDestinationNode::stream)
    }

    /// Where the song is, in seconds.
    pub fn position(&self) -> f64 {
        let desk = self.desk.borrow();
        let Some(supply) = &desk.supply else { return 0.0 };
        desk.at.saturating_sub(desk.waiting.len() as u64) as f64 / f64::from(supply.rate)
    }

    /// True once for every song that came to its end.
    pub fn ended(&self) -> bool {
        let mut desk = self.desk.borrow_mut();
        desk.ended && std::mem::take(&mut desk.playing)
    }

    /// The browser has speakers, or plays into nothing; it doesn't say which.
    pub fn mute(&self) -> bool {
        false
    }

    /// As often as possible: hands over what comes next, and passes on what was heard since the last time.
    pub fn tend(&self, seen: bool) {
        let desk = &mut *self.desk.borrow_mut();
        let (Some(supply), Some(speakers)) = (&desk.supply, &mut desk.speakers) else { return };
        let rate = f64::from(supply.rate);
        let now = speakers.context.current_time();
        if desk.stops.is_some_and(|stops| now >= stops) {
            desk.stops = None;
            let _ = speakers.context.suspend();
        }
        if desk.playing && speakers.context.state() == AudioContextState::Running {
            if speakers.next < now + 0.005 {
                // It ran dry, or begins.
                speakers.next = now + 0.03;
            }
            let room = if seen { ROOM } else { LONG_ROOM };
            while !desk.over && speakers.next < now + room {
                let (frames, over) = supply.take(desk.at, (PIECE * rate) as usize);
                desk.over = over;
                if frames.is_empty() || speakers.write(&frames, supply.rate as f32).is_err() {
                    break;
                }
                desk.at += frames.len() as u64;
                desk.waiting.extend(frames);
            }
        }
        let heard = speakers.heard();
        while speakers.pieces.front().is_some_and(|(_, ends)| *ends < now) {
            speakers.pieces.pop_front();
        }
        let left = ((speakers.next - heard).max(0.0) * rate) as usize;
        let count = desk.waiting.len().saturating_sub(left);
        if count > 0 {
            let mut tail = open(&self.tail);
            desk.waiting.drain(..count).for_each(|[left, right]| tail.push(left, right));
        }
        if desk.over && desk.waiting.is_empty() && desk.playing && !desk.ended {
            desk.ended = true;
        }
    }
}

/// Loudness is heard in steps that multiply, so half way up should sound half as loud.
fn level(volume: f64) -> f32 {
    (volume.clamp(0.0, 1.0).powi(2)) as f32
}
