//! Teaches the hearing what was struck: `cargo run --release -p bench -- teach`. It makes a thousand short pieces, every
//! one on instruments that are set by dice, lets the hearing feel them, and works out the weights that tell best what was
//! played. They are written to `studio/src/feel/known.bin`, and `hear` says whether that was any good. Neither the pieces
//! `hear` shows nor those it holds back are in here. The dice always fall the same way, so the same weights come out.

use super::each;
use super::sounds::{hertz, Band, Clip, Dice, Voices, RATE};
use std::error::Error;
use std::f64::consts::{PI, TAU};
use studio::feel::{Feeler, FELT, MIDDLE};

const R: f64 = RATE as f64;
const KINDS: usize = 5;
const SECONDS: f64 = 12.0;
/// From when to when after its beginning each kind ought to be known, in seconds.
const KNOWN: [[f64; 2]; KINDS] = [[0.010, 0.035], [0.010, 0.035], [0.006, 0.026], [0.026, 0.060], [0.030, 0.070]];
/// How long after one the next of its kind may come.
const APART: [f64; KINDS] = [0.1, 0.08, 0.055, 0.1, 0.1];

/// How much it matters that a snare is no hat.
const HISS: f32 = 0.5;

/// A filter of the second order that stays calm at every pitch: what is low, near and high.
struct Near {
    past: [f64; 2],
    turn: f64,
    wide: f64,
}

impl Near {
    fn new(hertz: f64, wide: f64) -> Self {
        Self { past: [0.0; 2], turn: (PI * hertz.min(16_000.0) / R).tan(), wide }
    }
    fn push(&mut self, value: f64) -> [f64; 3] {
        let high = (value - self.past[0] * (self.turn + self.wide) - self.past[1]) / (1.0 + self.turn * (self.turn + self.wide));
        let near = high * self.turn + self.past[0];
        let low = near * self.turn + self.past[1];
        self.past = [near + high * self.turn, low + near * self.turn];
        [low, near, high]
    }
}

/// From `low` to `high`, by a dial that goes from 0 to 1, in equal steps for the ear.
fn dial(at: f64, low: f64, high: f64) -> f64 {
    low * (high / low).powf(at)
}

fn kick(band: &mut Band, at: f64, loud: f64) {
    let d = band.dials;
    let (low, fall, fast, long) = (dial(d[0], 39.0, 72.0), d[1] * 190.0, dial(d[2], 0.006, 0.04), dial(d[3], 0.045, 0.3));
    let (click, short, ring) = ((d[4] * 1.4 - 0.25).max(0.0) * 0.36, dial(d[5], 0.0015, 0.009), (d[6] - 0.5).max(0.0) * 0.8);
    // Some click dully, some as bright as a stick.
    let (mut turns, mut felt, bright) = (0.0, Near::new(dial(d[7], 900.0, 12_000.0), 1.2), if d[40] > 0.6 { 1.0 } else { 0.0 });
    band.add(at, (long * 5.0).min(0.9), |t, dice| {
        turns += (low + fall * (-t / fast).exp()) / R;
        let skin = (turns * TAU).sin() * (-t / long).exp() * 0.8 + (turns * 1.6 * TAU).sin() * (-t / long * 2.5).exp() * ring;
        let noise = dice.noise();
        let stick = felt.push(noise)[0] * (1.0 - bright) + noise * bright;
        loud * (skin * (t / 0.001).min(1.0) + stick * if d[41] > 0.5 { (-t / short).exp() } else { f64::from(u8::from(t < short)) } * click)
    });
}

fn snare(band: &mut Band, at: f64, loud: f64) {
    let d = band.dials;
    let (low, body, wires, long) = (dial(d[8], 135.0, 350.0), (d[9] - 0.2).max(0.0) * 0.6, 0.12 + d[10] * 0.36, dial(d[11], 0.03, 0.16));
    // Its hiss reaches far down. One that only has the top is a hat.
    let (place, wide, mix) = (dial(d[12], 700.0, 4500.0), 0.4 + d[13] * 1.4, d[14] * 0.9);
    // One in three is a clap: a few hands, not quite together.
    let hands = if d[15] > 0.66 { 2.0 + (d[15] * 30.0) % 3.0 } else { 0.0 };
    let mut noise = Near::new(place, wide);
    band.add(at, (long * 6.0).min(0.7), |t, dice| {
        let skin = ((t * low * TAU).sin() + 0.5 * (t * low * 1.53 * TAU).sin()) * (-t / 0.05).exp() * if hands > 0.0 { 0.0 } else { body };
        let [_, near, high] = noise.push(dice.noise());
        let clap = hands * 0.0095;
        let shape = if t < clap { (-(t % 0.0095) / 0.003).exp() } else { (-(t - clap) / long).exp() };
        loud * (skin + (near * (1.0 - mix) + high * mix) * wires * shape * 1.3)
    });
}

fn hat(band: &mut Band, at: f64, loud: f64, open: bool) {
    let d = band.dials;
    let (place, metal, soft) = (dial(d[16], 4500.0, 9800.0), (d[17] * 1.6 - 0.5).clamp(0.0, 1.0), (d[18] - 0.6).max(0.0) * 0.022);
    let long = if open { dial(d[19], 0.07, 0.4) } else { dial(d[20], 0.010, 0.055) };
    let tones: [f64; 5] = std::array::from_fn(|i| 210.0 * (1.0 + i as f64 * 0.47 + ((d[21] + i as f64 * 0.37) % 1.0) * 0.4));
    let mut thin = [Near::new(place, 0.9), Near::new(place, 1.1)];
    // Half of them are cut off sharply, the others reach down softly into where a snare is.
    let (leaks, much, mut low, mut lower) = (d[17] * 7.0 % 1.0 > 0.5, 0.35 + 0.4 * (d[20] * 7.0 % 1.0), 0.0, 0.0);
    band.add(at, (long * 5.0).min(0.9), |t, dice| {
        let ring = tones.iter().map(|hertz| if (t * hertz * 2.0) % 1.0 < 0.5 { 0.3 } else { -0.3 }).sum::<f64>();
        let [first, second] = &mut thin;
        let raw = dice.noise() * (1.0 - metal) + ring * metal * 1.6;
        let value = if leaks {
            low += (raw - low) * much;
            lower += (raw - low - lower) * much;
            raw - low - lower
        } else {
            second.push(first.push(raw)[2])[2]
        };
        loud * value * (t / soft.max(1e-4)).min(1.0) * (-t / long).exp() * 0.5
    });
}

/// Anything with a pitch, from a sine to a saw, shaken or not, plucked or held.
fn tone(band: &mut Band, d: [f64; 9], at: f64, note: f64, seconds: f64, loud: f64) {
    let [shape, open, close, begin, fade, shaken, waver, air, pulse] = d;
    let hertz = hertz(note);
    let top = (hertz * dial(open, 1.5, 22.0)).min(9000.0);
    let more = close * top * 2.0;
    let long = if fade > 0.55 { 1e9 } else { dial(fade / 0.55, 0.09, 0.8) };
    let shaken = (shaken - 0.6).max(0.0) * 6.0;
    let waver = (waver - 0.4).max(0.0) * if shape > 0.8 { 0.9 } else { 0.6 };
    let (mut turns, mut low, mut lower) = (0.0, 0.0, 0.0);
    let (part, mut breath) = (0.12 + pulse * 0.38, Near::new(hertz * 2.0, 0.6));
    band.add(at, seconds + 0.04, |t, dice| {
        let bend = 1.0 + 0.0578 * waver * (t * 5.3 * TAU).sin() * ((t - 0.12) / 0.2).clamp(0.0, 1.0);
        turns += hertz * bend / R;
        let x = turns % 1.0;
        let raw = match (shape * 5.0) as u32 {
            // Somebody sings: two or three places where every tone is strong, whatever the note.
            4 => (1..14)
                .map(|n| {
                    let at = f64::from(n) * hertz * bend;
                    let strong = |place: f64, wide: f64| (-((at - place) / wide).powi(2)).exp();
                    let vowel = strong(400.0 + open * 500.0, 240.0) + 0.6 * strong(1000.0 + close * 1100.0, 300.0) + 0.2 * strong(2700.0, 500.0);
                    (vowel + 0.04) * (turns * f64::from(n) * TAU).sin()
                })
                .sum::<f64>(),
            0 => (x * TAU + shaken * (turns * 2.0 * TAU).sin() * (-t / 0.2).exp()).sin() * 1.1,
            1 => x * 2.0 - 1.0,
            2 => {
                if x < part {
                    0.8
                } else {
                    -0.8
                }
            }
            // Strings and voices: many tones, some of them stronger.
            _ => {
                (1..9)
                    .map(|n| (turns * f64::from(n) * TAU).sin() / f64::from(n).powf(0.6 + open) * (1.0 + 1.5 * (f64::from(n) * (2.0 + pulse * 5.0)).sin()))
                    .sum::<f64>()
                    * 0.4
            }
        };
        let through = 1.0 - (-TAU * (top + more * (-t / 0.1).exp()).min(16_000.0) / R).exp();
        let through = if shape > 0.8 { 0.9 } else { through };
        low += (raw - low) * through;
        lower += (low - lower) * through;
        let breath = breath.push(dice.noise())[1] * (air - 0.7).max(0.0) * 0.4;
        loud * (lower + breath) * (t / dial(begin, 0.002, 0.05)).min(1.0) * (-t / long).exp() * (1.0 - ((t - seconds) / 0.04).clamp(0.0, 1.0))
    });
}

fn bass(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
    let mut d: [f64; 9] = std::array::from_fn(|i| band.dials[22 + i]);
    // A bass begins at once, does not waver, has no breath and is nobody who sings.
    (d[0], d[3], d[6], d[7]) = (d[0] * 0.79, d[3] * 0.5, 0.0, 0.0);
    tone(band, d, at, note, seconds, loud * 0.5);
}

fn tune(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
    let d = std::array::from_fn(|i| band.dials[31 + i]);
    tone(band, d, at, note, seconds, loud * 0.42);
}

const ANY: Voices = Voices { kick, snare, clap: snare, hat, bass, tune };

/// A piece nobody would want to hear, but one that could be. With it comes where chords began, which are nobody's note.
pub fn piece(number: u64, seconds: f64) -> (Clip, Vec<f64>) {
    let mut dice = Dice(number.wrapping_mul(7919) + 5);
    let mut band = Band::on(seconds, ANY, number + 90_000);
    band.dials = std::array::from_fn(|_| dice.roll());
    let mut roll = move || dice.roll();
    let beat = 60.0 / dial(roll(), 66.0, 178.0);
    let (step, swing, loose) = (beat / 4.0, if roll() > 0.7 { roll() * 0.33 } else { 0.0 }, roll() * 0.012);
    let bar = [16, 16, 16, 12, 20][(roll() * 5.0) as usize];
    // Who plays. One piece in six is somebody alone.
    let alone = (roll() * 30.0) as usize;
    let mut plays = |kind: usize, often: f64| if alone < KINDS { alone == kind } else { roll() < often };
    let on = [plays(0, 0.85), plays(1, 0.8), plays(2, 0.8), plays(3, 0.8), plays(4, 0.75)];
    let much = [0.10 + 0.2 * roll(), 0.06 + 0.1 * roll(), 0.2 + 0.6 * roll(), 0.12 + 0.4 * roll(), 0.08 + 0.25 * roll()];
    let volume = [0.7 + 0.3 * roll(), 0.4 + 0.6 * roll(), 0.15 + 0.5 * roll(), 0.35 + 0.65 * roll(), 0.3 + 0.7 * roll()];
    let mut marks: Vec<[bool; KINDS]> = (0..bar).map(|_| std::array::from_fn(|kind| roll() < much[kind])).collect();
    // Most drummers know where the beat is.
    if roll() > 0.25 {
        for (place, marks) in marks.iter_mut().enumerate() {
            match place % 8 {
                0 => marks[0] = true,
                4 => marks[1] = true,
                _ => {}
            }
            marks[2] |= place % 2 == 0 && much[2] > 0.4;
        }
    }
    let root = 28.0 + (roll() * 15.0).floor();
    let scale = [0.0, 3.0, 5.0, 7.0, 10.0, 12.0, 15.0, 17.0, 19.0];
    let above = [24.0, 36.0, 36.0, 48.0][(roll() * 4.0) as usize];
    let held = [0.5 + roll() * 2.5, 0.6 + roll() * 6.0];
    let chords = roll() > 0.75;
    let mut free = [0.0f64; 2];
    // Chords between the bass and the tune are neither, so nothing is said about them.
    let (comps, place, soft, mut beside) = (alone >= KINDS && roll() > 0.6, (roll() * 4.0) as usize, 0.1 + 0.25 * roll(), vec![]);
    for n in 0..((seconds - 0.4) / step) as usize {
        let marks = marks[n % bar];
        for kind in 0..KINDS {
            // Now and then somebody leaves one out, or plays one more.
            if !on[kind] || marks[kind] == (roll() < 0.07) {
                continue;
            }
            let at = (0.15 + (n as f64 + if n % 2 == 1 { swing } else { 0.0 }) * step + (roll() - 0.5) * 2.0 * loose).max(0.0);
            let loud = volume[kind] * (0.55 + 0.45 * roll());
            let note = root + scale[(roll() * 9.0) as usize];
            match kind {
                0 => band.kick(at, loud),
                1 => band.snare(at, loud),
                2 => band.hat(at, loud, roll() > 0.85),
                // One voice at a time, as most basses and singers do.
                3 if at >= free[0] => {
                    let long = held[0] * step;
                    band.bass(at, if note > root + 12.0 { root } else { note }, long, loud);
                    free[0] = at + long.max(0.1);
                }
                4 if at >= free[1] => {
                    let long = held[1] * step;
                    band.sing(at, note + above, long, loud);
                    if chords {
                        band.sing(at, note + above + 4.0, long, loud * 0.7);
                        band.sing(at, note + above + 7.0, long, loud * 0.7);
                    }
                    free[1] = at + long.max(0.1);
                }
                _ => {}
            }
        }
        if comps && n % 4 == place && roll() > 0.2 {
            let at = 0.15 + n as f64 * step;
            beside.push(at);
            for third in [0.0, 3.0, 7.0] {
                let d = std::array::from_fn(|i| band.dials[(31 + i * 5) % 40]);
                tone(&mut band, d, at, root + 19.0 + third, step * 2.0, soft);
            }
        }
        if n % bar == 0 && alone >= KINDS {
            let loud = roll() * 1.8;
            band.pad(n as f64 * step, &[root + 24.0, root + 27.0, root + 31.0], step * bar as f64, loud);
        }
    }
    // Noise that climbs, falls or only lies there is nobody's drum.
    if roll() > 0.7 {
        let (from, to, loud) = (roll() * seconds * 0.6, 1.0 + roll() * 6.0, 0.04 + roll() * 0.3);
        let (low, high, shape) = (dial(roll(), 300.0, 9000.0), dial(roll(), 300.0, 9000.0), roll());
        let mut near = Near::new(low, 0.7);
        band.add(from, to, |t, dice| {
            let part = t / to;
            near.turn = (PI * low * (high / low).powf(part) / R).tan();
            let [_, middle, top] = near.push(dice.noise());
            let swell = if shape < 0.5 {
                part * part
            } else if shape < 0.8 {
                (part * PI).sin()
            } else {
                (t / 0.3).min(1.0) * ((to - t) / 0.3).min(1.0)
            };
            (middle * 0.6 + top * 0.5) * swell * loud
        });
    }
    band.beat(0.15, 60.0 / beat);
    let clip = band.done("a piece");
    // Turned down, through other speakers, driven too hard, or across a room.
    let clip = if roll() > 0.88 { clip.in_a_room() } else { clip };
    let (gain, drive, tilt, noise) = (10f64.powf(-roll() * 1.6), 1.0 + (roll() - 0.6).max(0.0) * 6.0, (roll() - 0.5) * 1.2, (roll() - 0.8).max(0.0) * 0.01);
    let (mut low, mut dice) = (0.0, Dice(number));
    let sound = clip.sound.iter().map(|[left, _]| {
        let value = (f64::from(*left) * drive).tanh() / drive.tanh().max(0.8);
        low += (value - low) * 0.08;
        let value = ((value + (value - low * 2.0) * tilt * 0.5 + dice.noise() * noise) * gain) as f32;
        [value, value]
    });
    (Clip { sound: sound.collect(), ..clip }, beside)
}

/// What was felt at one moment, and what it ought to say about each kind: above nothing yes, below it no, and how much
/// that matters.
struct Lesson {
    at: f64,
    felt: [f32; FELT],
    says: [f32; KINDS],
}

fn lessons(clip: &Clip, beside: &[f64]) -> Vec<Lesson> {
    let mut all = vec![];
    Feeler::new(R).study(clip.sound.iter().map(|[left, _]| *left), |at, felt| {
        let near = |list: &[f64], from: f64, to: f64| list.iter().any(|played| (from..to).contains(&(at - played)));
        let says = std::array::from_fn(|kind| {
            let (played, [from, to]) = (&clip.truth.played[kind], KNOWN[kind]);
            if near(played, from, to) {
                1.0
            } else if kind > 2 && near(beside, -0.005, to + 0.05) || near(played, -0.005, to + 0.05) {
                // Too early to know, or too late to matter.
                0.0
            } else if kind == 2 && near(&clip.truth.played[1], -0.005, to + 0.05) {
                // A snare hisses like a hat, and a hat under a snare is easily missed.
                -HISS
            } else {
                -1.0
            }
        });
        assert!(felt.iter().all(|value| value.is_finite()), "a piece went out of hand after {at:.2} s");
        // The first moments are for finding out how loud it is.
        if at > 1.5 {
            all.push(Lesson { at, felt: *felt, says });
        }
    });
    all
}

/// One row of weights with where it begins, and what is needed to better it.
#[derive(Clone)]
struct Rows {
    from: usize,
    /// For every row its weights, and last where it begins.
    weights: Vec<f32>,
    slope: Vec<f32>,
    pace: Vec<[f32; 2]>,
}

impl Rows {
    fn new(from: usize, to: usize, dice: &mut Dice) -> Self {
        let size = (from + 1) * to;
        let spread = (2.0 / from as f64).sqrt();
        let weights = (0..size).map(|i| if i % (from + 1) == from { 0.0 } else { (dice.noise() * spread) as f32 }).collect();
        Self { from, weights, slope: vec![0.0; size], pace: vec![[0.0; 2]; size] }
    }

    fn row(&self, row: usize) -> &[f32] {
        &self.weights[row * (self.from + 1)..(row + 1) * (self.from + 1)]
    }

    fn sum(&self, row: usize, from: &[f32]) -> f32 {
        let weights = self.row(row);
        dot(&weights[..self.from], from) + weights[self.from]
    }

    fn learn(&mut self, row: usize, by: f32, from: &[f32]) {
        let slope = &mut self.slope[row * (self.from + 1)..(row + 1) * (self.from + 1)];
        slope[..self.from].iter_mut().zip(from).for_each(|(slope, from)| *slope += by * from);
        slope[self.from] += by;
    }

    /// One step down, the longer the steadier the way: Adam, with weights that fade when nobody needs them.
    fn step(&mut self, turn: i32, rate: f32) {
        let (first, second) = (1.0 - 0.9f32.powi(turn), 1.0 - 0.999f32.powi(turn));
        for ((weight, slope), pace) in self.weights.iter_mut().zip(&mut self.slope).zip(&mut self.pace) {
            pace[0] += (*slope - pace[0]) * 0.1;
            pace[1] += (*slope * *slope - pace[1]) * 0.001;
            *weight -= rate * (pace[0] / first / ((pace[1] / second).sqrt() + 1e-8) + 0.01 * *weight);
            *slope = 0.0;
        }
    }

    /// As it is written down: where each row begins, its scale, and a byte for every weight.
    fn write(&self, to: &mut Vec<u8>, less: impl Fn(usize) -> f32) {
        for row in 0..self.weights.len() / (self.from + 1) {
            let (weights, begin) = (&self.row(row)[..self.from], self.row(row)[self.from]);
            let scale = weights.iter().fold(1e-9f32, |most, weight| most.max(weight.abs())) / 127.0;
            to.extend((begin - less(row)).to_le_bytes());
            to.extend(scale.to_le_bytes());
            to.extend(weights.iter().map(|weight| ((weight / scale).round() as i8).cast_unsigned()));
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let ((a, more), (b, rest)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let mut sums = [0.0f32; 8];
    a.iter().zip(b).for_each(|(a, b)| (0..8).for_each(|i| sums[i] += a[i] * b[i]));
    sums.iter().sum::<f32>() + more.iter().zip(rest).map(|(a, b)| a * b).sum::<f32>()
}

struct Mind {
    middle: Rows,
    kinds: Rows,
}

impl Mind {
    fn think(&self, felt: &[f32], middle: &mut [f32; MIDDLE]) -> [f32; KINDS] {
        middle.iter_mut().enumerate().for_each(|(row, to)| *to = self.middle.sum(row, felt).max(0.0));
        std::array::from_fn(|kind| self.kinds.sum(kind, middle))
    }
}

/// How many were found, made up and missed, when it has to be at least this sure.
fn count(sure: &[(f64, f32)], least: f32, played: &[f64], alike: &[f64], kind: usize) -> [usize; 3] {
    let (mut found, mut last, mut held) = (vec![], f64::NEG_INFINITY, false);
    for (at, sure) in sure {
        let struck = *sure > least && !held && at - last > APART[kind];
        held = struck || held && *sure > least - 0.5;
        if struck {
            (last, held) = (*at, true);
            found.push(*at);
        }
    }
    let mut free = vec![true; played.len()];
    let mut wrong = 0;
    for at in &found {
        let near = |played: &f64| (-0.03..0.1).contains(&(at - played));
        match (0..played.len()).find(|i| free[*i] && near(&played[*i])) {
            Some(i) => free[i] = false,
            None if alike.iter().any(near) => {}
            None => wrong += 1,
        }
    }
    let missed = free.iter().zip(played).filter(|(free, at)| **free && **at > 1.6).count();
    [free.iter().filter(|free| !**free).count(), wrong, missed]
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let number = |name: &str, usual: usize| args.iter().position(|arg| arg == name).and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(usual);
    let (pieces, rounds) = (number("--pieces", 1000), number("--rounds", 24));
    if pieces < 10 || rounds == 0 {
        return Err("nobody learns anything from that".into());
    }
    let began = std::time::Instant::now();
    // The last tenth is not learnt, only asked about.
    let asked = pieces / 10;
    let all = each(&(0..pieces as u64).collect::<Vec<_>>(), |number| {
        let (clip, beside) = piece(*number, SECONDS);
        let mut lessons = lessons(&clip, &beside);
        if (*number as usize) < pieces - asked {
            // Most moments are alike. Those where something happens are all kept.
            let mut dice = Dice(*number);
            lessons.retain(|lesson| lesson.says.iter().any(|says| *says > -1.0) || dice.roll() < 0.3);
        }
        (lessons, clip.truth, beside)
    });
    let (learnt, asked) = all.split_at(pieces - asked);
    let usual_pieces = super::sounds::music();
    let known = each(&usual_pieces, |clip| (lessons(clip, &[]), clip.truth.clone(), vec![]));
    let lessons: Vec<&Lesson> = learnt.iter().flat_map(|(lessons, ..)| lessons).collect();
    println!("{} moments of {} pieces after {:.0} s", lessons.len(), learnt.len(), began.elapsed().as_secs_f64());

    let usual: Vec<[f32; 2]> = (0..FELT)
        .map(|i| {
            let mean = lessons.iter().map(|lesson| f64::from(lesson.felt[i])).sum::<f64>() / lessons.len() as f64;
            let far = lessons.iter().map(|lesson| (f64::from(lesson.felt[i]) - mean).powi(2)).sum::<f64>() / lessons.len() as f64;
            [mean as f32, (1.0 / far.sqrt().max(0.02)) as f32]
        })
        .collect();
    let near = |felt: &[f32; FELT]| -> [f32; FELT] { std::array::from_fn(|i| (felt[i] - usual[i][0]) * usual[i][1]) };

    let mut dice = Dice(3);
    let mut mind = Mind { middle: Rows::new(FELT, MIDDLE, &mut dice), kinds: Rows::new(MIDDLE, KINDS, &mut dice) };
    let mut order: Vec<usize> = (0..lessons.len()).collect();
    const TOGETHER: usize = 256;
    let turns = rounds * lessons.len() / TOGETHER;
    let mut turn = 0;
    for round in 0..rounds {
        for i in (1..order.len()).rev() {
            order.swap(i, (dice.roll() * (i + 1) as f64) as usize);
        }
        let mut wrong = 0.0;
        for some in order.chunks_exact(TOGETHER) {
            for i in some {
                let (felt, mut middle) = (near(&lessons[*i].felt), [0.0; MIDDLE]);
                let sure = mind.think(&felt, &mut middle);
                let mut back = [0.0f32; MIDDLE];
                for (kind, says) in lessons[*i].says.iter().enumerate() {
                    if *says == 0.0 {
                        continue;
                    }
                    let (part, yes) = (1.0 / (1.0 + (-sure[kind]).exp()), *says > 0.0);
                    let by = (part - f32::from(u8::from(yes))) * says.abs() / TOGETHER as f32;
                    wrong -= f64::from(if yes { part } else { 1.0 - part }.max(1e-6).ln() * says.abs());
                    back.iter_mut().zip(mind.kinds.row(kind)).for_each(|(back, weight)| *back += by * weight);
                    mind.kinds.learn(kind, by, &middle);
                }
                for row in 0..MIDDLE {
                    if middle[row] > 0.0 {
                        mind.middle.learn(row, back[row], &felt);
                    }
                }
            }
            turn += 1;
            let rate = 0.003 * (0.5 + 0.5 * (std::f32::consts::PI * turn as f32 / turns as f32).cos()) + 1e-5;
            mind.middle.step(turn, rate);
            mind.kinds.step(turn, rate);
        }
        println!("round {:2}: off by {:.4}, after {:.0} s", round + 1, wrong / lessons.len() as f64, began.elapsed().as_secs_f64());
    }

    // How sure is sure enough: what finds most and makes up least in pieces that were not learnt, those `hear` shows as well.
    let asked: Vec<_> = asked.iter().chain(&known).collect();
    let mut least = [0.0f32; KINDS];
    for (kind, name) in super::KINDS.iter().enumerate() {
        let said: Vec<Vec<(f64, f32)>> = asked
            .iter()
            .map(|(lessons, ..)| lessons.iter().map(|lesson| (lesson.at, mind.think(&near(&lesson.felt), &mut [0.0; MIDDLE])[kind])).collect())
            .collect();
        let score = |least: f32| {
            let mut sums = [0usize; 3];
            for (said, (_, truth, beside)) in said.iter().zip(&asked) {
                let alike: &[f64] = match kind {
                    3 | 4 => beside,
                    _ => &[],
                };
                sums.iter_mut().zip(count(said, least, &truth.played[kind], alike, kind)).for_each(|(sum, more)| *sum += more);
            }
            (200.0 * sums[0] as f64 / (2 * sums[0] + sums[1] + sums[2]).max(1) as f64, sums)
        };
        let tries = (-12..=20).map(|step| step as f32 * 0.2);
        least[kind] = tries.max_by(|a, b| score(*a).0.total_cmp(&score(*b).0)).unwrap_or(0.0);
        println!(
            "{name:7} {:.1} of 100 in {} pieces it did not learn, sure from {:.1}: {:?}",
            score(least[kind]).0,
            asked.len(),
            least[kind],
            score(least[kind]).1
        );
    }

    let mut bytes = vec![];
    usual.iter().flatten().for_each(|value| bytes.extend(value.to_le_bytes()));
    mind.middle.write(&mut bytes, |_| 0.0);
    mind.kinds.write(&mut bytes, |kind| least[kind]);
    std::fs::write("studio/src/feel/known.bin", &bytes)?;
    println!("{} bytes written, after {:.0} s", bytes.len(), began.elapsed().as_secs_f64());
    Ok(())
}
