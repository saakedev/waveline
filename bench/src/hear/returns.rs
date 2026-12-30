//! Songs in which the bass leaves and comes back, and others in which it only rests, each with its answer:
//!   cargo run --release -p bench -- returns
//! For every kind of song it says how many returns were found, how many were made up and how late they were, at several
//! speeds of the screen. `--keep file.json` and `--against file.json` go as with `hear`. `--other` plays them in other
//! keys, at other tempos and on other instruments, for whoever wants to know whether it holds for more than these.
//! `--at 60` stays with one speed. `--heard folder` keeps what was heard, which takes nearly all of the time, so a change
//! in `stage/src/story.rs` can be tried again at once. After one in `studio/src/feel` the folder has to go.

use super::sounds::{hertz, Band, Clip, Style, STYLES};
use super::{each, part, Numbers, Score};
use stage::frame::Hits;
use stage::Frame;
use std::error::Error;
use std::f64::consts::TAU;
use std::path::Path;
use std::time::Instant;
use studio::feel::Feeler;
use studio::tail::Tail;

/// What somebody does while it plays.
#[derive(Clone, Copy)]
enum Does {
    /// Stops it for so many seconds.
    Pause(f64),
    /// Goes to another place in the song, or chooses another sound to listen to.
    Seek,
}

struct Case {
    clip: Clip,
    /// When, in seconds of the sound.
    does: Vec<(f64, Does)>,
}

/// How a song is made this time.
#[derive(Clone, Copy)]
struct Way {
    /// How much faster, and how many notes higher.
    pace: f64,
    up: f64,
    /// A bass that is hardly more than one tone, and not a saw.
    round: bool,
    /// What carries on while the bass is gone: pads and a tune, hats and a tune, or a voice alone.
    over: usize,
    dice: u64,
}

const WAYS: [Way; 3] = [
    Way { pace: 1.0, up: 0.0, round: false, over: 0, dice: 1 },
    Way { pace: 0.92, up: 3.0, round: true, over: 1, dice: 2 },
    Way { pace: 1.09, up: -2.0, round: false, over: 2, dice: 3 },
];
const OTHERS: [Way; 4] = [
    Way { pace: 0.96, up: 5.0, round: false, over: 1, dice: 11 },
    Way { pace: 1.05, up: 1.0, round: true, over: 2, dice: 12 },
    Way { pace: 1.13, up: -1.0, round: true, over: 0, dice: 13 },
    Way { pace: 0.88, up: 2.0, round: false, over: 2, dice: 14 },
];

const KINDS: [&str; 28] = [
    "long break, then short ones",
    "one bar gone, again and again",
    "soft pickup before it",
    "soft kicks before it",
    "half-time drop",
    "808 with long tails",
    "808 that slides",
    "very quiet master",
    "very loud master",
    "pad in the bass in the break",
    "faster after the break",
    "begins on the drop",
    "begins without bass",
    "a beat of silence before it",
    "paused in the break",
    "paused in the groove",
    "moved within the groove",
    "moved into the break",
    "next song begins without bass",
    "next song goes right on",
    "fills without bass",
    "grooves with rests",
    "a bass note every two bars",
    "one kick in the break",
    "a rest every two bars",
    "a rest every four bars",
    "softer after the break",
    "everything fades in the break",
];

/// One song being made. Everything is counted in beats of four sixteenths.
struct Making {
    band: Band,
    way: Way,
    beat: f64,
    drops: Vec<f64>,
}

impl Making {
    fn new(beats: f64, bpm: f64, way: Way) -> Self {
        let beat = 60.0 / (bpm * way.pace);
        Self { band: Band::on(beats * beat, super::sounds::USUAL, way.dice), way, beat, drops: vec![] }
    }

    fn low(&mut self, at: f64, note: f64, long: f64, loud: f64) {
        let (at, note, seconds) = (at * self.beat, note + self.way.up, long * self.beat);
        if self.way.round {
            self.band.add(at, seconds + 0.04, |t, _| {
                loud * (t * hertz(note) * TAU).sin() * (t / 0.006).min(1.0) * (1.0 - ((t - seconds) / 0.04).clamp(0.0, 1.0)) * 0.55
            });
        } else {
            self.band.bass(at, note, seconds, loud * 0.75);
        }
    }

    /// Kick on every beat and a bass between them, from one beat to another.
    fn groove(&mut self, from: usize, to: usize) {
        for n in from..to {
            let at = n as f64;
            self.band.kick(at * self.beat, 0.9);
            if n % 2 == 1 {
                self.band.snare(at * self.beat, 0.6);
            }
            self.low(at + 0.5, [33.0, 33.0, 36.0, 31.0][n / 4 % 4], 0.42, 0.85);
        }
    }

    /// What is above the bass, all the time.
    fn above(&mut self, from: usize, to: usize) {
        for n in from..to {
            let at = n as f64 * self.beat;
            if self.way.over != 2 {
                self.band.hat(at + self.beat / 2.0, 0.45, false);
            }
            if self.way.over == 1 {
                self.band.hat(at, 0.3, false);
            }
            if n % 4 == 0 && self.way.over == 0 {
                self.band.pad(at, &[57.0, 60.0, 64.0], self.beat * 4.0, 1.6);
            }
            self.band.sing(at, [69.0, 72.0, 71.0, 67.0, 64.0, 67.0, 69.0, 76.0][n % 8], self.beat * 0.9, 0.6);
        }
    }

    /// Long low notes that fall away slowly, each from one pitch to another, with a kick on each.
    fn boom(&mut self, at: f64, notes: [f64; 2], tail: f64) {
        self.band.kick(at * self.beat, 0.8);
        let (beat, up, mut turns) = (self.beat, self.way.up, 0.0);
        self.band.add(at * beat, tail * 5.0, |t, _| {
            let slid = ((t / beat - 1.0) / 0.5).clamp(0.0, 1.0);
            turns += hertz(notes[0] + up + (notes[1] - notes[0]) * slid) / super::RATE as f64;
            0.75 * ((turns * TAU).sin() * 1.5).tanh() * (t / 0.004).min(1.0) * (-t / tail).exp()
        });
    }

    fn done(self, kind: &'static str) -> Case {
        let drops = self.drops.iter().map(|beat| beat * self.beat).collect();
        let mut clip = self.band.done(kind);
        clip.truth.drops = drops;
        Case { clip, does: vec![] }
    }
}

/// Grooves in which the bass is gone from one beat to another, some times over.
fn breaks(beats: usize, bpm: f64, way: Way, gone: &[[usize; 2]]) -> Making {
    let mut song = Making::new(beats as f64, bpm, way);
    song.above(0, beats);
    let mut from = 0;
    for [leaves, back] in gone {
        song.groove(from, *leaves);
        if *back < beats {
            song.drops.push(*back as f64);
        }
        from = *back;
    }
    song.groove(from, beats);
    song
}

/// One after the other.
fn after(mut first: Clip, second: Clip) -> Clip {
    let at = first.seconds();
    first.sound.extend(second.sound);
    first.truth.drops.extend(second.truth.drops.iter().map(|drop| drop + at));
    first
}

fn make(kind: &'static str, way: Way) -> Vec<Case> {
    let usual = |bpm: f64| breaks(64, bpm, way, &[[24, 40]]);
    vec![match kind {
        "long break, then short ones" => breaks(116, 124.0, way, &[[24, 56], [72, 76], [92, 100]]).done(kind),
        "one bar gone, again and again" => breaks(116, 120.0, way, &[[28, 32], [60, 64], [92, 96]]).done(kind),
        "soft pickup before it" => {
            let mut song = usual(124.0);
            for n in 0..3 {
                song.low(39.0 + f64::from(n) * 0.33, 33.0, 0.25, 0.30 + 0.05 * f64::from(n));
            }
            song.done(kind)
        }
        "soft kicks before it" => {
            let mut song = usual(126.0);
            for n in 0..4 {
                song.band.kick((36.0 + f64::from(n)) * song.beat, 0.22);
            }
            song.done(kind)
        }
        "half-time drop" => {
            let mut song = Making::new(80.0, 140.0, way);
            song.above(0, 80);
            song.groove(0, 24);
            for bar in 0..10 {
                let at = 40.0 + f64::from(bar) * 4.0;
                song.boom(at, [31.0, 31.0], 0.35);
                song.band.snare((at + 2.0) * song.beat, 0.9);
            }
            song.drops.push(40.0);
            song.done(kind)
        }
        "808 with long tails" | "808 that slides" => {
            let mut song = Making::new(80.0, 140.0, way);
            song.above(0, 80);
            for bar in (0..7).chain(12..20) {
                let to = if kind == "808 that slides" { [29.0, 24.0, 36.0][bar % 3] } else { 29.0 };
                song.boom(bar as f64 * 4.0, [29.0, to], 0.9);
                song.boom(bar as f64 * 4.0 + 2.5, [29.0, 29.0], 0.6);
                song.band.snare((bar as f64 * 4.0 + 2.0) * song.beat, 0.8);
            }
            song.drops.push(48.0);
            song.done(kind)
        }
        "very quiet master" => {
            let mut case = usual(124.0).done(kind);
            case.clip = case.clip.louder(-34.0);
            case
        }
        "very loud master" => {
            // Pressed against the ceiling, as loud as anybody dares.
            let mut case = usual(128.0).done(kind);
            case.clip.sound.iter_mut().flatten().for_each(|value| *value = (*value * 5.0).tanh() * 0.98);
            case
        }
        "pad in the bass in the break" => {
            let mut song = usual(122.0);
            let (beat, note) = (song.beat, 33.0 + way.up);
            song.band.add(24.0 * beat, 16.0 * beat, |t, _| {
                0.12 * ((t * hertz(note) * TAU).sin() + 0.5 * (t * hertz(note + 7.0) * TAU).sin())
                    * (t / 0.5).min(1.0)
                    * ((16.0 * beat - t) / 0.05).clamp(0.0, 1.0)
            });
            song.done(kind)
        }
        "faster after the break" => {
            let slow = breaks(40, 92.0, way, &[[24, 40]]).done(kind).clip;
            let mut case = breaks(48, 140.0, way, &[]).done(kind);
            case.clip = after(slow, case.clip);
            case.clip.truth.drops.push(40.0 * 60.0 / (92.0 * way.pace));
            case
        }
        "begins on the drop" => breaks(80, 128.0, way, &[[32, 48]]).done(kind),
        "begins without bass" => breaks(56, 124.0, way, &[[0, 24]]).done(kind),
        "a beat of silence before it" => {
            let mut case = usual(128.0).done(kind);
            let beat = 60.0 / (128.0 * way.pace);
            let [from, to] = [39.0, 40.0].map(|at: f64| (at * beat * super::RATE as f64) as usize);
            case.clip.sound[from..to].fill([0.0; 2]);
            case
        }
        "paused in the break" => {
            let mut song = usual(124.0).done(kind);
            song.does = vec![(34.0 * 60.0 / 124.0 / way.pace, Does::Pause(6.0))];
            song
        }
        "paused in the groove" => {
            let mut song = breaks(64, 124.0, way, &[]).done(kind);
            song.does = vec![(24.3 * 60.0 / 124.0 / way.pace, Does::Pause(5.0)), (46.0 * 60.0 / 124.0 / way.pace, Does::Pause(0.8))];
            song
        }
        "moved within the groove" => {
            let mut song = breaks(64, 124.0, way, &[]).done(kind);
            song.does = vec![(24.3 * 60.0 / 124.0 / way.pace, Does::Seek), (46.0 * 60.0 / 124.0 / way.pace, Does::Seek)];
            song
        }
        "moved into the break" => {
            let mut song = usual(124.0).done(kind);
            song.does = vec![(28.0 * 60.0 / 124.0 / way.pace, Does::Seek)];
            song
        }
        "next song begins without bass" => {
            let mut case = breaks(56, 110.0, way, &[[0, 24]]).done(kind);
            case.clip = after(breaks(32, 126.0, way, &[]).done(kind).clip, case.clip);
            case
        }
        "next song goes right on" => {
            let mut case = breaks(40, 100.0, way, &[]).done(kind);
            case.clip = after(breaks(40, 126.0, way, &[]).done(kind).clip, case.clip);
            case
        }
        "fills without bass" => {
            let mut song = Making::new(80.0, 126.0, way);
            song.above(0, 80);
            for bar in 0..10 {
                song.groove(bar * 8, bar * 8 + 7);
                (0..4).for_each(|n| song.band.snare(((bar * 8 + 7) as f64 + f64::from(n) * 0.25) * song.beat, 0.6));
            }
            song.done(kind)
        }
        "grooves with rests" => {
            return STYLES
                .iter()
                .map(|style| {
                    let mut band = Band::on(30.0, super::sounds::USUAL, way.dice);
                    Style { bpm: style.bpm * way.pace, ..*style }.play(&mut band, [0.0, 30.0], super::sounds::always);
                    Case { clip: band.done(kind), does: vec![] }
                })
                .collect()
        }
        "a bass note every two bars" => {
            let mut song = Making::new(80.0, 120.0, way);
            song.above(0, 80);
            for n in 0..10 {
                song.band.kick(f64::from(n) * 8.0 * song.beat, 0.9);
                song.low(f64::from(n) * 8.0, 33.0, 2.0, 0.9);
            }
            song.done(kind)
        }
        "a rest every two bars" | "a rest every four bars" => {
            let bars = if kind == "a rest every two bars" { 2 } else { 4 };
            let mut song = Making::new(96.0, 118.0, way);
            song.above(0, 96);
            (0..24 / bars).for_each(|n| song.groove(n * bars * 4, (n + 1) * bars * 4 - 2));
            song.done(kind)
        }
        "softer after the break" => {
            // What comes back is four decibels softer than what left.
            let mut case = usual(124.0).done(kind);
            let from = (40.0 * 60.0 / (124.0 * way.pace) * super::RATE as f64) as usize;
            case.clip.sound[from..].iter_mut().flatten().for_each(|value| *value *= 0.63);
            case
        }
        "everything fades in the break" => {
            let mut case = usual(124.0).done(kind);
            let [from, to] = [24.0, 40.0].map(|at: f64| (at * 60.0 / (124.0 * way.pace) * super::RATE as f64) as usize);
            for (i, pair) in case.clip.sound[from..to].iter_mut().enumerate() {
                let down = 1.0 - 0.75 * i as f32 / (to - from) as f32;
                pair.iter_mut().for_each(|value| *value *= down);
            }
            case
        }
        _ => {
            let mut song = breaks(72, 124.0, way, &[[24, 48]]);
            song.band.kick(36.0 * song.beat, 0.9);
            song.done(kind)
        }
    }]
}

/// What was heard at one picture, and all that the story is told from.
struct Moment {
    /// On the clock of the sound.
    at: f64,
    dt: f64,
    spectrum: [f32; 64],
    /// Bass, mid, treble, level, kick, beat, beats, tempo, where in the beat, how sure that is and how much of it is notes.
    rest: [f64; 11],
    hits: [f64; 5],
}

const SIZE: usize = 8 * 2 + 4 * 64 + 8 * 16;

impl Moment {
    fn of(frame: &Frame, at: f64) -> Self {
        let beat = f64::from(u8::from(frame.beat));
        let (f, h) = (frame, &frame.hits);
        Self {
            at,
            dt: f.dt,
            spectrum: f.spectrum,
            rest: [f.bass, f.mid, f.treble, f.level, f.kick, beat, f.beats as f64, f.bpm, f.phase, f.sure, f.tonal],
            hits: [h.low, h.mid, h.high, h.bass, h.tune],
        }
    }

    fn fill(&self, frame: &mut Frame) {
        let beat;
        let beats;
        (frame.dt, frame.time, frame.spectrum, frame.signal, frame.knows_hits) = (self.dt, self.at, self.spectrum, true, true);
        [frame.bass, frame.mid, frame.treble, frame.level, frame.kick, beat, beats, frame.bpm, frame.phase, frame.sure, frame.tonal] = self.rest;
        (frame.beat, frame.beats) = (beat > 0.5, beats as i64);
        let [low, mid, high, bass, tune] = self.hits;
        frame.hits = Hits { low, mid, high, bass, tune, finger: None };
    }

    fn write(&self, to: &mut Vec<u8>) {
        to.extend([self.at, self.dt].iter().chain(&self.rest).chain(&self.hits).flat_map(|value| value.to_le_bytes()));
        to.extend(self.spectrum.iter().flat_map(|value| value.to_le_bytes()));
    }

    fn read(from: &[u8]) -> Self {
        let number = |i: usize| f64::from_le_bytes(std::array::from_fn(|n| from[i * 8 + n]));
        let small = |i: usize| f32::from_le_bytes(std::array::from_fn(|n| from[18 * 8 + i * 4 + n]));
        Self {
            at: number(0),
            dt: number(1),
            rest: std::array::from_fn(|i| number(2 + i)),
            hits: std::array::from_fn(|i| number(13 + i)),
            spectrum: std::array::from_fn(small),
        }
    }
}

/// Plays a song at so many pictures a second and writes down what is heard.
fn hear(case: &Case, pictures: f64) -> Vec<Moment> {
    let clip = &case.clip;
    let mut hearing = Feeler::new(clip.rate);
    let mut tail = Tail::new(hearing.needs() * 4);
    let (mut frame, mut heard) = (Frame::default(), vec![]);
    let (mut fed, mut waits, mut to_come) = (0, 0.0, case.does.iter().peekable());
    let step = 1.0 / pictures;
    frame.dt = step;
    for picture in 1.. {
        let now = f64::from(picture) * step;
        let until = (now * clip.rate) as usize;
        if until >= clip.sound.len() {
            break;
        }
        if let Some((_, does)) = to_come.next_if(|(at, _)| (*at * clip.rate) as usize <= until) {
            match does {
                Does::Seek => {
                    hearing.forget();
                    tail.forget();
                }
                // The app says that something is on for as long as a sound is chosen, so nobody is told of a pause.
                Does::Pause(seconds) => {
                    for _ in 0..(seconds * pictures) as usize {
                        waits += step;
                        hearing.read(&tail, &mut frame, (now + waits) * 1000.0);
                        heard.push(Moment::of(&frame, now));
                    }
                }
            }
        }
        clip.sound[fed..until].iter().for_each(|[left, right]| tail.push(*left, *right));
        fed = until;
        hearing.read(&tail, &mut frame, (now + waits) * 1000.0);
        heard.push(Moment::of(&frame, now));
    }
    heard
}

/// When something broke loose in what was heard.
fn told(heard: impl Iterator<Item = Moment>) -> Vec<f64> {
    let (mut sense, mut frame, mut found) = (stage::sense::Sense::new(), Frame::default(), vec![]);
    for moment in heard {
        moment.fill(&mut frame);
        let before = frame.drop;
        sense.read(&mut frame, moment.dt);
        if frame.drop > before + 0.3 {
            found.push(moment.at);
        }
    }
    found
}

/// What happened in one song, and what should have.
struct Song {
    kind: &'static str,
    drops: Vec<f64>,
    found: Vec<f64>,
}

/// Makes the songs of one kind, plays them and lets them go again. `folder` keeps what was heard.
fn play(kind: &'static str, way: Way, pictures: f64, folder: Option<&Path>) -> Vec<Song> {
    let kept = folder.map(|folder| folder.join(format!("{kind}, {}, {pictures}", way.dice)));
    if let Some(bytes) = kept.as_ref().and_then(|kept| std::fs::read(kept).ok()) {
        let (mut at, mut all) = (0, vec![]);
        let mut take = |many: usize| {
            at += many;
            &bytes[at - many..at]
        };
        let count = |from: &[u8]| u64::from_le_bytes(std::array::from_fn(|n| from[n])) as usize;
        for _ in 0..count(take(8)) {
            let many = count(take(8));
            let drops = take(many * 8).chunks_exact(8).map(|bytes| f64::from_le_bytes(std::array::from_fn(|n| bytes[n]))).collect();
            let many = count(take(8));
            let found = told(take(many * SIZE).chunks_exact(SIZE).map(Moment::read));
            all.push(Song { kind, drops, found });
        }
        return all;
    }
    let cases = make(kind, way);
    let mut bytes = (cases.len() as u64).to_le_bytes().to_vec();
    let all = cases.into_iter().map(|case| {
        let heard = hear(&case, pictures);
        let drops = case.clip.truth.drops;
        if kept.is_some() {
            bytes.extend((drops.len() as u64).to_le_bytes());
            bytes.extend(drops.iter().flat_map(|drop| drop.to_le_bytes()));
            bytes.extend((heard.len() as u64).to_le_bytes());
            heard.iter().for_each(|moment| moment.write(&mut bytes));
        }
        Song { kind, drops, found: told(heard.into_iter()) }
    });
    let all = all.collect();
    if let Some(kept) = kept {
        std::fs::write(kept, bytes).expect("a folder for what was heard");
    }
    all
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let flag = |name: &str| args.iter().position(|arg| arg == name).and_then(|i| args.get(i + 1));
    let ways: &[Way] = if args.iter().any(|arg| arg == "--other") { &OTHERS } else { &WAYS };
    let plans: Vec<(&'static str, Way)> = KINDS.iter().flat_map(|kind| ways.iter().map(|way| (*kind, *way))).collect();
    let folder = flag("--heard").map(Path::new);
    folder.map(std::fs::create_dir_all).transpose()?;
    let mut numbers = Numbers::new();
    println!("{:34} {:>5} {:>6} {:>8} {:>8}   when, for each song", "", "there", "found", "made up", "late ms");
    let at = flag("--at").map(|at| at.parse()).transpose()?;
    for pictures in [60.0, 30.0, 120.0, 180.0].into_iter().filter(|pictures| at.is_none_or(|at: f64| at == *pictures)) {
        let songs: Vec<Song> = each(&plans, |(kind, way)| play(kind, *way, pictures, folder)).into_iter().flatten().collect();
        let mut all = Score::default();
        for kind in KINDS {
            let mut sum = Score::default();
            let mut said = vec![];
            for song in songs.iter().filter(|song| song.kind == kind) {
                let score = Score::within(0.5, &song.found, &song.drops, &[]);
                let list = |times: &[f64]| times.iter().map(|at| format!("{at:.1}")).collect::<Vec<_>>().join(" ");
                if score.missed + score.wrong > 0 {
                    said.push(format!("[{}] not [{}]", list(&song.found), list(&song.drops)));
                }
                sum.add(score);
            }
            if pictures == 60.0 {
                println!(
                    "{kind:34} {:5} {:6} {:8} {:8.0}   {}",
                    sum.right + sum.missed,
                    sum.right,
                    sum.wrong,
                    part(sum.late.clone(), 0.5) * 1000.0,
                    said.join("  ")
                );
                numbers.insert(format!("{kind}: missed -"), sum.missed as f64);
                numbers.insert(format!("{kind}: made up -"), sum.wrong as f64);
            }
            all.add(sum);
        }
        numbers.insert(format!("{pictures} pictures a second: found"), all.right as f64);
        numbers.insert(format!("{pictures} pictures a second: missed -"), all.missed as f64);
        numbers.insert(format!("{pictures} pictures a second: made up -"), all.wrong as f64);
        numbers.insert(format!("{pictures} pictures a second: late ms -"), (part(all.late.clone(), 0.5) * 10_000.0).round() / 10.0);
    }
    numbers.insert("cost of the story a picture ns -".into(), cost());
    super::report(&numbers, flag("--against"))?;
    super::keep(&numbers, flag("--keep"))
}

/// What all the thinking about one picture costs after it was heard, in billionths of a second.
fn cost() -> f64 {
    let (mut sense, mut frame) = (stage::sense::Sense::new(), Frame::default());
    let mut costs: Vec<f64> = vec![];
    for round in 0..200 {
        let from = Instant::now();
        for picture in 0..600 {
            let low = if (round * 10 + picture / 60) % 16 < 10 { 0.5 } else { 0.1 };
            frame.spectrum.fill(0.3);
            frame.spectrum[..14].fill(low);
            (frame.level, frame.bass, frame.mid, frame.signal, frame.knows_hits, frame.bpm) = (0.5, f64::from(low), 0.3, true, true, 120.0);
            sense.read(&mut frame, 1.0 / 60.0);
        }
        costs.push(from.elapsed().as_secs_f64() * 1e9 / 600.0);
    }
    std::hint::black_box(frame.drop);
    part(costs, 0.5).round()
}
