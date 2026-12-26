//! Turns sound into what the stage reads: how loud every pitch is, where the beats are, how fast it goes.

use crate::beat::{Rise, Tempo, Tracker};
use crate::fourier::Analyser;
use stage::Frame;

const BANDS: usize = 64;
const LOW: f64 = 40.0;
const HIGH: f64 = 14_000.0;
/// The most samples it ever looks back at the usual rates.
pub const LONGEST: usize = 4096;
/// Anything quieter is silence.
const SILENCE: f64 = 0.0005;

/// The last samples of a sound, left and right, however they come in.
#[derive(Clone)]
pub struct Tail {
    left: Vec<f32>,
    right: Vec<f32>,
    at: usize,
    /// How many samples ever came in.
    pub count: u64,
    /// How often it was forgotten.
    begun: u32,
}

impl Tail {
    pub fn new(size: usize) -> Self {
        Self { left: vec![0.0; size], right: vec![0.0; size], at: 0, count: 0, begun: 0 }
    }

    pub fn push(&mut self, left: f32, right: f32) {
        self.left[self.at] = left;
        self.right[self.at] = right;
        self.at = (self.at + 1) % self.left.len();
        self.count += 1;
    }

    /// Pairs of left and right.
    pub fn extend(&mut self, pairs: &[f32]) {
        for pair in pairs.chunks_exact(2) {
            self.push(pair[0], pair[1]);
        }
    }

    /// Everything that came into `other` since the last time. So whoever looks at a sound keeps the other from waiting
    /// for no longer than it takes to copy what is new.
    pub fn catch_up(&mut self, other: &Self) {
        let fresh = other.count.wrapping_sub(self.count);
        if other.begun != self.begun || fresh > self.left.len().min(other.left.len()) as u64 {
            self.clone_from(other);
            return;
        }
        for by in (0..fresh as usize).rev() {
            self.push(other.left(by) as f32, other.right(by) as f32);
        }
    }

    /// For a sound that is not handed over and can only be looked at: `left` and `right` are the last moments of it, and
    /// about so many of them should be new. Browsers are a little off with that, by whole blocks, so what was heard last
    /// is looked for in there, and what comes after it is new.
    pub fn follow(&mut self, left: &[f32], right: &[f32], about: usize) {
        const BLOCK: usize = 128;
        const MARK: usize = 24;
        let size = left.len().min(right.len());
        let known = |fresh: usize| {
            fresh + MARK <= size
                && (0..MARK).all(|by| {
                    let at = size - 1 - fresh - by;
                    f64::from(left[at]) == self.left(by) && f64::from(right[at]) == self.right(by)
                })
        };
        let near = (0..=16).flat_map(|blocks| [about.checked_sub(blocks * BLOCK), Some(about + blocks * BLOCK)]).flatten();
        let fresh = near.into_iter().find(|fresh| known(*fresh)).unwrap_or(about.min(size));
        for at in size - fresh..size {
            self.push(left[at], right[at]);
        }
    }

    pub fn forget(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.begun += 1;
    }

    /// The sample so many from the end, 0 for the newest.
    fn back(side: &[f32], at: usize, by: usize) -> f64 {
        f64::from(side[(at + side.len() - 1 - by) % side.len()])
    }
    fn left(&self, by: usize) -> f64 {
        Self::back(&self.left, self.at, by)
    }
    fn right(&self, by: usize) -> f64 {
        Self::back(&self.right, self.at, by)
    }
    pub(crate) fn both(&self, by: usize) -> f64 {
        (self.left(by) + self.right(by)) * 0.5
    }

    /// How many samples it remembers.
    pub fn holds(&self) -> usize {
        self.left.len()
    }

    /// Fills in the shape of the last `count` samples.
    pub(crate) fn draw(&self, frame: &mut Frame, count: usize) {
        let stride = count / frame.wave.len();
        for i in 0..frame.wave.len() {
            frame.wave[i] = self.both(count - 1 - i * stride) as f32;
            frame.left[i] = self.left(frame.left.len() - 1 - i) as f32;
            frame.right[i] = self.right(frame.right.len() - 1 - i) as f32;
        }
    }
}

pub struct Hearing {
    rate: f64,
    /// For beats, for pitches, and for how loud the whole is.
    sharp: Analyser,
    fine: Analyser,
    coarse: Analyser,
    edges: [f64; BANDS + 1],
    rise: Rise,
    tracker: Tracker,
    spectrum: [f64; BANDS],
    levels: [f64; 4],
    beats: i64,
    last_beat: f64,
    tempo: Option<Tempo>,
}

impl Hearing {
    pub fn new(rate: f64) -> Self {
        // Pitches stay as finely told apart on a device that runs faster.
        let more = 1 << (rate / 48_000.0).log2().round().max(0.0) as usize;
        let fine = Analyser::new(LONGEST * more, 0.55);
        let each = rate / fine.size() as f64;
        Self {
            edges: std::array::from_fn(|i| (LOW * (HIGH / LOW).powf(i as f64 / BANDS as f64) / each).min(fine.size() as f64 / 2.0 - 1.0)),
            sharp: Analyser::new(1024 * more, 0.0),
            coarse: Analyser::new(1024 * more, 0.85),
            fine,
            rate,
            rise: Rise::default(),
            tracker: Tracker::default(),
            spectrum: [0.0; BANDS],
            levels: [0.0; 4],
            beats: 0,
            last_beat: f64::NEG_INFINITY,
            tempo: None,
        }
    }

    /// How many samples a [`Tail`] for it must hold.
    pub fn needs(&self) -> usize {
        self.fine.size()
    }

    pub fn tempo(&self) -> Option<Tempo> {
        self.tempo
    }

    /// Another song, or another place to listen to.
    pub fn forget(&mut self) {
        self.rise.forget();
        self.tracker = Tracker::default();
        self.tempo = None;
        self.last_beat = f64::NEG_INFINITY;
    }

    /// Fills in what is sounding at the end of `tail`. `now` is in milliseconds.
    pub fn read(&mut self, tail: &Tail, frame: &mut Frame, now: f64) {
        let count = self.sharp.size();
        self.sharp.look(|i| tail.both(count - 1 - i));
        let rise = self.rise.look(&self.sharp.decibels, self.rate / count as f64);
        frame.beat = self.tracker.push(rise, now / 1000.0);
        if frame.beat {
            self.beats += 1;
            self.last_beat = now;
        }
        frame.beats = self.beats;
        self.tempo = self.tracker.tempo(now / 1000.0);
        frame.bpm = self.tempo.map_or(0.0, |tempo| tempo.bpm);

        let (mut peak, mut power) = (0.0f64, 0.0);
        for i in 0..count {
            let value = tail.both(i);
            peak = peak.max(value.abs());
            power += value * value;
        }
        // It can be truly silent while what was heard last still rings on.
        let audible = peak >= SILENCE;
        let stride = count / frame.wave.len();
        if audible {
            let long = self.fine.size();
            self.fine.look(|i| tail.both(long - 1 - i));
            self.coarse.look(|i| tail.both(count - 1 - i));
            for i in 0..frame.wave.len() {
                let by = count - 1 - i * stride;
                frame.wave[i] = tail.both(by) as f32;
                frame.left[i] = tail.left(frame.left.len() - 1 - i) as f32;
                frame.right[i] = tail.right(frame.right.len() - 1 - i) as f32;
            }
        } else {
            for side in [&mut frame.wave, &mut frame.left, &mut frame.right] {
                side.fill(0.0);
            }
        }

        let step = if frame.dt > 0.0 { frame.dt.min(0.1) } else { 1.0 / 60.0 };
        let part = |seconds: f64| 1.0 - (-step / seconds).exp();
        for band in 0..BANDS {
            let aim = if audible { self.band(band) } else { 0.0 };
            let value = &mut self.spectrum[band];
            *value += (aim - *value) * part(if aim > *value { 0.018 } else { 0.16 });
            frame.spectrum[band] = *value as f32;
        }
        let mean = |from: usize, to: usize| {
            if audible {
                (from..to).map(|bin| self.coarse.byte(bin)).sum::<f64>() / (to - from) as f64 / 255.0
            } else {
                0.0
            }
        };
        let aims = [mean(0, 24), mean(24, 128), mean(128, 384), ((power / count as f64).sqrt() * 2.6).clamp(0.0, 1.0)];
        for (value, aim) in self.levels.iter_mut().zip(aims) {
            *value += (aim - *value) * part(if aim > *value { 0.012 } else { 0.12 });
        }
        [frame.bass, frame.mid, frame.treble, frame.level] = self.levels;
        frame.kick = if audible { (-(now - self.last_beat) / 170.0).exp() } else { 0.0 };
    }

    /// The loudest pitch in a band, lifted three and a half decibels an octave so that hats stand as tall as kicks.
    fn band(&self, band: usize) -> f64 {
        let bins = &self.fine.decibels;
        let (from, to) = (self.edges[band], self.edges[band + 1]);
        let peak = if to - from < 1.0 {
            // Low bands are narrower than one pitch of the look, so read between the two nearest.
            let middle = (from + to) / 2.0;
            let low = middle.floor() as usize;
            let (a, b) = (f64::from(bins[low]), f64::from(bins[low + 1]));
            a + (b - a) * (middle - low as f64)
        } else {
            f64::from(bins[from.floor() as usize..=to.floor() as usize].iter().copied().fold(f32::NEG_INFINITY, f32::max))
        };
        if !peak.is_finite() {
            return 0.0;
        }
        let octave = band as f64 / BANDS as f64 * (HIGH / LOW).log2();
        ((peak + octave * 3.5 + 78.0) / 62.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fourier::tone;

    fn hear(seconds: f64, sound: impl Fn(f64) -> f64) -> (Frame, Vec<i64>) {
        const RATE: f64 = 48_000.0;
        let mut hearing = Hearing::new(RATE);
        let mut tail = Tail::new(hearing.needs());
        let mut frame = Frame { dt: 1.0 / 60.0, ..Frame::default() };
        let mut beats = vec![];
        for picture in 0..(seconds * 60.0) as i64 {
            for i in 0..800 {
                let value = sound((picture * 800 + i) as f64 / RATE) as f32;
                tail.push(value, value);
            }
            hearing.read(&tail, &mut frame, picture as f64 * 1000.0 / 60.0);
            if frame.beat {
                beats.push(picture);
            }
        }
        (frame, beats)
    }

    #[test]
    fn whoever_looks_catches_up_with_what_came_in() {
        let (mut sound, mut mine) = (Tail::new(64), Tail::new(64));
        let same = |a: &Tail, b: &Tail| (0..64).all(|by| a.left(by) == b.left(by) && a.right(by) == b.right(by)) && a.count == b.count;
        for (n, many) in [10, 0, 50, 64, 200, 3].into_iter().enumerate() {
            (0..many).for_each(|i| sound.push((n * 1000 + i) as f32, -(i as f32)));
            mine.catch_up(&sound);
            assert!(same(&sound, &mine), "after {many}");
        }
        sound.forget();
        mine.catch_up(&sound);
        assert!(same(&sound, &mine));
    }

    #[test]
    fn a_sound_that_is_only_looked_at_is_heard_once() {
        // A browser shows the last 4096 samples, and its clock is off by a block or three.
        let sound: Vec<f32> = (0..60_000).map(|i| (f64::from(i) * f64::from(i) * 0.001).sin() as f32).collect();
        let (mut tail, mut at) = (Tail::new(16_384), 4096);
        tail.follow(&sound[..at], &sound[..at], 4096);
        for (n, off) in [0i64, 128, -128, 384, 0, -256, 128].into_iter().cycle().take(60).enumerate() {
            let fresh = 128 * (4 + n % 5);
            at += fresh;
            tail.follow(&sound[at - 4096..at], &sound[at - 4096..at], (fresh as i64 + off).max(0) as usize);
            assert_eq!(tail.count, at as u64);
        }
        assert!((0..16_384).all(|by| tail.left(by) == f64::from(sound[at - 1 - by])));
        // Silence is alike everywhere: then the clock is all there is.
        let still = [0.0; 4096];
        tail.follow(&still, &still, 4096);
        tail.follow(&still, &still, 800);
        assert_eq!(tail.count, at as u64 + 4896);
    }

    #[test]
    fn a_note_lights_its_own_band() {
        let note = tone(1000.0, 1.0);
        let (frame, _) = hear(1.0, |t| (t * 1000.0 * std::f64::consts::TAU).sin() * 0.3 + note(0));
        let loudest = (0..64).max_by(|a, b| frame.spectrum[*a].total_cmp(&frame.spectrum[*b])).unwrap_or_default();
        let hertz = LOW * (HIGH / LOW).powf((loudest as f64 + 0.5) / 64.0);
        assert!((hertz / 1000.0).log2().abs() < 0.15, "{hertz} Hz");
        assert!(frame.spectrum[5] < 0.05);
    }

    #[test]
    fn silence_is_silent() {
        let (frame, beats) = hear(1.0, |_| 0.0);
        assert!(frame.spectrum.iter().all(|value| *value == 0.0) && beats.is_empty());
        assert_eq!([frame.bass, frame.level, frame.kick], [0.0; 3]);
    }

    #[test]
    fn kicks_are_beats() {
        let kick = |t: f64| ((t % 0.5) * 60.0 * std::f64::consts::TAU).sin() * (-(t % 0.5) * 14.0).exp() * 0.8;
        let (frame, beats) = hear(12.0, kick);
        assert!((21..=24).contains(&beats.len()), "{} beats", beats.len());
        assert_eq!(frame.bpm, 120.0);
        // Every one of them falls within two pictures of the kick.
        assert!(beats.iter().all(|picture| picture % 30 <= 3), "{beats:?}");
    }
}
