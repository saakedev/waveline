//! Feels the whole of the music as it goes by: how loud it is meant to be, every pitch, what is struck, and where the
//! beat is. It runs on the clock of the sound and not of the screen, in steps of a two-hundredth of a second, so a slow
//! screen and a fast one see the same song. After it was made it asks for no more memory.

mod looks;
mod loud;
mod pulse;
mod strikes;
#[cfg(test)]
mod tests;

use crate::tail::Tail;
use looks::{Look, Ring, Thin};
use loud::{Loud, PARTS};
use pulse::Pulse;
use stage::Frame;
use std::ops::Range;
use strikes::{Strikes, BASS, HAT, KICK, KINDS, SNARE, TUNE};
pub use strikes::{FELT, MIDDLE};

const BANDS: usize = 64;
const LOW: f64 = 40.0;
const HIGH: f64 = 14_000.0;
/// Steps a second.
const STEPS: f64 = 200.0;
/// Up to here the deep look says which pitch it is.
const DEEP: f64 = 260.0;

pub struct Feeler {
    rate: f64,
    hop: usize,
    /// Seconds for one step.
    step: f64,
    ring: Ring,
    low: Ring,
    thin: Thin,
    sub: Thin,
    power: f64,
    follow: f64,
    skip: f64,
    quick: Look,
    /// The shortest of all, for what is there only for a moment.
    snap: Look,
    /// The short look again, for how loud it is, letting go slowly.
    soft: Vec<f32>,
    long: Look,
    deep: Look,
    ears: Vec<f32>,
    loud: Loud,
    strikes: Strikes,
    pulse: Pulse,
    /// How many samples of the tail were heard, how many wait for the next step, and how many steps there were.
    heard: u64,
    waiting: usize,
    steps: u64,
    /// When the last sound came in, in milliseconds.
    came: f64,
    struck: [(f64, f64); KINDS],
    novelty: f64,
    /// Beats a minute, as last told while something played.
    tempo: Option<f64>,
    best: f64,
    spectrum: [f64; BANDS],
    levels: [f64; 4],
    tonal: f64,
    beats: i64,
    beat: bool,
    last_beat: f64,
}

/// These bins of a look, or as many of them as it has: an old recording may end at four thousand hertz.
fn within(look: &[f32], bins: Range<usize>) -> &[f32] {
    &look[bins.start.min(look.len())..bins.end.min(look.len())]
}

impl Feeler {
    pub fn new(rate: f64) -> Self {
        let more = 1 << (rate / 48_000.0).log2().round().max(0.0) as usize;
        let hop = (rate / STEPS).round() as usize;
        let step = hop as f64 / rate;
        let (quick, skip) = (Look::new(1024 * more, 0.0), 8 * more);
        let each = rate / quick.size() as f64;
        // Thin cuts at 0.3 of the output rate. The bass stream is already
        // downsampled, so a second pass to 300 Hz is inexpensive.
        let low_rate = rate / skip as f64;
        let stride = (low_rate / 300.0).round().max(1.0) as usize;
        let long = Look::new(4096 * more, (-2.0 * step / 0.022).exp());
        let deep = Look::new(1024, 0.0);
        let snap = Look::new(256 * more, 0.0);
        Self {
            ring: Ring::new(long.size()),
            low: Ring::new(deep.size()),
            thin: Thin::new(rate, skip),
            sub: Thin::new(low_rate, stride),
            power: 0.0,
            follow: 1.0 - (-(stride as f64) / (low_rate * 0.012)).exp(),
            skip: skip as f64,
            soft: vec![0.0; quick.size() / 2],
            // Ears hear little of the lowest and highest, and most of what a voice says.
            ears: (0..quick.size() / 2).map(|bin| weigh(bin as f64 * each) as f32).collect(),
            strikes: Strikes::new([each, rate / snap.size() as f64, rate / long.size() as f64, rate / skip as f64 / deep.size() as f64]),
            loud: Loud::default(),
            pulse: Pulse::default(),
            heard: 0,
            waiting: 0,
            steps: 0,
            came: f64::NEG_INFINITY,
            struck: [(f64::NEG_INFINITY, 0.0); KINDS],
            novelty: 0.0,
            tempo: None,
            best: 0.0,
            spectrum: [0.0; BANDS],
            levels: [0.0; 4],
            tonal: 0.0,
            beats: 0,
            beat: false,
            last_beat: f64::NEG_INFINITY,
            rate,
            hop,
            step,
            quick,
            snap,
            long,
            deep,
        }
    }

    /// How many samples a [`Tail`] for it must hold.
    pub fn needs(&self) -> usize {
        self.long.size()
    }

    /// Beats a minute. Whoever stops the music for a moment still knows how fast it went.
    pub fn tempo(&self) -> Option<f64> {
        self.tempo
    }

    /// Another song, or another place to listen to.
    pub fn forget(&mut self) {
        [&mut self.quick, &mut self.snap, &mut self.long, &mut self.deep].into_iter().for_each(Look::forget);
        [&mut self.ring, &mut self.low].into_iter().for_each(Ring::forget);
        self.power = 0.0;
        self.sub.forget();
        self.pulse.forget();
        self.strikes.forget();
        self.loud.forget();
        self.struck = [(f64::NEG_INFINITY, 0.0); KINDS];
        (self.novelty, self.best, self.tempo) = (0.0, 0.0, None);
    }

    /// Now, on the clock of the sound.
    fn clock(&self) -> f64 {
        self.steps as f64 * self.step
    }

    /// Fills in what is sounding at the end of `tail`. `now` is in milliseconds.
    pub fn read(&mut self, tail: &Tail, frame: &mut Frame, now: f64) {
        self.beat = false;
        let fresh = tail.count.wrapping_sub(self.heard);
        if fresh > 0 {
            // After a pause only what is still there can be heard.
            let fresh = fresh.min(tail.holds() as u64) as usize;
            for by in (0..fresh).rev() {
                self.take(tail.both(by) as f32);
            }
            (self.heard, self.came) = (tail.count, now);
        } else if now - self.came > 120.0 && self.came.is_finite() {
            // Where nothing plays, some computers hand over nothing instead of silence.
            let missing = ((now - self.came - 100.0) / 1000.0 * self.rate) as usize;
            (0..missing.min(self.needs())).for_each(|_| self.take(0.0));
            self.came = now - 100.0;
        }
        self.tell(tail, frame);
    }

    /// Everything that is weighed for what was struck, at every step of a sound, with its second. For whoever teaches it.
    pub fn study(&mut self, sound: impl Iterator<Item = f32>, mut each: impl FnMut(f64, &[f32; FELT])) {
        for value in sound {
            let before = self.steps;
            self.take(value);
            if self.steps != before {
                each(self.clock(), &self.strikes.felt);
            }
        }
    }

    fn take(&mut self, value: f32) {
        self.ring.push(value);
        if let Some(value) = self.thin.push(value) {
            self.low.push(value);
            if let Some(low) = self.sub.push(value) {
                self.power += (f64::from(low).powi(2) - self.power) * self.follow;
            }
        }
        self.waiting += 1;
        if self.waiting == self.hop {
            self.waiting = 0;
            self.step();
        }
    }

    fn step(&mut self) {
        self.steps += 1;
        self.quick.look(self.ring.last());
        self.snap.look(self.ring.last());
        let each = self.rate / self.quick.size() as f64;
        let keep = (-self.step / 0.09).exp() as f32;
        let (mut power, mut parts) = (0.0f32, [0.0f64; PARTS]);
        for (bin, (strong, soft)) in self.quick.strong.iter().zip(&mut self.soft).enumerate().skip(1) {
            *soft += (strong - *soft) * (1.0 - keep);
            power += strong * strong * self.ears[bin];
        }
        let edges = [40.0, 160.0, 450.0, 1200.0, 3000.0, 7000.0, 15_000.0].map(|hertz: f64| (hertz / each) as usize);
        for (part, pair) in parts.iter_mut().zip(edges.windows(2)) {
            *part = within(&self.quick.strong, pair[0].max(1)..pair[1]).iter().map(|value| f64::from(value * value)).sum();
        }
        self.loud.push(f64::from(power) / 2.0, parts, self.step);
        let gain = 10f64.powf(self.loud.missing() / 20.0) * if self.loud.is_silent() { 0.0 } else { 0.4 + 0.6 * self.loud.music };
        let clock = self.clock();
        if self.steps.is_multiple_of(2) {
            self.long.look(self.ring.last());
            self.deep.look(self.low.last());
            self.strikes.notes(&self.long.strong, &self.deep.strong, gain);
        }
        self.strikes.feel(&self.quick.strong, &self.snap.strong, gain, self.step);
        let mut struck = self.strikes.struck(self.step);
        if self.loud.music < 0.15 {
            struck = [None; KINDS];
        }
        for (kind, hard) in struck.into_iter().enumerate() {
            if let Some(hard) = hard {
                self.struck[kind] = (clock, hard);
            }
        }
        self.novelty = self.novelty.max(self.strikes.begins);
        if self.steps.is_multiple_of(2) {
            self.best = self.novelty.max(self.best * (-2.0 * self.step / 6.0).exp()).max(0.4);
            // What is struck counts for more than what only begins.
            let hit = |kind: usize| if clock - self.struck[kind].0 < 2.0 * self.step { self.struck[kind].1 } else { 0.0 };
            let act = (0.35 * (self.novelty / self.best).powi(2)).max(0.2 * hit(KICK)).max(0.3 * hit(SNARE));
            self.novelty = 0.0;
            if self.pulse.push(act) && self.loud.lately > 0.3 {
                self.on_beat(clock);
            }
            if !self.loud.is_silent() {
                self.tempo = self.pulse.tempo();
            }
        }
        // Nobody knows the beat yet: then a kick is one.
        if !self.pulse.is_sure() && struck[KICK].is_some() && clock - self.last_beat > 0.25 {
            self.on_beat(clock);
        }
    }

    fn on_beat(&mut self, clock: f64) {
        self.beat = true;
        self.beats += 1;
        self.last_beat = clock;
    }

    fn tell(&mut self, tail: &Tail, frame: &mut Frame) {
        let clock = self.clock() + self.waiting as f64 / self.rate;
        let silent = self.loud.is_silent();
        let missing = self.loud.missing();
        let shown = if silent { 0.0 } else { 0.35 + 0.65 * self.loud.music };
        let step = if frame.dt > 0.0 { frame.dt.min(0.1) } else { 1.0 / 60.0 };
        let part = |seconds: f64| 1.0 - (-step / seconds).exp();
        for band in 0..BANDS {
            let aim = if silent { 0.0 } else { self.band(band, missing) * shown };
            let value = &mut self.spectrum[band];
            *value += (aim - *value) * part(if aim > *value { 0.018 } else { 0.16 });
            frame.spectrum[band] = *value as f32;
        }
        let more = self.quick.size() / 1024;
        let mean = |from: usize, to: usize| {
            let bins = &self.soft[(from * more).max(1)..to * more];
            let sum: f64 = bins.iter().map(|value| ((20.0 * f64::from(value * 0.21 + 1e-9).log10() + missing + 100.0) / 70.0).clamp(0.0, 1.0)).sum();
            sum / bins.len() as f64 * shown
        };
        let count = 1024 * more;
        let power: f64 = (0..count).map(|by| tail.both(by).powi(2)).sum::<f64>() / count as f64;
        let gain = 10f64.powf(missing / 20.0);
        frame.sub = self.power.sqrt() * gain * shown;
        let level = (power.sqrt() * gain * 2.6).clamp(0.0, 1.0) * shown;
        let aims = if silent { [0.0; 4] } else { [mean(0, 24), mean(24, 128), mean(128, 384), level] };
        for (value, aim) in self.levels.iter_mut().zip(aims) {
            *value += (aim - *value) * part(if aim > *value { 0.012 } else { 0.12 });
        }
        [frame.bass, frame.mid, frame.treble, frame.level] = self.levels;
        let fall = |kind: usize, seconds: f64| {
            let (at, hard) = self.struck[kind];
            if silent {
                0.0
            } else {
                hard * (-(clock - at) / seconds).exp()
            }
        };
        // Where nobody drums, the beat itself is what the scenes knock to.
        let alone = ((clock - self.struck[KICK].0 - 1.2) / 0.8).clamp(0.0, 1.0);
        let pulse = if silent { 0.0 } else { 0.9 * alone * (-(clock - self.last_beat) / 0.17).exp() };
        frame.kick = fall(KICK, 0.17).max(pulse);
        frame.hits = stage::frame::Hits {
            low: fall(KICK, 0.17),
            mid: fall(SNARE, 0.15),
            high: fall(HAT, 0.07),
            bass: fall(BASS, 0.25),
            tune: fall(TUNE, 0.25),
            finger: None,
        };
        frame.knows_hits = true;
        frame.beat = self.beat;
        frame.beats = self.beats;
        frame.bpm = self.pulse.tempo().unwrap_or(0.0);
        (frame.phase, frame.sure) = self.pulse.phase();
        if silent || self.loud.lately < 0.3 {
            frame.sure = 0.0;
        }
        self.tonal += (if silent { 0.0 } else { self.notes() } - self.tonal) * part(0.3);
        frame.tonal = self.tonal;
        if silent {
            [&mut frame.wave, &mut frame.left, &mut frame.right].into_iter().for_each(|side| side.fill(0.0));
        } else {
            tail.draw(frame, count);
        }
    }

    /// How far single pitches stand out from what is between them. Noise is as strong everywhere.
    fn notes(&self) -> f64 {
        let each = self.rate / self.long.size() as f64;
        let bins = within(&self.long.strong, (200.0 / each) as usize..(5000.0 / each) as usize);
        let mean = bins.iter().map(|value| value * value).sum::<f32>() / bins.len() as f32;
        let logs = bins.iter().map(|value| (value * value + 1e-12).ln()).sum::<f32>() / bins.len() as f32;
        let out = 10.0 * f64::from((mean + 1e-12).ln() - logs) / std::f64::consts::LN_10;
        ((out - 3.0) / 22.0).clamp(0.0, 1.0)
    }

    /// The loudest pitch in a band, lifted three and a half decibels an octave so that hats stand as tall as kicks.
    fn band(&self, band: usize, missing: f64) -> f64 {
        let hertz = |band: f64| LOW * (HIGH / LOW).powf(band / BANDS as f64);
        let (from, to) = (hertz(band as f64), hertz(band as f64 + 1.0));
        let read = |look: &Look, each: f64| {
            let (from, to) = ((from / each).min(look.strong.len() as f64 - 2.0), (to / each).min(look.strong.len() as f64 - 1.0));
            if to - from < 1.0 {
                let middle = (from + to) / 2.0;
                let low = middle.floor() as usize;
                let (a, b) = (f64::from(look.strong[low]), f64::from(look.strong[low + 1]));
                a + (b - a) * (middle - low as f64)
            } else {
                f64::from(look.strong[from.floor() as usize..=to.floor() as usize].iter().copied().fold(0.0f32, f32::max))
            }
        };
        let long = read(&self.long, self.rate / self.long.size() as f64);
        let strong = if to < DEEP { read(&self.deep, self.rate / self.skip / self.deep.size() as f64).min(long * 1.2) } else { long };
        let octave = band as f64 / BANDS as f64 * (HIGH / LOW).log2();
        // The look the scenes were drawn for saw a pure tone at a fifth of its strength.
        ((20.0 * (strong * 0.21 + 1e-9).log10() + octave * 3.5 + missing + 78.0) / 62.0).clamp(0.0, 1.0)
    }
}

/// How much ears make of a pitch, as power.
fn weigh(hertz: f64) -> f64 {
    let low = hertz * hertz / (hertz * hertz + 90.0 * 90.0);
    let high = 1.0 / (1.0 + (hertz / 12_000.0).powi(4));
    low * high * (1.0 + 0.6 * hertz * hertz / (hertz * hertz + 1700.0 * 1700.0))
}
