//! Music with known answers: every kick, note and beat in it is written down. The four songs that come with Waveline say
//! what is played in them; the rest is made here, one short piece for every way of playing that is hard to hear.

use std::f64::consts::TAU;
use studio::demo::{Demo, Making, DEMOS};

pub const RATE: usize = 48_000;
const R: f64 = RATE as f64;

/// When everything is played, in seconds.
#[derive(Clone, Default)]
pub struct Truth {
    /// Kicks, snares, hats, bass notes and notes of the tune.
    pub played: [Vec<f64>; 5],
    pub beats: Vec<f64>,
    pub drops: Vec<f64>,
    /// Beats a minute from a second on. Nothing when there is no pulse.
    pub tempo: Vec<(f64, f64)>,
}

pub struct Clip {
    pub name: &'static str,
    pub sound: Vec<[f32; 2]>,
    /// How many samples a second takes.
    pub rate: f64,
    pub truth: Truth,
}

impl Clip {
    pub fn seconds(&self) -> f64 {
        self.sound.len() as f64 / self.rate
    }

    /// The same song in a file with other samples a second, each worked out from the thirty-two around it.
    pub fn at(&self, rate: f64) -> Self {
        let cut = (rate / self.rate).min(1.0) * 0.96;
        let sound = (0..(self.seconds() * rate) as usize).map(|i| {
            let at = i as f64 * self.rate / rate;
            let mut sum = [0.0f64; 2];
            for n in at as usize..at as usize + 32 {
                let (off, Some(from)) = (n as f64 - 15.0 - at, n.checked_sub(15).and_then(|n| self.sound.get(n))) else { continue };
                let x = off * std::f64::consts::PI * cut;
                let part = if x.abs() < 1e-9 { cut } else { cut * x.sin() / x } * (off * std::f64::consts::PI / 34.0).cos().powi(2);
                sum = [sum[0] + f64::from(from[0]) * part, sum[1] + f64::from(from[1]) * part];
            }
            sum.map(|value| value as f32)
        });
        Self { name: self.name, sound: sound.collect(), rate, truth: self.truth.clone() }
    }

    pub fn louder(&self, decibels: f64) -> Self {
        let gain = 10f64.powf(decibels / 20.0) as f32;
        Self { name: self.name, sound: self.sound.iter().map(|pair| pair.map(|value| value * gain)).collect(), rate: self.rate, truth: self.truth.clone() }
    }

    /// The same song out of a small speaker, heard by a microphone across the room: no deep bass, echoes, hum and hiss.
    pub fn in_a_room(&self) -> Self {
        let mut dice = Dice(77);
        let (mut low, mut high, mut hiss) = ([0.0f64; 2], 0.0f64, 0.0f64);
        let echoes = [(0.0, 1.0), (0.011, 0.45), (0.019, 0.38), (0.031, 0.3), (0.047, 0.22), (0.073, 0.16), (0.109, 0.1), (0.151, 0.06)];
        let mono: Vec<f64> = self.sound.iter().map(|[left, right]| f64::from(left + right) / 2.0).collect();
        let sound = (0..mono.len())
            .map(|i| {
                let heard: f64 = echoes.iter().filter_map(|(late, gain)| Some(mono[i.checked_sub((late * R) as usize)?] * gain)).sum();
                // Nothing under 90 Hz leaves such a speaker, and little over 9 kHz reaches the microphone.
                low[0] += (heard - low[0]) * (TAU * 90.0 / R);
                low[1] += (heard - low[0] - low[1]) * (TAU * 90.0 / R);
                high += (heard - low[0] - low[1] - high) * (1.0 - (-TAU * 9000.0 / R).exp());
                hiss += (dice.noise() - hiss) * 0.2;
                let hum = (i as f64 / R * 50.0 * TAU).sin() * 0.0012;
                let value = (high * 0.16 + hiss * 0.004 + hum) as f32;
                [value, value]
            })
            .collect();
        Self { name: self.name, sound, rate: self.rate, truth: self.truth.clone() }
    }
}

pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn noise(&mut self) -> f64 {
        self.roll() * 2.0 - 1.0
    }
}

pub fn hertz(note: f64) -> f64 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// Something to play on. Whatever is played is written down as well.
pub struct Band {
    sound: Vec<f64>,
    truth: Truth,
    pub dice: Dice,
    voices: Voices,
    /// How the instruments are set, for those that can be set.
    pub dials: [f64; 48],
}

/// What each part is played on.
#[derive(Clone, Copy)]
pub struct Voices {
    /// When, and how loud.
    pub kick: fn(&mut Band, f64, f64),
    pub snare: fn(&mut Band, f64, f64),
    pub clap: fn(&mut Band, f64, f64),
    /// And whether it is open.
    pub hat: fn(&mut Band, f64, f64, bool),
    /// When, which note, for how long and how loud.
    pub bass: fn(&mut Band, f64, f64, f64, f64),
    pub tune: fn(&mut Band, f64, f64, f64, f64),
}

pub const USUAL: Voices = Voices { kick: Band::thump, snare: Band::rattle, clap: Band::hands, hat: Band::hiss, bass: Band::saw, tune: Band::voice };

const KICK: usize = 0;
const SNARE: usize = 1;
const HAT: usize = 2;
const BASS: usize = 3;
const TUNE: usize = 4;

impl Band {
    fn new(seconds: f64) -> Self {
        Self::on(seconds, USUAL, 11)
    }

    pub fn on(seconds: f64, voices: Voices, dice: u64) -> Self {
        Self { sound: vec![0.0; (seconds * R) as usize], truth: Truth::default(), dice: Dice(dice), voices, dials: [0.0; 48] }
    }

    pub fn kick(&mut self, at: f64, loud: f64) {
        self.truth.played[KICK].push(at);
        (self.voices.kick)(self, at, loud);
    }

    pub fn snare(&mut self, at: f64, loud: f64) {
        self.truth.played[SNARE].push(at);
        (self.voices.snare)(self, at, loud);
    }

    fn clap(&mut self, at: f64, loud: f64) {
        self.truth.played[SNARE].push(at);
        (self.voices.clap)(self, at, loud);
    }

    pub fn hat(&mut self, at: f64, loud: f64, open: bool) {
        self.truth.played[HAT].push(at);
        (self.voices.hat)(self, at, loud, open);
    }

    pub fn bass(&mut self, at: f64, note: f64, seconds: f64, loud: f64) {
        self.truth.played[BASS].push(at);
        (self.voices.bass)(self, at, note, seconds, loud);
    }

    pub fn sing(&mut self, at: f64, note: f64, seconds: f64, loud: f64) {
        self.truth.played[TUNE].push(at);
        (self.voices.tune)(self, at, note, seconds, loud);
    }

    /// Writes down that it has one tempo from its first beat to its end.
    pub fn beat(&mut self, first: f64, bpm: f64) {
        let end = self.sound.len() as f64 / R;
        self.truth.beats = (0..).map(|n| first + f64::from(n) * 60.0 / bpm).take_while(|at| *at < end).collect();
        self.truth.tempo = vec![(0.0, bpm)];
    }

    /// Adds a sound, made by what `make` says for every second since it began.
    pub fn add(&mut self, at: f64, seconds: f64, mut make: impl FnMut(f64, &mut Dice) -> f64) {
        let from = (at * R) as usize;
        for i in 0..(seconds * R) as usize {
            let Some(to) = self.sound.get_mut(from + i) else { return };
            *to += make(i as f64 / R, &mut self.dice);
        }
    }

    fn thump(&mut self, at: f64, loud: f64) {
        let mut turns = 0.0;
        self.add(at, 0.32, |t, dice| {
            turns += (48.0 + 120.0 * (-t / 0.018).exp()) / R;
            let click = if t < 0.004 { dice.noise() * 0.25 } else { 0.0 };
            loud * ((turns * TAU).sin() * (-t / 0.11).exp() * 0.8 + click)
        });
    }

    fn rattle(&mut self, at: f64, loud: f64) {
        let mut low = 0.0;
        self.add(at, 0.3, |t, dice| {
            let noise = dice.noise();
            low += (noise - low) * 0.14;
            loud * ((t * 190.0 * TAU).sin() * (-t / 0.05).exp() * 0.35 + (noise - low) * (-t / 0.075).exp() * 0.34)
        });
    }

    fn hands(&mut self, at: f64, loud: f64) {
        let (mut low, mut band) = (0.0, 0.0);
        self.add(at, 0.3, |t, dice| {
            // Three hands and then the room.
            let hands = if t < 0.027 { (-(t % 0.009) / 0.003).exp() } else { (-(t - 0.027) / 0.07).exp() };
            let g = 2.0 * (std::f64::consts::PI * 1300.0 / R).sin();
            low += g * band;
            band += g * (dice.noise() - low - band * 0.8);
            loud * band * hands * 0.55
        });
    }

    fn hiss(&mut self, at: f64, loud: f64, open: bool) {
        let (mut a, mut b) = (0.0, 0.0);
        self.add(at, if open { 0.4 } else { 0.12 }, |t, dice| {
            let noise = dice.noise();
            a += (noise - a) * 0.6;
            b += (noise - a - b) * 0.6;
            loud * (noise - a - b) * (-t / if open { 0.11 } else { 0.022 }).exp() * 0.42
        });
    }

    /// A saw through a filter that closes, the way most basses sound.
    fn saw(&mut self, at: f64, note: f64, seconds: f64, loud: f64) {
        let (mut turns, mut low, mut lower) = (0.0, 0.0, 0.0);
        self.add(at, seconds + 0.03, |t, _| {
            turns += hertz(note) / R;
            let open = 1.0 - (-TAU * (160.0 + 700.0 * (-t / 0.12).exp()) / R).exp();
            low += ((turns % 1.0) * 2.0 - 1.0 - low) * open;
            lower += (low - lower) * open;
            loud * lower * (t / 0.005).min(1.0) * (1.0 - ((t - seconds) / 0.03).clamp(0.0, 1.0)) * 0.5
        });
    }

    /// A singer: a soft beginning, a wavering pitch and a vowel.
    fn voice(&mut self, at: f64, note: f64, seconds: f64, loud: f64) {
        let mut turns = 0.0;
        self.add(at, seconds, |t, _| {
            let waver = 0.35 * (t * 5.4 * TAU).sin() * ((t - 0.15) / 0.2).clamp(0.0, 1.0);
            let pitch = hertz(note + waver);
            turns += pitch / R;
            let voice: f64 = (1..14)
                .map(|n| {
                    let at = f64::from(n) * pitch;
                    let vowel = (-((at - 650.0) / 260.0).powi(2)).exp()
                        + 0.6 * (-((at - 1150.0) / 300.0).powi(2)).exp()
                        + 0.2 * (-((at - 2700.0) / 500.0).powi(2)).exp();
                    (vowel + 0.05) * (turns * f64::from(n) * TAU).sin() / f64::from(n).sqrt()
                })
                .sum();
            loud * voice * (t / 0.035).min(1.0) * ((seconds - t) / 0.06).clamp(0.0, 1.0) * 0.3
        });
    }

    fn keys(&mut self, at: f64, note: f64, loud: f64, tune: bool) {
        if tune {
            self.truth.played[TUNE].push(at);
        }
        self.add(at, 1.6, |t, _| {
            let string = |n: f64| (t * hertz(note) * n * TAU).sin() * (-t * (1.6 + n * 1.1)).exp() / n;
            loud * (1..8).map(|n| string(f64::from(n))).sum::<f64>() * (t / 0.003).min(1.0) * 0.28
        });
    }

    pub fn pad(&mut self, at: f64, notes: &[f64], seconds: f64, loud: f64) {
        for (i, note) in notes.iter().enumerate() {
            let mut low = 0.0;
            self.add(at, seconds, |t, _| {
                let saw = |off: f64| ((t * hertz(note + off) + i as f64 * 0.31) % 1.0) * 2.0 - 1.0;
                low += (saw(0.06) + saw(-0.05) - low) * 0.12;
                loud * low * (t / 0.4).min(1.0) * ((seconds - t) / 0.3).clamp(0.0, 1.0) * 0.07
            });
        }
    }

    pub fn done(mut self, name: &'static str) -> Clip {
        for list in &mut self.truth.played {
            list.sort_by(f64::total_cmp);
            list.dedup_by(|next, before| *next - *before < 0.03);
        }
        let peak = self.sound.iter().fold(1e-9f64, |peak, value| peak.max(value.abs()));
        let gain = (0.8 / peak).min(1.0);
        Clip { name, sound: self.sound.iter().map(|value| [(value * gain) as f32; 2]).collect(), rate: R, truth: self.truth }
    }
}

/// How a piece is played: one character for every sixteenth, a digit is how hard and anything else a rest.
pub struct Style {
    pub name: &'static str,
    pub bpm: f64,
    /// Sixteenths in a bar.
    pub bar: usize,
    /// How late every second sixteenth is, in parts of one.
    pub swing: f64,
    /// How unevenly somebody plays, in seconds.
    pub loose: f64,
    pub kick: &'static str,
    pub snare: &'static str,
    pub clap: &'static str,
    pub hat: &'static str,
    pub open: &'static str,
    pub bass: &'static str,
    pub sings: bool,
    pub pad: f64,
}

pub const STYLES: [Style; 9] = [
    Style {
        name: "house",
        bpm: 124.0,
        bar: 16,
        swing: 0.0,
        loose: 0.0,
        kick: "9...9...9...9...",
        snare: "",
        clap: "....8.......8...",
        hat: "3.3.3.3.3.3.3.3.",
        open: "..6...6...6...6.",
        bass: "..7...7...7..5..",
        sings: true,
        pad: 1.0,
    },
    Style {
        name: "techno",
        bpm: 134.0,
        bar: 16,
        swing: 0.0,
        loose: 0.0,
        kick: "9...9...9...9...",
        snare: "",
        clap: "",
        hat: "5353535353535353",
        open: "",
        bass: ".777.777.777.777",
        sings: false,
        pad: 0.6,
    },
    Style {
        name: "rock",
        bpm: 96.0,
        bar: 16,
        swing: 0.0,
        loose: 0.014,
        kick: "9.....7.9.7.....",
        snare: "....9.......9...",
        clap: "",
        hat: "6.4.6.4.6.4.6.4.",
        open: "",
        bass: "8.6.6.6.8.6.6.6.",
        sings: true,
        pad: 1.6,
    },
    Style {
        name: "hip hop",
        bpm: 88.0,
        bar: 16,
        swing: 0.24,
        loose: 0.01,
        kick: "9..5....9.7.....",
        snare: "....9.......9..3",
        clap: "",
        hat: "5.5.5.5.5.5.5.55",
        open: "",
        bass: "8.....6.8...5...",
        sings: true,
        pad: 0.8,
    },
    Style {
        name: "trap",
        bpm: 140.0,
        bar: 16,
        swing: 0.0,
        loose: 0.0,
        kick: "9.....8...8.....",
        snare: "",
        clap: "........9.......",
        hat: "6.4.6.4.6.446444",
        open: "",
        bass: "9.........8.....",
        sings: true,
        pad: 0.7,
    },
    Style {
        name: "drum and bass",
        bpm: 174.0,
        bar: 16,
        swing: 0.0,
        loose: 0.004,
        kick: "9.........8.....",
        snare: "....9.......9...",
        clap: "",
        hat: "5.5.5.5.5.5.5.5.",
        open: "",
        bass: "8.......6.......",
        sings: false,
        pad: 1.0,
    },
    Style {
        name: "waltz",
        bpm: 108.0,
        bar: 12,
        swing: 0.0,
        loose: 0.01,
        kick: "8...........",
        snare: "....4...4...",
        clap: "",
        hat: "..3...3...3.",
        open: "",
        bass: "8...........",
        sings: true,
        pad: 1.0,
    },
    Style {
        name: "one drop",
        bpm: 76.0,
        bar: 16,
        swing: 0.12,
        loose: 0.012,
        kick: "........9.......",
        snare: "........7.......",
        clap: "",
        hat: "5.4.5.4.5.4.5.4.",
        open: "",
        bass: "8..6....8.6.....",
        sings: true,
        pad: 0.8,
    },
    Style {
        name: "funk",
        bpm: 110.0,
        bar: 16,
        swing: 0.08,
        loose: 0.006,
        kick: "9.8....7..9..7..",
        snare: "....9..3.3..9..3",
        clap: "",
        hat: "7575757575757575",
        open: "",
        bass: "9..7..5.8.6..7..",
        sings: false,
        pad: 0.5,
    },
];

const ROOTS: [f64; 4] = [33.0, 29.0, 36.0, 31.0];
const TUNES: [f64; 8] = [69.0, 72.0, 71.0, 67.0, 64.0, 67.0, 69.0, 76.0];

impl Style {
    /// Plays from one second to another. `drums` says whether anybody drums at that time.
    pub fn play(&self, band: &mut Band, [from, to]: [f64; 2], drums: impl Fn(f64) -> bool) {
        let beat = 60.0 / self.bpm;
        let step = beat / 4.0;
        let marks = |text: &str| text.bytes().map(|mark| f64::from(mark.wrapping_sub(b'0').min(10) % 10) / 9.0).collect::<Vec<_>>();
        let parts = [self.kick, self.snare, self.clap, self.hat, self.open, self.bass].map(marks);
        band.truth.tempo.push((from, self.bpm));
        for n in 0.. {
            let at = from + n as f64 * step;
            if at >= to - 0.01 {
                break;
            }
            if n % 4 == 0 {
                band.truth.beats.push(at);
            }
            let (place, bar) = (n % self.bar, n / self.bar);
            let root = ROOTS[bar % 4];
            let late = if n % 2 == 1 { self.swing * step } else { 0.0 };
            for (kind, part) in parts.iter().enumerate() {
                let hard = part.get(place).copied().unwrap_or(0.0);
                if hard == 0.0 {
                    continue;
                }
                let at = (at + late + band.dice.noise() * self.loose).max(0.0);
                match kind {
                    0 if drums(at) => band.kick(at, hard),
                    1 if drums(at) => band.snare(at, hard),
                    2 if drums(at) => band.clap(at, hard),
                    3 if drums(at) => band.hat(at, hard * 0.5, false),
                    4 if drums(at) => band.hat(at, hard * 0.5, true),
                    5 => band.bass(at, root, step * 1.8, hard * 0.7),
                    _ => {}
                }
            }
            if self.sings && n % 8 == 4 {
                band.sing(at, TUNES[(n / 8) % 8], step * 6.0, 0.55);
            }
            if place == 0 && self.pad > 0.0 {
                band.pad(at, &[root + 24.0, root + 27.0, root + 31.0], step * self.bar as f64, self.pad);
            }
        }
    }
}

pub fn always(_: f64) -> bool {
    true
}

/// Every piece there is to be heard, in a fixed order.
pub fn names() -> Vec<&'static str> {
    STYLES.iter().map(|style| style.name).chain(["piano and voice", "two tempos", "breakdown and drop"]).chain(DEMOS.iter().map(|demo| demo.title)).collect()
}

/// All of them.
pub fn music() -> Vec<Clip> {
    super::each(&names(), |name| piece(name).expect("a piece with this name"))
}

pub fn piece(name: &str) -> Option<Clip> {
    if let Some(style) = STYLES.iter().find(|style| style.name == name) {
        let mut band = Band::new(30.0);
        style.play(&mut band, [0.0, 30.0], always);
        return Some(band.done(style.name));
    }
    if let Some(demo) = DEMOS.iter().find(|demo| demo.title == name) {
        return Some(shown(demo));
    }
    Some(match name {
        "piano and voice" => piano(),
        "two tempos" => faster(),
        "breakdown and drop" => landing(),
        _ => return None,
    })
}

/// Piano and a voice, and nobody drums.
fn piano() -> Clip {
    let mut band = Band::new(30.0);
    let beat = 60.0 / 72.0;
    for n in 0..36 {
        let at = f64::from(n) * beat;
        let root = ROOTS[n as usize / 4 % 4] + 12.0;
        band.truth.beats.push(at);
        band.keys(at, root + [0.0, 7.0, 12.0, 7.0][n as usize % 4], 0.6, false);
        band.keys(at + beat / 2.0, root + 15.0, 0.35, false);
        if n % 2 == 1 {
            band.sing(at, TUNES[n as usize / 2 % 8], beat * 1.7, 0.8);
        }
    }
    band.truth.tempo.push((0.0, 72.0));
    band.done("piano and voice")
}

/// Faster from the middle on.
fn faster() -> Clip {
    let mut band = Band::new(40.0);
    STYLES[2].play(&mut band, [0.0, 20.0], always);
    Style { bpm: 122.0, ..STYLES[0] }.play(&mut band, [20.0, 40.0], always);
    band.done("two tempos")
}

/// The drums leave for twelve seconds, something climbs, and it all lands again.
fn landing() -> Clip {
    let mut band = Band::new(48.0);
    let bar = 4.0 * 60.0 / 124.0;
    let (gone, back) = (bar * 10.0, bar * 16.0);
    let played = band.sound.len() as f64 / R;
    Style { bass: "", ..STYLES[0] }.play(&mut band, [0.0, played], |at| !(gone - 0.01..back - 0.01).contains(&at));
    for n in 0..(played / bar * 4.0) as usize {
        let at = n as f64 * bar / 4.0;
        if !(gone - 0.01..back - 0.01).contains(&at) {
            band.bass(at + bar / 8.0, ROOTS[n / 4 % 4], 0.2, 0.7);
        }
    }
    let (mut low, climb) = (0.0, back - gone);
    band.add(gone, climb, |t, dice| {
        let noise = dice.noise();
        low += (noise - low) * (0.75 - 0.65 * t / climb);
        (noise - low) * (t / climb).powi(2) * 0.3
    });
    band.truth.drops.push(back);
    band.done("breakdown and drop")
}

/// A song that comes with Waveline.
fn shown(demo: &Demo) -> Clip {
    let mut making = Making::new(demo, R);
    let mut sound = vec![];
    while !making.done() {
        let [left, right] = making.step();
        sound.extend(left.iter().zip(right).map(|(left, right)| [*left, *right]));
    }
    // The last bars fade, and are no test of anything.
    let seconds = (demo.seconds() - 6.0).min(80.0);
    sound.truncate((seconds * R) as usize);
    let studio::demo::Played { kicks, snares, hats, bass, tune } = demo.played();
    let played = [kicks, snares, hats, bass, tune].map(|list| list.into_iter().filter(|at| *at < seconds).collect());
    let beats = (0..).map(|n| f64::from(n) * demo.beat()).take_while(|at| *at < seconds).collect();
    Clip { name: demo.title, sound, rate: R, truth: Truth { played, beats, drops: vec![], tempo: vec![(0.0, 60.0 / demo.beat())] } }
}

/// One instrument at a time, twice a second, in the order of [`Truth::played`].
pub fn alone(voices: Option<Voices>) -> [Clip; 5] {
    let names = ["kick alone", "snare alone", "hat alone", "bass alone", "voice alone"];
    std::array::from_fn(|kind| {
        let mut band = Band::on(16.0, voices.unwrap_or(USUAL), 11);
        for n in 0..28 {
            let at = 1.0 + f64::from(n) * 0.5;
            match kind {
                KICK => band.kick(at, 0.9),
                SNARE => band.snare(at, 0.9),
                HAT => band.hat(at, 0.6, n % 4 == 3),
                BASS => band.bass(at, ROOTS[n as usize % 4], 0.4, 0.8),
                _ => band.sing(at, TUNES[n as usize % 8], 0.44, 0.9),
            }
        }
        band.done(names[kind])
    })
}

/// What is no music at all: nothing, a quiet room, a loud fan, the hum of a cable.
pub fn nothing() -> [Clip; 4] {
    let make = |name, seconds: f64, make: &mut dyn FnMut(f64, &mut Dice) -> f64| {
        let mut band = Band::new(seconds);
        band.add(0.0, seconds, |t, dice| make(t, dice));
        band.done(name)
    };
    let (mut a, mut b) = (0.0, 0.0);
    [
        make("silence", 10.0, &mut |_, _| 0.0),
        make("a quiet room", 30.0, &mut |t, dice| {
            a += (dice.noise() - a) * 0.08;
            a * 0.012 + (t * 50.0 * TAU).sin() * 0.0006
        }),
        make("a fan", 30.0, &mut |_, dice| {
            b += (dice.noise() - b) * 0.1;
            b * 0.12
        }),
        make("a hum", 20.0, &mut |t, _| (t * 50.0 * TAU).sin() * 0.02 + (t * 150.0 * TAU).sin() * 0.008),
    ]
}

/// A pure tone, or two of them.
pub fn tones(notes: &[f64]) -> Clip {
    let mut band = Band::new(1.5);
    band.add(0.0, 1.5, |t, _| notes.iter().map(|note| (t * hertz(*note) * TAU).sin() * 0.25).sum());
    band.done("tones")
}
