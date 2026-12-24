//! The mixing desk a track is played through, one block after another: strips with their filters, a room, repeats that
//! bounce from side to side, and instruments that hold their notes.

use super::control::{Bend, Duck, Envelope, Pitch, Reader, Ride, Shape};
use super::kit::{sine, Sample};
use super::room::{Echoes, Room, BLOCK};
use super::theory::{hertz, Held, Hit, Name, Note, Score};
use super::waves::{read, Wave};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::rc::Rc;

/// How often a filter that moves looks where it should be.
const SMALL: usize = 8;

#[derive(Clone, Copy)]
enum Pass {
    Low,
    High,
}

/// A filter as browsers have it. How much it rings is counted in decibels.
#[derive(Clone)]
struct Filter {
    pass: Pass,
    ring: f64,
    rate: f64,
    parts: [f64; 5],
    memory: [[f64; 4]; 2],
}

impl Filter {
    fn new(pass: Pass, frequency: f64, q: f64, rate: f64) -> Self {
        let mut filter = Self { pass, ring: 10_f64.powf(q / 20.0), rate, parts: [0.0; 5], memory: [[0.0; 4]; 2] };
        filter.tune(frequency);
        filter
    }

    fn tune(&mut self, frequency: f64) {
        let w = TAU * (frequency / self.rate).clamp(1e-6, 0.4999);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * self.ring);
        let a0 = 1.0 + alpha;
        let (outer, middle) = match self.pass {
            Pass::Low => ((1.0 - cos) / 2.0, 1.0 - cos),
            Pass::High => ((1.0 + cos) / 2.0, -1.0 - cos),
        };
        self.parts = [outer / a0, middle / a0, outer / a0, -2.0 * cos / a0, (1.0 - alpha) / a0];
    }

    fn pass(&mut self, side: usize, x: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.parts;
        let memory = &mut self.memory[side];
        let [x1, x2, y1, y2] = *memory;
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        *memory = [x, x1, y, y1];
        y
    }

    fn run(&mut self, side: usize, data: &mut [f32]) {
        for value in data {
            *value = self.pass(side, f64::from(*value)) as f32;
        }
    }
}

/// Sound that was heard a moment ago.
struct Delay {
    ring: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(longest: usize) -> Self {
        Self { ring: vec![0.0; (longest + 2).next_power_of_two()], at: 0 }
    }

    fn push(&mut self, value: f64) {
        self.at = (self.at + 1) & (self.ring.len() - 1);
        self.ring[self.at] = value as f32;
    }

    /// `ago` counts samples since the last push.
    fn read(&self, ago: f64) -> f64 {
        let whole = ago as usize;
        let at = |ago: usize| f64::from(self.ring[self.at.wrapping_sub(ago) & (self.ring.len() - 1)]);
        let (a, b) = (at(whole), at(whole + 1));
        a + (b - a) * (ago - whole as f64)
    }
}

/// Two short delays that drift against each other: the wide shimmer of a string machine.
#[derive(Clone, Copy)]
pub struct Chorus {
    pub speed: f64,
    pub depth: f64,
    pub mix: f64,
}

impl Default for Chorus {
    fn default() -> Self {
        Self { speed: 0.5, depth: 0.0022, mix: 0.7 }
    }
}

struct Shimmer {
    chorus: Chorus,
    line: Delay,
    drift: f64,
}

impl Shimmer {
    fn run(&mut self, rate: f64, [left, right]: [&mut [f32]; 2]) {
        let Chorus { speed, depth, mix } = self.chorus;
        let dry = 1.0 - mix * 0.4;
        for (left, right) in left.iter_mut().zip(right) {
            self.line.push(f64::from(*left + *right) / 2.0);
            let drift = sine(self.drift) * depth;
            self.drift = (self.drift + speed / rate) % 1.0;
            let [first, second] = [(0.0113 + drift) * rate, (0.0157 - drift) * rate].map(|ago| self.line.read(ago));
            *left = (f64::from(*left) * dry + first * mix) as f32;
            *right = (f64::from(*right) * dry + second * mix) as f32;
        }
    }
}

/// Repeats that bounce from side to side and lose top and bottom each time.
#[derive(Clone, Copy)]
pub struct Echo {
    pub time: f64,
    pub feedback: f64,
    pub low: f64,
    pub high: f64,
    pub level: f64,
    /// How much of the repeats goes into the room.
    pub wet: f64,
}

impl Default for Echo {
    fn default() -> Self {
        Self { time: 0.4, feedback: 0.4, low: 300.0, high: 4200.0, level: 0.8, wet: 0.25 }
    }
}

struct Repeats {
    echo: Echo,
    ago: f64,
    tone: [Filter; 2],
    lines: [Delay; 2],
}

/// One strip of the desk.
#[derive(Clone, Default)]
pub struct Strip {
    pub level: f64,
    /// How far it dips under every kick, and how long until it is back.
    pub duck: f64,
    pub release: Option<f64>,
    pub room: f64,
    pub echo: f64,
    pub highpass: f64,
    pub lowpass: Option<Ride>,
    pub fade: Option<Ride>,
    pub chorus: Option<Chorus>,
}

/// One voice for a whole line: waves, a filter that moves with each note, and a level.
#[derive(Clone)]
pub struct Voice {
    /// Each wave with its level, octave and cents.
    pub waves: Vec<(Wave, f64, f64, f64)>,
    pub bend: Bend,
    pub amp: Shape,
    pub cutoff: Option<Shape>,
    /// What the filter does over the whole track.
    pub ride: Option<Ride>,
    pub q: f64,
    pub steep: bool,
    pub drive: f64,
}

impl Default for Voice {
    fn default() -> Self {
        let bend = Bend { glide: 0.0, vibrato: 0.0, vibrato_rate: 5.2, vibrato_delay: 0.3 };
        Self { waves: vec![], bend, amp: Shape::default(), cutoff: None, ride: None, q: 0.8, steep: false, drive: 0.0 }
    }
}

struct Line {
    waves: Vec<(Wave, f64, f64, f64)>,
    pitch: Reader<Pitch>,
    level: Reader<Envelope>,
    cutoff: Option<(Reader<Envelope>, Vec<Filter>)>,
    drive: f64,
}

/// Chords that are held, on many voices a little out of tune with each other.
#[derive(Clone, Copy)]
pub struct Pad {
    pub wave: Wave,
    pub spread: f64,
    pub amp: Shape,
}

/// Every second chord. Two sets of voices take turns, so one chord can fade under the next.
struct Turn {
    chords: Vec<Held>,
    next: usize,
    level: Reader<Envelope>,
    voices: usize,
    /// For each side and voice: how far through its wave, and how fast.
    phases: Vec<[f64; 2]>,
}

enum Source {
    Hits { hits: Vec<Hit>, next: usize, sounding: Vec<(Rc<Sample>, usize, f32, f32)> },
    Line(Box<Line>),
    Pad(Pad, Vec<Turn>),
}

struct Channel {
    strip: Strip,
    duck: Option<Reader<Duck>>,
    highpass: Option<Filter>,
    lowpass: Option<Filter>,
    shimmer: Option<Shimmer>,
    sources: Vec<(f64, Source)>,
}

pub type Draw = fn(f64, &str, [i32; 4]) -> Sample;

/// The desk with everything plugged in.
pub struct Desk {
    rate: f64,
    score: Score,
    draw: Draw,
    kit: HashMap<Name, Rc<Sample>>,
    kicks: Rc<[f64]>,
    channels: Vec<Channel>,
    room: (Echoes, f32),
    repeats: Option<Repeats>,
    /// Samples played so far.
    at: usize,
    buffers: [Vec<f32>; 5],
}

/// A strip that is being wired.
pub struct Wiring<'a> {
    desk: &'a mut Desk,
    channel: Channel,
}

impl Drop for Wiring<'_> {
    fn drop(&mut self) {
        let empty = Channel { strip: Strip::default(), duck: None, highpass: None, lowpass: None, shimmer: None, sources: vec![] };
        self.desk.channels.push(std::mem::replace(&mut self.channel, empty));
    }
}

impl Wiring<'_> {
    pub fn hits(mut self, name: &str) -> Self {
        let hits = self.desk.score.hits.remove(name).unwrap_or_default();
        self.channel.sources.push((1.0, Source::Hits { hits, next: 0, sounding: vec![] }));
        self
    }

    pub fn line(self, name: &str, voice: Voice) -> Self {
        self.quieter(name, voice, 1.0)
    }

    pub fn quieter(mut self, name: &str, voice: Voice, level: f64) -> Self {
        let rate = self.desk.rate;
        let notes: Vec<Note> = self.desk.score.lines.remove(name).unwrap_or_default();
        let cutoff = voice.cutoff.map(|shape| {
            let rings: &[f64] = if voice.steep { &[0.6, voice.q] } else { &[voice.q] };
            let filters = rings.iter().map(|ring| Filter::new(Pass::Low, 1000.0, *ring, rate)).collect();
            (Reader::new(Envelope::new(&notes, shape, voice.ride), rate), filters)
        });
        let level_of = Reader::new(Envelope::new(&notes, voice.amp, None), rate);
        let waves = voice.waves.iter().map(|(wave, level, octave, cents)| (*wave, *level, (octave + cents / 1200.0).exp2(), 0.0)).collect();
        let line = Line { waves, pitch: Reader::new(Pitch::new(notes, voice.bend), rate), level: level_of, cutoff, drive: voice.drive };
        self.channel.sources.push((level, Source::Line(Box::new(line))));
        self
    }

    pub fn pad(mut self, name: &str, pad: Pad) -> Self {
        let chords = self.desk.score.held.remove(name).unwrap_or_default();
        let turns = [0, 1].map(|turn| {
            let chords: Vec<Held> = chords.iter().skip(turn).step_by(2).cloned().collect();
            let voices = chords.iter().map(|chord| chord.notes.len()).max().unwrap_or(0);
            let level = Reader::new(Envelope::new(&chords, pad.amp, None), self.desk.rate);
            Turn { level, voices, phases: vec![[0.0; 2]; voices * 2], chords, next: 0 }
        });
        self.channel.sources.push((1.0, Source::Pad(pad, turns.into())));
        self
    }
}

impl Desk {
    pub fn new(score: Score, draw: Draw, room: &Room, rate: f64) -> Self {
        let kicks = score.hits.get("kick").into_iter().flatten().filter(|hit| hit.sound.0 != "boom").map(|hit| hit.time).collect();
        Self {
            rate,
            score,
            draw,
            kit: HashMap::new(),
            kicks,
            channels: vec![],
            room: (Echoes::new(room, rate), room.level as f32),
            repeats: None,
            at: 0,
            buffers: Default::default(),
        }
    }

    pub fn echo(&mut self, echo: Echo) {
        let tone = [Filter::new(Pass::High, echo.low, 0.5, self.rate), Filter::new(Pass::Low, echo.high, 0.5, self.rate)];
        let ago = (echo.time * self.rate).round();
        self.repeats = Some(Repeats { echo, ago, tone, lines: [Delay::new(ago as usize), Delay::new(ago as usize)] });
    }

    pub fn strip(&mut self, strip: Strip) -> Wiring<'_> {
        let rate = self.rate;
        let channel = Channel {
            duck: (strip.duck > 0.0).then(|| Reader::new(Duck::new(self.kicks.clone(), strip.release.unwrap_or(0.26)), rate)),
            highpass: (strip.highpass > 0.0).then(|| Filter::new(Pass::High, strip.highpass, 0.6, rate)),
            lowpass: strip.lowpass.as_ref().map(|ride| Filter::new(Pass::Low, ride.at(0.0), 0.6, rate)),
            shimmer: strip.chorus.map(|chorus| Shimmer { chorus, line: Delay::new((rate * 0.05) as usize), drift: 0.0 }),
            sources: vec![],
            strip,
        };
        Wiring { desk: self, channel }
    }

    /// Whatever nobody plugged in, which should be nothing.
    #[cfg(test)]
    pub fn unused(&self) -> Vec<&'static str> {
        self.score.hits.keys().chain(self.score.lines.keys()).chain(self.score.held.keys()).copied().collect()
    }

    /// Plays the next block, up to `BLOCK` samples, over what is in `left` and `right`.
    pub fn play(&mut self, left: &mut [f32], right: &mut [f32]) {
        let (count, rate) = (left.len(), self.rate);
        let [mine_left, mine_right, room_left, room_right, echo] = &mut self.buffers;
        for buffer in [&mut *room_left, &mut *room_right, &mut *echo] {
            buffer.clear();
            buffer.resize(BLOCK, 0.0);
        }
        for channel in &mut self.channels {
            for buffer in [&mut *mine_left, &mut *mine_right] {
                buffer.clear();
                buffer.resize(count, 0.0);
            }
            for (level, source) in &mut channel.sources {
                match source {
                    Source::Hits { hits, next, sounding } => {
                        while let Some(hit) = hits.get(*next).filter(|hit| ((hit.time * rate).round() as usize) < self.at + count) {
                            let sample = self.kit.entry(hit.sound).or_insert_with(|| Rc::new((self.draw)(rate, hit.sound.0, hit.sound.1)));
                            let [l, r] = [1.0 - hit.pan, 1.0 + hit.pan].map(|side| (hit.gain * side.min(1.0) * *level) as f32);
                            sounding.push((sample.clone(), (hit.time * rate).round() as usize, l, r));
                            *next += 1;
                        }
                        sounding.retain(|(sample, start, l, r)| {
                            let (into, from) = (start.saturating_sub(self.at), self.at.saturating_sub(*start));
                            for (out, data, level) in [(&mut *mine_left, &sample.left[..], l), (&mut *mine_right, sample.right(), r)] {
                                out[into..].iter_mut().zip(data.iter().skip(from)).for_each(|(out, value)| *out += value * level);
                            }
                            start + sample.left.len() > self.at + count
                        });
                    }
                    Source::Line(line) => line.play(*level, rate, mine_left, mine_right),
                    Source::Pad(pad, turns) => {
                        for turn in turns {
                            turn.play(pad, self.at, rate, mine_left, mine_right);
                        }
                    }
                }
            }
            channel.finish(self.at, rate, mine_left, mine_right);
            let [to_room, to_echo] = [channel.strip.room as f32, channel.strip.echo as f32 / 2.0];
            for i in 0..count {
                let (l, r) = (mine_left[i], mine_right[i]);
                left[i] += l;
                right[i] += r;
                room_left[i] += l * to_room;
                room_right[i] += r * to_room;
                echo[i] += (l + r) * to_echo;
            }
        }
        if let Some(repeats) = &mut self.repeats {
            let Repeats { echo: Echo { feedback, level, wet, .. }, ago, tone, lines } = repeats;
            for i in 0..count {
                // Read before anything new is put in, so the last push is one sample ago.
                let [first, second] = [lines[0].read(*ago - 1.0), lines[1].read(*ago - 1.0)];
                let fed = f64::from(echo[i]) + second * *feedback;
                let toned = tone[0].pass(0, fed);
                lines[0].push(tone[1].pass(0, toned));
                lines[1].push(first);
                let [l, r] = [first * *level, second * *level];
                left[i] += l as f32;
                right[i] += r as f32;
                room_left[i] += (l * *wet) as f32;
                room_right[i] += (r * *wet) as f32;
            }
        }
        self.room.0.play(room_left, room_right, self.room.1, [left, right]);
        self.at += count;
    }
}

impl Channel {
    fn finish(&mut self, at: usize, rate: f64, left: &mut [f32], right: &mut [f32]) {
        if let Some(shimmer) = &mut self.shimmer {
            shimmer.run(rate, [&mut *left, &mut *right]);
        }
        if let (Some(filter), Some(ride)) = (&mut self.lowpass, &self.strip.lowpass) {
            for (index, (left, right)) in left.chunks_mut(256).zip(right.chunks_mut(256)).enumerate() {
                if ride.0.len() > 1 {
                    filter.tune(ride.at((at + index * 256) as f64 / rate));
                }
                filter.run(0, left);
                filter.run(1, right);
            }
        }
        if let Some(filter) = &mut self.highpass {
            filter.run(0, left);
            filter.run(1, right);
        }
        for (index, (left, right)) in left.chunks_mut(SMALL).zip(right.chunks_mut(SMALL)).enumerate() {
            let fade = self.strip.fade.as_ref().map_or(1.0, |ride| ride.at((at + index * SMALL) as f64 / rate));
            for (left, right) in left.iter_mut().zip(right) {
                let room = self.duck.as_mut().map_or(1.0, |duck| 1.0 - self.strip.duck * duck.next());
                let level = (self.strip.level * fade * room) as f32;
                *left *= level;
                *right *= level;
            }
        }
    }
}

impl Line {
    fn play(&mut self, level: f64, rate: f64, left: &mut [f32], right: &mut [f32]) {
        let full = self.drive.tanh();
        for (left, right) in left.chunks_mut(SMALL).zip(right.chunks_mut(SMALL)) {
            let mut sums = [0.0; SMALL];
            let mut pitches = [0.0; SMALL];
            let mut levels = [0.0; SMALL];
            for i in 0..left.len() {
                pitches[i] = self.pitch.next();
                levels[i] = self.level.next();
            }
            let cutoff = self.cutoff.as_mut().map(|(track, _)| {
                let first = track.next();
                (1..left.len()).for_each(|_| {
                    track.next();
                });
                first
            });
            let silent = levels[0] < 1e-6 && levels[left.len() - 1] < 1e-6;
            for (wave, strength, ratio, phase) in &mut self.waves {
                let table = wave.at(pitches[0] * *ratio, rate);
                for (sum, pitch) in sums.iter_mut().zip(pitches).take(left.len()) {
                    if !silent {
                        *sum += read(table, *phase) * *strength;
                    }
                    *phase = (*phase + pitch * *ratio / rate).fract();
                }
            }
            if let (Some((_, filters)), Some(cutoff)) = (&mut self.cutoff, cutoff) {
                for filter in filters {
                    filter.tune(cutoff);
                    sums.iter_mut().take(left.len()).for_each(|sum| *sum = filter.pass(0, *sum));
                }
            }
            for (i, (left, right)) in left.iter_mut().zip(right).enumerate() {
                let sum = if self.drive > 0.0 { (self.drive * sums[i].clamp(-1.0, 1.0)).tanh() / full } else { sums[i] };
                let value = (sum * levels[i] * level) as f32;
                *left += value;
                *right += value;
            }
        }
    }
}

impl Turn {
    fn play(&mut self, pad: &Pad, at: usize, rate: f64, left: &mut [f32], right: &mut [f32]) {
        if self.voices == 0 {
            return;
        }
        let strength = 1.0 / (self.voices as f64).sqrt();
        for (index, (left, right)) in left.chunks_mut(SMALL).zip(right.chunks_mut(SMALL)).enumerate() {
            let now = (at + index * SMALL) as f64 / rate;
            while let Some(chord) = self.chords.get(self.next).filter(|chord| chord.time <= now) {
                for (index, phase) in self.phases.iter_mut().enumerate() {
                    let (side, voice) = (index / self.voices, index % self.voices);
                    let cents = if side == 0 { -1.0 } else { 1.0 } * pad.spread * (1.0 + 0.18 * voice as f64);
                    phase[1] = hertz(f64::from(chord.notes[voice % chord.notes.len()])) * (cents / 1200.0).exp2();
                }
                self.next += 1;
            }
            let mut levels = [0.0; SMALL];
            levels.iter_mut().take(left.len()).for_each(|level| *level = self.level.next());
            if levels[0] < 1e-6 && levels[left.len() - 1] < 1e-6 {
                continue;
            }
            for (side, out) in [left, right].into_iter().enumerate() {
                let mut sums = [0.0; SMALL];
                for [phase, pitch] in &mut self.phases[side * self.voices..(side + 1) * self.voices] {
                    let table = pad.wave.at(*pitch, rate);
                    for sum in sums.iter_mut().take(out.len()) {
                        *sum += read(table, *phase);
                        *phase = (*phase + *pitch / rate).fract();
                    }
                }
                for (i, out) in out.iter_mut().enumerate() {
                    *out += (sums[i] * levels[i] * strength) as f32;
                }
            }
        }
    }
}
