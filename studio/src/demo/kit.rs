//! Sounds that are struck once, drawn sample by sample: drums, keys, plucks and what leads from one part to the next.
//! Sounds that last (bass, chords, melodies) are made in `desk` instead.

use super::theory::{hertz, Dice};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::sync::OnceLock;

const TABLE: usize = 4096;

fn wave() -> &'static [f64] {
    static WAVE: OnceLock<Vec<f64>> = OnceLock::new();
    WAVE.get_or_init(|| (0..=TABLE).map(|i| (TAU * i as f64 / TABLE as f64).sin()).collect())
}

/// `turns` counts whole turns, not radians, and is never negative.
pub(super) fn sine(turns: f64) -> f64 {
    let position = (turns - turns.floor()) * TABLE as f64;
    let index = position as usize & (TABLE - 1);
    let wave = wave();
    wave[index] + (wave[index + 1] - wave[index]) * (position - index as f64)
}

/// What to multiply by for every sample to fall to a third in `seconds`.
fn falling(seconds: f64, rate: f64) -> f64 {
    (-1.0 / (seconds * rate)).exp()
}

/// A drawn sound. The same on both sides when there is no right side.
pub struct Sample {
    pub left: Vec<f32>,
    pub right: Option<Vec<f32>>,
}

impl Sample {
    pub fn right(&self) -> &[f32] {
        self.right.as_deref().unwrap_or(&self.left)
    }

    pub fn reversed(mut self) -> Self {
        self.left.reverse();
        if let Some(right) = &mut self.right {
            right.reverse();
        }
        self
    }

    /// Scales a drum to a peak of 1, so how loud it is gets decided on the desk and not here.
    fn finish(mut self, rate: f64) -> Self {
        let peak = self.left.iter().chain(self.right.iter().flatten()).fold(1e-9_f32, |peak, value| peak.max(value.abs()));
        for side in std::iter::once(&mut self.left).chain(self.right.as_mut()) {
            side.iter_mut().for_each(|value| *value /= peak);
            close(side, rate);
        }
        self
    }
}

fn single(left: Vec<f32>) -> Sample {
    Sample { left, right: None }
}

fn both(mut side: impl FnMut(u32) -> Vec<f32>) -> Sample {
    let left = side(0);
    Sample { left, right: Some(side(1)) }
}

/// White noise is cut from one shared reel, starting somewhere else for every seed.
fn noise(length: usize, seed: u32) -> Vec<f32> {
    static REEL: OnceLock<Vec<f32>> = OnceLock::new();
    let reel = REEL.get_or_init(|| {
        let mut dice = Dice::new(1);
        (0..262_144).map(|_| (dice.roll() * 2.0 - 1.0) as f32).collect()
    });
    let start = (Dice::new(seed).roll() * (reel.len() / 2) as f64) as usize;
    reel[start..].iter().chain(reel.iter().cycle()).take(length).copied().collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Low,
    High,
    Band,
}

fn filter(mut data: Vec<f32>, rate: f64, pass: Pass, frequency: f64, q: f64) -> Vec<f32> {
    let w = TAU * frequency.min(rate * 0.45) / rate;
    let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
    let a0 = 1.0 + alpha;
    let (first, middle, last) = match pass {
        Pass::Low => ((1.0 - cos) / 2.0 / a0, (1.0 - cos) / a0, (1.0 - cos) / 2.0 / a0),
        Pass::High => ((1.0 + cos) / 2.0 / a0, (-1.0 - cos) / a0, (1.0 + cos) / 2.0 / a0),
        Pass::Band => (alpha / a0, 0.0, -alpha / a0),
    };
    let (a1, a2) = (-2.0 * cos / a0, (1.0 - alpha) / a0);
    let [mut x1, mut x2, mut y1, mut y2] = [0.0; 4];
    for value in &mut data {
        let x = f64::from(*value);
        let y = first * x + middle * x1 + last * x2 - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        *value = y as f32;
    }
    data
}

/// A filter that moves: `cutoff` is asked every 32 samples.
fn sweep(mut data: Vec<f32>, rate: f64, pass: Pass, q: f64, cutoff: impl Fn(f64) -> f64) -> Vec<f32> {
    let k = 1.0 / q;
    let (keep_low, keep_band) = if pass == Pass::Low { (1.0, 0.0) } else { (0.0, k) };
    let (mut low, mut band) = (0.0, 0.0);
    for (index, part) in data.chunks_mut(32).enumerate() {
        let g = (PI * cutoff((index * 32) as f64 / rate).min(rate * 0.45) / rate).tan();
        let a = 1.0 / (1.0 + g * (g + k));
        for value in part {
            let high = (f64::from(*value) - (g + k) * band - low) * a;
            let mid = g * high + band;
            let bottom = g * mid + low;
            band = g * high + mid;
            low = g * mid + bottom;
            *value = (keep_low * bottom + keep_band * mid) as f32;
        }
    }
    data
}

/// Closes the last few milliseconds, so nothing ends on a click.
fn close(data: &mut [f32], rate: f64) {
    let closing = data.len().min((rate * 0.008).round() as usize);
    for (i, value) in data.iter_mut().rev().take(closing).enumerate() {
        *value *= i as f32 / closing as f32;
    }
}

fn samples(rate: f64, seconds: f64) -> usize {
    (rate * seconds).ceil() as usize
}

/// Multiplies every sample by what `level` says for it: its number and its time.
fn shape(data: &mut [f32], rate: f64, mut level: impl FnMut(usize, f64) -> f64) {
    for (i, value) in data.iter_mut().enumerate() {
        *value = (f64::from(*value) * level(i, i as f64 / rate)) as f32;
    }
}

#[derive(Clone, Copy)]
pub struct Kick {
    pub low: f64,
    pub drop: f64,
    pub snap: f64,
    pub sag: f64,
    pub hold: f64,
    pub decay: f64,
    pub drive: f64,
    pub click: f64,
    pub seconds: f64,
}

impl Default for Kick {
    fn default() -> Self {
        Self { low: 48.0, drop: 130.0, snap: 0.016, sag: 26.0, hold: 0.05, decay: 0.13, drive: 1.7, click: 0.22, seconds: 0.48 }
    }
}

pub fn kick(rate: f64, kick: Kick) -> Sample {
    let tick = filter(noise(samples(rate, 0.03), 11), rate, Pass::Low, 5200.0, FRAC_1_SQRT_2);
    let [snap_fall, sag_fall, body_fall, tick_fall] = [kick.snap, 0.06, kick.decay, 0.0035].map(|time| falling(time, rate));
    let [mut snapping, mut sagging, mut body, mut ticking] = [kick.drop, kick.sag, 1.0, kick.click];
    let mut turns = 0.0;
    let data = (0..samples(rate, kick.seconds)).map(|i| {
        snapping *= snap_fall;
        sagging *= sag_fall;
        turns += (kick.low + snapping + sagging) / rate;
        if i as f64 > kick.hold * rate {
            body *= body_fall;
        }
        let mut value = (kick.drive * sine(turns) * body).tanh() * (i as f64 / rate * 2500.0).min(1.0);
        if let Some(tick) = tick.get(i) {
            ticking *= tick_fall;
            value += f64::from(*tick) * ticking;
        }
        value as f32
    });
    single(data.collect()).finish(rate)
}

/// Three quick bursts and a tail: several hands, not quite together.
pub fn clap(rate: f64, tone: f64, tail: f64, seed: u32) -> Sample {
    let bursts = [0.0, 0.0105, 0.0215, 0.031].map(|time: f64| (time * rate).round() as usize);
    let (burst_fall, tail_fall) = (falling(0.0042, rate), falling(tail, rate));
    both(|offset| {
        let mut data = noise(samples(rate, 0.42), seed + offset);
        let (mut burst, mut ring) = (0.0, 0.0);
        shape(&mut data, rate, |i, _| {
            if bursts.contains(&i) {
                burst = 1.0;
            }
            if i == bursts[3] {
                ring = 0.62;
            }
            let level = f64::max(burst, ring);
            burst *= burst_fall;
            ring *= tail_fall;
            level
        });
        let bright = filter(filter(data.clone(), rate, Pass::High, 2800.0, FRAC_1_SQRT_2), rate, Pass::Low, 9500.0, FRAC_1_SQRT_2);
        let mut data = filter(filter(data, rate, Pass::Band, tone, 0.8), rate, Pass::High, 420.0, FRAC_1_SQRT_2);
        data.iter_mut().zip(bright).for_each(|(value, bright)| *value += 0.4 * bright);
        data
    })
    .finish(rate)
}

#[derive(Clone, Copy)]
pub struct Snare {
    pub tone: f64,
    pub ring: f64,
    pub crack: f64,
    pub body: f64,
    pub hiss: f64,
    pub seconds: f64,
    pub seed: u32,
}

impl Default for Snare {
    fn default() -> Self {
        Self { tone: 186.0, ring: 0.075, crack: 0.11, body: 0.8, hiss: 0.55, seconds: 0.4, seed: 31 }
    }
}

pub fn snare(rate: f64, snare: Snare) -> Sample {
    let falls = [0.011, 0.008, snare.ring, snare.ring * 0.55, 0.02, snare.crack].map(|time| falling(time, rate));
    both(|offset| {
        let data = noise(samples(rate, snare.seconds), snare.seed + offset);
        let mut data = filter(filter(data, rate, Pass::High, 1100.0, FRAC_1_SQRT_2), rate, Pass::Low, 11_000.0, FRAC_1_SQRT_2);
        let mut levels = [0.55, 0.3, 1.0, 0.5, 0.75, 0.5];
        let (mut low, mut high) = (0.0, 0.0);
        for (i, value) in data.iter_mut().enumerate() {
            levels.iter_mut().zip(falls).for_each(|(level, fall)| *level *= fall);
            let [bend, bend_high, skin, skin_high, snap, wires] = levels;
            low += snare.tone * (1.0 + bend) / rate;
            high += snare.tone * 1.78 * (1.0 + bend_high) / rate;
            let drum = sine(low) * skin + sine(high) * skin_high;
            let rattle = f64::from(*value) * (snap + wires);
            *value = ((1.5 * (snare.body * drum + snare.hiss * rattle)).tanh() * (i as f64 / rate * 4000.0).min(1.0)) as f32;
        }
        data
    })
    .finish(rate)
}

/// Six square waves that share no common pitch, the way drum machines make cymbals.
fn metal(length: usize, rate: f64, base: f64, seed: u32) -> Vec<f32> {
    let mut dice = Dice::new(seed);
    let mut out = vec![0.0; length];
    for ratio in [1.0, 1.483, 1.8, 2.546, 2.63, 3.897] {
        let step = base * ratio / rate;
        let mut turns = dice.roll();
        for value in &mut out {
            turns += step;
            if turns >= 1.0 {
                turns -= 1.0;
            }
            *value += if turns < 0.5 { 1.0 / 6.0 } else { -1.0 / 6.0 };
        }
    }
    out
}

fn blend(noise: &mut [f32], ring: &[f32], air: f64) {
    let air = air as f32;
    noise.iter_mut().zip(ring).for_each(|(value, ring)| *value = air * *value + (1.0 - air) * ring);
}

#[derive(Clone, Copy)]
pub struct Hat {
    pub decay: f64,
    pub hold: f64,
    pub base: f64,
    pub floor: f64,
    pub air: f64,
    pub seed: u32,
}

impl Default for Hat {
    fn default() -> Self {
        Self { decay: 0.022, hold: 0.0, base: 410.0, floor: 6400.0, air: 0.55, seed: 41 }
    }
}

pub fn hat(rate: f64, hat: Hat) -> Sample {
    let length = samples(rate, hat.decay * 7.0 + hat.hold);
    let ring = metal(length, rate, hat.base, hat.seed);
    let fall = falling(hat.decay, rate);
    // An open hat eases down while it is held, then shuts.
    let ease = if hat.hold > 0.0 { falling(hat.hold * 2.3, rate) } else { 1.0 };
    both(|offset| {
        let mut data = noise(length, hat.seed + 1 + offset);
        blend(&mut data, &ring, hat.air);
        let data = filter(filter(data, rate, Pass::High, hat.floor, FRAC_1_SQRT_2), rate, Pass::High, hat.floor * 0.8, FRAC_1_SQRT_2);
        let mut data = filter(data, rate, Pass::Low, 10_000.0, 0.6);
        let mut level = 1.0;
        shape(&mut data, rate, |i, t| {
            level *= if (i as f64) < hat.hold * rate { ease } else { fall };
            level * (t * 3000.0).min(1.0)
        });
        data
    })
    .finish(rate)
}

pub fn shaker(rate: f64, attack: f64, decay: f64, tone: f64) -> Sample {
    let data = filter(noise(samples(rate, attack + decay * 6.0), 51), rate, Pass::Band, tone, 0.7);
    let mut data = filter(data, rate, Pass::High, 3200.0, FRAC_1_SQRT_2);
    let fall = falling(decay, rate);
    let mut level = 1.0;
    shape(&mut data, rate, |_, t| {
        if t < attack {
            return (t / attack).powi(2);
        }
        level *= fall;
        level
    });
    single(data).finish(rate)
}

pub fn conga(rate: f64, note: f64, decay: f64, slap: f64, seed: u32) -> Sample {
    let mut data = filter(noise(samples(rate, decay * 6.0), seed), rate, Pass::Band, 2100.0, 0.9);
    let falls = [0.014, decay, decay * 0.4, 0.006].map(|time| falling(time, rate));
    let mut levels = [0.16, 1.0, 0.3, slap * 3.0];
    let mut turns = 0.0;
    for (i, value) in data.iter_mut().enumerate() {
        levels.iter_mut().zip(falls).for_each(|(level, fall)| *level *= fall);
        let [bend, skin, edge, hand] = levels;
        turns += hertz(note) * (1.0 + bend) / rate;
        *value = ((i as f64 / rate * 1500.0).min(1.0) * (sine(turns) * skin + sine(turns * 1.51) * edge + f64::from(*value) * hand)) as f32;
    }
    single(data).finish(rate)
}

pub fn rim(rate: f64, tone: f64, seed: u32) -> Sample {
    let mut data = filter(noise(samples(rate, 0.09), seed), rate, Pass::Band, 3400.0, 0.8);
    let (wood_fall, tick_fall) = (falling(0.011, rate), falling(0.004, rate));
    let (mut wood, mut tick) = (1.0, 1.2);
    for (i, value) in data.iter_mut().enumerate() {
        let t = i as f64 / rate;
        wood *= wood_fall;
        tick *= tick_fall;
        let knock = (sine(tone * t) + 0.8 * sine(tone * 0.292 * t)) * wood;
        *value = ((1.6 * (knock + f64::from(*value) * tick)).tanh() * (t * 5000.0).min(1.0)) as f32;
    }
    single(data).finish(rate)
}

#[derive(Clone, Copy)]
pub struct Cymbal {
    pub decay: f64,
    pub base: f64,
    pub floor: f64,
    pub air: f64,
    pub strike: f64,
    /// As long as it rings when not said.
    pub seconds: Option<f64>,
    pub seed: u32,
}

impl Default for Cymbal {
    fn default() -> Self {
        Self { decay: 0.7, base: 460.0, floor: 3600.0, air: 0.6, strike: 0.4, seconds: None, seed: 81 }
    }
}

/// Crash and ride: metal and noise that darkens as it rings.
pub fn cymbal(rate: f64, cymbal: Cymbal) -> Sample {
    let decay = cymbal.decay;
    let length = samples(rate, cymbal.seconds.unwrap_or(decay * 4.0));
    let ring = metal(length, rate, cymbal.base, cymbal.seed + 5);
    let (ring_fall, strike_fall) = (falling(decay, rate), falling(0.02, rate));
    both(|offset| {
        let mut data = noise(length, cymbal.seed + offset);
        blend(&mut data, &ring, cymbal.air);
        let data = filter(data, rate, Pass::High, cymbal.floor, FRAC_1_SQRT_2);
        let mut data = sweep(data, rate, Pass::Low, 0.6, |t| 4000.0 + 9000.0 * (-t / (decay * 0.9)).exp());
        let (mut ringing, mut hit) = (1.0, cymbal.strike);
        shape(&mut data, rate, |_, t| {
            ringing *= ring_fall;
            hit *= strike_fall;
            (ringing + hit) * (t * 1200.0).min(1.0)
        });
        data
    })
    .finish(rate)
}

/// Noise climbing or falling through a narrow filter, for the bars before a change.
pub fn riser(rate: f64, seconds: f64, [from, to]: [f64; 2], curve: f64, seed: u32) -> Sample {
    both(|offset| {
        let data = noise(samples(rate, seconds), seed + offset);
        let mut data = sweep(data, rate, Pass::Band, 1.1, |t| from * (to / from).powf(t / seconds));
        let mut level = 0.0;
        shape(&mut data, rate, |i, t| {
            if i % 32 == 0 {
                level = (if to > from { t / seconds } else { 1.0 - t / seconds }).max(0.0).powf(curve);
            }
            level * (t * 200.0).min((seconds - t) * 40.0).min(1.0)
        });
        data
    })
    .finish(rate)
}

/// A wave on a beach: noise that opens as it comes in and drags back out, moving across as it goes.
pub fn surf(rate: f64, seconds: f64) -> Sample {
    both(|offset| {
        let data = noise(samples(rate, seconds), 131 + offset);
        let data = sweep(data, rate, Pass::Low, 0.6, |t| {
            let along = t / seconds;
            300.0 + 9000.0 * if along < 0.3 { (along / 0.3).powi(2) } else { ((1.0 - along) / 0.7).max(0.0).powf(1.6) }
        });
        let mut data = filter(data, rate, Pass::High, 160.0, FRAC_1_SQRT_2);
        let (count, mut level) = (data.len() as f64, 0.0);
        shape(&mut data, rate, |i, _| {
            if i % 32 == 0 {
                let along = i as f64 / count;
                let across = 1.0 + if offset > 0 { 0.35 } else { -0.35 } * (along * 7.0).sin();
                level = across * if along < 0.3 { (along / 0.3).powf(1.5) } else { ((1.0 - along) / 0.7).powf(1.3) };
            }
            level
        });
        data
    })
    .finish(rate)
}

pub fn boom(rate: f64, low: f64, decay: f64) -> Sample {
    let falls = [0.09, decay, decay * 0.9].map(|time| falling(time, rate));
    both(|offset| {
        let data = noise(samples(rate, 2.4), 101 + offset);
        let mut data = sweep(data, rate, Pass::Low, FRAC_1_SQRT_2, |t| 180.0 + 2600.0 * (-t / 0.25).exp());
        let mut levels = [88.0 - low, 1.0, 1.0];
        let mut turns = 0.0;
        for (i, value) in data.iter_mut().enumerate() {
            levels.iter_mut().zip(falls).for_each(|(level, fall)| *level *= fall);
            let [bend, body, air] = levels;
            turns += (low + bend) / rate;
            *value = ((i as f64 / rate * 300.0).min(1.0) * ((1.4 * sine(turns)).tanh() * body + f64::from(*value) * air)) as f32;
        }
        data
    })
    .finish(rate)
}

#[derive(Clone, Copy)]
pub struct Keys {
    pub note: f64,
    pub length: f64,
    pub velocity: f64,
    pub bright: f64,
    pub decay: f64,
    pub release: f64,
}

/// Electric piano: a soft body plus a tine that rings for a moment. Harder notes are brighter as well as louder, which
/// is heard more than how loud they are.
pub fn keys(rate: f64, key: Keys) -> Sample {
    let Keys { note, length, velocity, bright, decay, release } = key;
    let frequency = hertz(note);
    let sustain = decay * ((60.0 - note) / 24.0).exp2();
    let count = samples(rate, (length + release * 5.0).min(sustain * 5.0));
    let step = frequency / rate;
    let tine_ratio = if frequency > 700.0 { 7.0 } else { 14.0 };
    let falls = [sustain, sustain * 0.35, 0.09, sustain * 0.25, release].map(|time| falling(time, rate));
    let [mut level, mut depth, mut tine, mut octave] = [velocity * 0.5, bright * velocity * 0.3, bright * velocity.powi(2) * 0.2, 0.12];
    let rest = bright * velocity * 0.1;
    let mut turns = 1.0;
    let mut data = Vec::with_capacity(count);
    for i in 0..count {
        turns += step;
        depth *= falls[1];
        tine *= falls[2];
        octave *= falls[3];
        level *= falls[0];
        if i as f64 > length * rate {
            level *= falls[4];
        }
        let tone = sine(turns + (depth + rest) * sine(turns)) + 0.3 * sine(turns + tine * sine(turns * tine_ratio)) + octave * sine(turns * 2.0);
        data.push((level * tone * (i as f64 / rate * 700.0).min(1.0)) as f32);
    }
    close(&mut data, rate);
    single(data)
}

/// Adds a sawtooth with its corner rounded off, so high notes do not ring false.
fn add_saw(data: &mut [f32], step: f64, start: f64, level: f64) {
    let mut turns = start;
    for value in data {
        turns += step;
        if turns >= 1.0 {
            turns -= 1.0;
        }
        let mut saw = 2.0 * turns - 1.0;
        if turns < step {
            let x = turns / step;
            saw -= x + x - x * x - 1.0;
        } else if turns > 1.0 - step {
            let x = (turns - 1.0) / step;
            saw -= x * x + x + x + 1.0;
        }
        *value += (saw * level) as f32;
    }
}

#[derive(Clone, Copy)]
struct Contour {
    level: f64,
    attack: f64,
    decay: f64,
    length: f64,
    release: f64,
}

/// Attack, a steady fall, and a quicker one once the note is let go.
fn contour(mut data: Vec<f32>, rate: f64, contour: Contour) -> Vec<f32> {
    let (fall, drop) = (falling(contour.decay, rate), falling(contour.release, rate));
    let mut value = contour.level;
    shape(&mut data, rate, |i, t| {
        value *= if i as f64 > contour.length * rate { fall * drop } else { fall };
        value * (t / contour.attack).min(1.0)
    });
    close(&mut data, rate);
    data
}

pub struct Stab {
    pub notes: Vec<i32>,
    pub length: f64,
    pub velocity: f64,
    pub open: f64,
    pub rest: f64,
    pub shut: f64,
    pub q: f64,
    pub decay: f64,
    pub release: f64,
    pub spread: f64,
}

impl Default for Stab {
    fn default() -> Self {
        Self { notes: vec![], length: 0.16, velocity: 0.7, open: 3000.0, rest: 420.0, shut: 0.13, q: 0.9, decay: 0.5, release: 0.07, spread: 9.0 }
    }
}

/// A chord struck on detuned saws, with the filter closing behind each note.
pub fn stab(rate: f64, stab: &Stab) -> Sample {
    let count = samples(rate, stab.length + stab.release * 5.0);
    let mut middle = vec![0.0; count];
    // Fixed, uneven starting points keep the chord from beginning on one spike.
    for (index, note) in stab.notes.iter().enumerate() {
        add_saw(&mut middle, hertz(f64::from(*note)) / rate, (index as f64 * 0.37 + 0.1) % 1.0, 0.7);
    }
    let top = stab.open * (0.35 + 0.65 * stab.velocity);
    both(|side| {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let mut data = middle.clone();
        for (index, note) in stab.notes.iter().enumerate() {
            let index = index as f64;
            let pitch = hertz(f64::from(*note)) * (sign * stab.spread * (1.0 + index * 0.15) / 1200.0).exp2();
            add_saw(&mut data, pitch / rate, (index * 0.53 + if side == 0 { 0.0 } else { 0.3 }) % 1.0, 0.8);
        }
        let data = sweep(data, rate, Pass::Low, stab.q, |t| stab.rest + (top - stab.rest) * (-t / stab.shut).exp());
        let level = stab.velocity * 0.42 / (stab.notes.len() as f64).sqrt();
        contour(data, rate, Contour { level, attack: 0.0022, decay: stab.decay, length: stab.length, release: stab.release })
    })
}

/// Damped strings, strummed: the chop of a muted rhythm guitar.
pub fn chop(rate: f64, notes: &[i32], velocity: f64) -> Sample {
    const RING: f64 = 0.055;
    const STRUM: f64 = 0.005;
    let count = samples(rate, RING * 5.0 + STRUM * notes.len() as f64 + 0.02);
    let mut data = vec![0.0_f32; count];
    let fall = falling(RING, rate);
    for (index, note) in notes.iter().enumerate() {
        let period = rate / hertz(f64::from(*note));
        let size = (period - 0.5).floor();
        let slip = period - 0.5 - size;
        let mut string = filter(noise(size as usize + 1, 111 + index as u32), rate, Pass::Low, 2600.0 + 6400.0 * velocity, FRAC_1_SQRT_2);
        let (mut previous, mut level, mut at) = (0.0, 1.0, 0);
        for value in &mut data[samples(rate, STRUM * index as f64)..] {
            let next = if at + 1 == string.len() { 0 } else { at + 1 };
            let now = f64::from(string[at]) * slip + f64::from(string[next]) * (1.0 - slip);
            level *= fall;
            *value += (now * level) as f32;
            string[at] = (0.498 * (now + previous)) as f32;
            previous = now;
            at = next;
        }
    }
    let mut data = filter(data, rate, Pass::High, 480.0, FRAC_1_SQRT_2);
    let body = filter(data.clone(), rate, Pass::Band, 2400.0, 1.1);
    for (i, (value, body)) in data.iter_mut().zip(body).enumerate() {
        *value = (0.5 * *value + body) * (i as f64 / rate * 1500.0).min(1.0) as f32;
    }
    // How hard each pluck lands is chance, so they are levelled before the touch is set.
    let mut chopped = single(data).finish(rate);
    chopped.left.iter_mut().for_each(|value| *value *= velocity as f32);
    chopped
}

#[derive(Clone, Copy)]
pub struct Pluck {
    pub note: f64,
    pub length: f64,
    pub velocity: f64,
    pub open: f64,
    pub rest: f64,
    pub shut: f64,
    pub q: f64,
    pub decay: f64,
    pub release: f64,
    pub width: f64,
}

impl Default for Pluck {
    fn default() -> Self {
        Self { note: 60.0, length: 0.12, velocity: 0.7, open: 5200.0, rest: 500.0, shut: 0.07, q: 1.3, decay: 0.22, release: 0.05, width: 0.32 }
    }
}

/// A short hollow note for broken chords: a narrow pulse behind a closing filter.
pub fn pluck(rate: f64, pluck: Pluck) -> Sample {
    let mut data = vec![0.0; samples(rate, pluck.length + (pluck.decay * 3.0).min(pluck.release * 6.0))];
    let step = hertz(pluck.note) / rate;
    add_saw(&mut data, step, 0.0, 1.0);
    add_saw(&mut data, step, pluck.width, -1.0);
    let top = pluck.rest + (pluck.open - pluck.rest) * pluck.velocity;
    let data = sweep(data, rate, Pass::Low, pluck.q, |t| pluck.rest + (top - pluck.rest) * (-t / pluck.shut).exp());
    let Pluck { velocity, decay, length, release, .. } = pluck;
    single(contour(data, rate, Contour { level: velocity * 0.5, attack: 0.0012, decay, length, release }))
}

/// Adds a partial that rings. A turning arrow is much cheaper than a sine for every sample.
fn add_partial(data: &mut [f32], step: f64, decay: f64, level: f64, rate: f64) {
    let fall = falling(decay, rate);
    let (cos, sin) = ((TAU * step).cos() * fall, (TAU * step).sin() * fall);
    let (mut x, mut y) = (level, 0.0);
    for value in data.iter_mut().take(samples(rate, decay * 7.0)) {
        *value += y as f32;
        (x, y) = (x * cos - y * sin, x * sin + y * cos);
    }
}

/// Eases the start of a struck note, and lets go of its last third gently.
fn soften(mut data: Vec<f32>, rate: f64, attack: f64, level: f64) -> Vec<f32> {
    data.iter_mut().for_each(|value| *value *= level as f32);
    let ease = |i: usize, count: usize| (0.5 - 0.5 * (PI * i as f64 / count as f64).cos()) as f32;
    let (opening, closing) = (samples(rate, attack), (data.len() as f64 / 3.0).round() as usize);
    data.iter_mut().take(opening).enumerate().for_each(|(i, value)| *value *= ease(i, opening));
    data.iter_mut().rev().take(closing).enumerate().for_each(|(i, value)| *value *= ease(i, closing));
    data
}

/// Felted piano: slightly stretched partials, each fading faster than the one below.
pub fn felt(rate: f64, note: f64, velocity: f64, seconds: f64) -> Sample {
    let mut thump = filter(noise(samples(rate, 0.08), 121), rate, Pass::Band, 420.0, 0.9);
    let thump_fall = falling(0.012, rate);
    let mut thumping = 0.5 * velocity;
    shape(&mut thump, rate, |_, _| {
        thumping *= thump_fall;
        thumping
    });
    both(|side| {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let mut data = vec![0.0; samples(rate, seconds)];
        data[..thump.len()].copy_from_slice(&thump);
        for n in 1..=9 {
            let n = f64::from(n);
            let pitch = n * hertz(note) * (1.0 + 0.0004 * n * n).sqrt() * (sign * 0.3_f64 / 1200.0).exp2();
            if pitch > 9000.0 {
                break;
            }
            let ring = 2.4 * ((60.0 - note) / 20.0).exp2() / n.powf(0.75);
            add_partial(&mut data, pitch / rate, ring, n.powf(-1.25 - 0.7 * (1.2 - velocity)), rate);
        }
        soften(data, rate, 0.016, velocity * 0.4)
    })
}

/// Struck glass: a pure note with three partials that belong to no harmonic series.
pub fn glass(rate: f64, note: f64, velocity: f64, seconds: f64) -> Sample {
    both(|side| {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let mut data = vec![0.0; samples(rate, seconds)];
        for [ratio, gain, ring] in [[1.0, 1.0, 1.0], [2.756, 0.34, 0.42], [5.404, 0.16, 0.2], [8.933, 0.06, 0.1]] {
            let pitch = hertz(note) * ratio * (sign * 0.8_f64 / 1200.0).exp2();
            if pitch < 15_000.0 {
                add_partial(&mut data, pitch / rate, seconds * 0.24 * ring, gain, rate);
            }
        }
        soften(data, rate, 0.003, velocity * 0.5)
    })
}
