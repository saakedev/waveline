//! Music that is held back. The hearing is made better with the pieces in [`super::sounds`], and whoever does that must
//! not look at how it does here piece by piece: only the sums are shown. Everything in it is played on something else, in
//! other rhythms and at other speeds, so doing well there by knowing those pieces is worth nothing here.

use super::sounds::{always, hertz, Band, Clip, Style, Voices, RATE};
use std::f64::consts::{PI, TAU};

const R: f64 = RATE as f64;

/// Lets through what is near a pitch. Twice as wide when `narrow` is halved.
struct Near {
    low: f64,
    band: f64,
    g: f64,
    narrow: f64,
}

impl Near {
    fn new(hertz: f64, narrow: f64) -> Self {
        Self { low: 0.0, band: 0.0, g: 2.0 * (PI * hertz / R).sin(), narrow }
    }
    /// What is low, what is near, and what is high.
    fn push(&mut self, value: f64) -> [f64; 3] {
        self.low += self.g * self.band;
        let high = value - self.low - self.band / self.narrow;
        self.band += self.g * high;
        [self.low, self.band, high]
    }
}

/// Drums of wood and skin.
mod wood {
    use super::*;

    pub fn kick(band: &mut Band, at: f64, loud: f64) {
        let mut felt = Near::new(2200.0, 0.8);
        band.add(at, 0.25, |t, dice| {
            let skin = (t * 62.0 * TAU).sin() * (-t / 0.07).exp() * 0.6 + (t * 97.0 * TAU).sin() * (-t / 0.035).exp() * 0.35;
            loud * (skin * (t / 0.001).min(1.0) + felt.push(dice.noise())[0] * (-t / 0.006).exp() * 0.3)
        });
    }

    pub fn snare(band: &mut Band, at: f64, loud: f64) {
        let mut wires = Near::new(3400.0, 0.6);
        band.add(at, 0.35, |t, dice| {
            let skin = ((t * 225.0 * TAU).sin() + 0.6 * (t * 342.0 * TAU).sin()) * (-t / 0.045).exp() * 0.28;
            let [_, near, high] = wires.push(dice.noise());
            loud * (skin + (near * 0.24 + high * 0.1) * (t / 0.002).min(1.0) * (-t / 0.1).exp())
        });
    }

    /// The stick on the rim.
    pub fn rim(band: &mut Band, at: f64, loud: f64) {
        let mut wood = Near::new(1750.0, 5.0);
        band.add(at, 0.12, |t, dice| {
            let hit = if t < 0.003 { dice.noise() } else { 0.0 };
            loud * (wood.push(hit)[1] * 1.1 + dice.noise() * (-t / 0.012).exp() * 0.2)
        });
    }

    pub fn shaker(band: &mut Band, at: f64, loud: f64, open: bool) {
        let mut seeds = Near::new(7800.0, 1.2);
        let long = if open { 0.09 } else { 0.035 };
        band.add(at, 0.3, |t, dice| loud * seeds.push(dice.noise())[1] * (t / 0.009).min(1.0) * (-t / long).exp() * 0.5);
    }

    /// A string that is plucked, or a finger on a bass.
    pub fn string(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
        let long = (R / hertz(note)) as usize;
        let mut wire: Vec<f64> = vec![];
        let (mut i, mut dull) = (0usize, 0.0);
        band.add(at, seconds + 0.08, |t, dice| {
            if wire.is_empty() {
                wire = (0..long.max(2))
                    .map(|_| {
                        dull += (dice.noise() - dull) * 0.35;
                        dull
                    })
                    .collect();
            }
            let (here, next) = (i % wire.len(), (i + 1) % wire.len());
            i += 1;
            let value = wire[here];
            wire[here] = (wire[here] * 0.5 + wire[next] * 0.5) * 0.997;
            loud * value * (1.0 - ((t - seconds) / 0.08).clamp(0.0, 1.0)) * 1.1
        });
    }
}

/// Machines, other ones.
mod metal {
    use super::*;

    /// Long and deep, with hardly a click.
    pub fn kick(band: &mut Band, at: f64, loud: f64) {
        let mut turns = 0.0;
        band.add(at, 0.5, |t, _| {
            turns += (43.0 + 70.0 * (-t / 0.03).exp()) / R;
            loud * (turns * TAU).sin() * (t / 0.002).min(1.0) * (-t / 0.2).exp() * 0.85
        });
    }

    pub fn snare(band: &mut Band, at: f64, loud: f64) {
        let mut snap = Near::new(1900.0, 0.7);
        band.add(at, 0.25, |t, dice| {
            let body = (t * (168.0 + 90.0 * (-t / 0.012).exp()) * TAU).sin() * (-t / 0.06).exp() * 0.4;
            let [_, near, high] = snap.push(dice.noise());
            loud * (body + (near * 0.18 + high * 0.13) * (-t / 0.055).exp())
        });
    }

    /// Fingers.
    pub fn snap(band: &mut Band, at: f64, loud: f64) {
        let mut near = Near::new(2500.0, 2.0);
        band.add(at, 0.2, |t, dice| loud * near.push(dice.noise())[1] * (-t / 0.03).exp() * 0.75);
    }

    /// Six beating tones, as in the old machines.
    pub fn hat(band: &mut Band, at: f64, loud: f64, open: bool) {
        let mut thin = [Near::new(8200.0, 0.9), Near::new(8200.0, 0.9)];
        let long = if open { 0.16 } else { 0.03 };
        band.add(at, long * 4.0, |t, _| {
            let ring: f64 = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0].iter().map(|hertz| if (t * hertz * 2.0) % 1.0 < 0.5 { 1.0 } else { -1.0 }).sum();
            let [first, second] = &mut thin;
            loud * second.push(first.push(ring / 6.0)[2])[2] * (-t / long).exp() * 1.3
        });
    }

    /// Hardly more than one low tone.
    pub fn bass(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
        band.add(at, seconds + 0.04, |t, _| {
            let tone = (t * hertz(note + 4.0) * TAU).sin();
            loud * (tone * 1.4).tanh() * (t / 0.008).min(1.0) * (1.0 - ((t - seconds) / 0.04).clamp(0.0, 1.0)) * 0.6
        });
    }

    /// A tone that is shaken by another one.
    pub fn bell(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
        band.add(at, seconds + 0.2, |t, _| {
            let by = (t * hertz(note) * 2.0 * TAU).sin() * 2.2 * (-t / 0.15).exp();
            loud * (t * hertz(note) * TAU + by).sin() * (t / 0.004).min(1.0) * (-t / 0.35).exp() * 0.5
        });
    }

    pub fn square(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
        let mut dark = Near::new(2600.0, 1.1);
        band.add(at, seconds, |t, _| {
            let edge = if (t * hertz(note)) % 1.0 < 0.42 { 1.0 } else { -1.0 };
            loud * dark.push(edge)[0] * (t / 0.012).min(1.0) * ((seconds - t) / 0.05).clamp(0.0, 1.0) * 0.28
        });
    }

    /// Breath and a pipe.
    pub fn flute(band: &mut Band, at: f64, note: f64, seconds: f64, loud: f64) {
        let mut breath = Near::new(hertz(note), 6.0);
        band.add(at, seconds, |t, dice| {
            let pipe = (t * hertz(note) * TAU).sin() + 0.3 * (t * hertz(note) * 2.0 * TAU).sin() + 0.12 * (t * hertz(note) * 3.0 * TAU).sin();
            let air = breath.push(dice.noise())[1] * 0.12;
            loud * (pipe * 0.4 + air) * (t / 0.05).min(1.0) * ((seconds - t) / 0.08).clamp(0.0, 1.0)
        });
    }
}

const WOOD: Voices = Voices { kick: wood::kick, snare: wood::snare, clap: wood::rim, hat: wood::shaker, bass: wood::string, tune: wood::string };
const METAL: Voices = Voices { kick: metal::kick, snare: metal::snare, clap: metal::snap, hat: metal::hat, bass: metal::bass, tune: metal::square };

const BLANK: Style =
    Style { name: "", bpm: 100.0, bar: 16, swing: 0.0, loose: 0.0, kick: "", snare: "", clap: "", hat: "", open: "", bass: "", sings: true, pad: 0.6 };

pub fn music() -> Vec<Clip> {
    let played = [
        (
            Style {
                name: "disco",
                bpm: 117.0,
                loose: 0.006,
                kick: "8...8...8...8...",
                snare: "....8.......8...",
                hat: "4.7.4.7.4.7.4.7.",
                bass: "7..77..77..77.7.",
                ..BLANK
            },
            WOOD,
        ),
        (
            Style {
                name: "dembow",
                bpm: 94.0,
                kick: "9...9...9...9...",
                snare: "...7..7....7..7.",
                hat: "3.3.3.3.3.3.3.3.",
                bass: "8.....8.8.....8.",
                ..BLANK
            },
            METAL,
        ),
        (
            Style {
                name: "blues in twelve",
                bpm: 122.0,
                bar: 24,
                loose: 0.013,
                kick: "8...........7...6.......",
                snare: "........8...........8...",
                hat: "5...4...5...4...5...4...",
                bass: "8.......6...7.......6...",
                ..BLANK
            },
            WOOD,
        ),
        (
            Style {
                name: "bossa",
                bpm: 136.0,
                loose: 0.009,
                kick: "7.....57....57..",
                clap: "6..6...6..6..6..",
                hat: "4343434343434343",
                bass: "7.....67....67..",
                ..BLANK
            },
            WOOD,
        ),
        (
            Style {
                name: "metal",
                bpm: 164.0,
                loose: 0.007,
                kick: "9.99..9.9.99..9.",
                snare: "....9.......9...",
                hat: "7...7...7...7...",
                bass: "8.88..8.8.88..8.",
                sings: false,
                pad: 1.4,
                ..BLANK
            },
            WOOD,
        ),
        (
            Style {
                name: "two step",
                bpm: 131.0,
                swing: 0.18,
                kick: "9.........8.....",
                clap: "....8.......8...",
                hat: "..5..45...5..45.",
                open: "......5.......5.",
                bass: "8..6......7..6..",
                ..BLANK
            },
            Voices { tune: metal::bell, ..METAL },
        ),
        (
            Style {
                name: "drive",
                bpm: 104.0,
                kick: "9...9...9...9...",
                snare: "....9.......9...",
                hat: "4.4.4.4.4.4.4.4.",
                bass: "7777777777777777",
                pad: 1.2,
                ..BLANK
            },
            METAL,
        ),
        (
            Style {
                name: "lazy",
                bpm: 82.0,
                swing: 0.3,
                loose: 0.016,
                kick: "9......7..8.....",
                snare: "....8.......8...",
                hat: "5...5...5...5..4",
                bass: "8......6..7.....",
                ..BLANK
            },
            Voices { bass: metal::bass, tune: metal::flute, ..WOOD },
        ),
        (
            Style {
                name: "five",
                bpm: 148.0,
                bar: 20,
                loose: 0.005,
                kick: "9.......7...8.......",
                snare: "........8.......8...",
                hat: "5.4.5.4.5.4.5.4.5.4.",
                bass: "8.....6.7...8.......",
                ..BLANK
            },
            METAL,
        ),
        (Style { name: "guitar and flute", bpm: 88.0, bass: "7.......6.......", pad: 0.3, ..BLANK }, Voices { tune: metal::flute, ..WOOD }),
    ];
    let all = played.into_iter().enumerate();
    all.map(|(i, (style, voices))| {
        let mut band = Band::on(30.0, voices, 400 + i as u64);
        style.play(&mut band, [0.0, 30.0], always);
        band.done(style.name)
    })
    .collect()
}

/// One of them at a time, on the drums of wood and on the other machines.
pub fn alone() -> [[Clip; 5]; 2] {
    [WOOD, METAL].map(|voices| super::sounds::alone(Some(voices)))
}
