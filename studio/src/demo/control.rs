//! What moves a sound while it lasts: pitch, level, brightness, and making room for the kick. All of it is worked out
//! eight thousand times a second and drawn as straight lines in between.

use super::theory::{hertz, Held, Note};
use std::f64::consts::{PI, TAU};

pub const CONTROL_RATE: f64 = 8000.0;

fn slope(seconds: f64) -> f64 {
    1.0 - (-1.0 / (seconds.max(1e-4) * CONTROL_RATE)).exp()
}

/// Something worked out one step after another.
pub trait Track {
    fn step(&mut self, t: f64) -> f64;
}

/// Reads a track at the rate of the sound.
pub struct Reader<T> {
    track: T,
    /// Steps taken so far.
    taken: u64,
    before: f64,
    after: f64,
    along: f64,
    step: f64,
}

impl<T: Track> Reader<T> {
    pub fn new(mut track: T, rate: f64) -> Self {
        let (before, after) = (track.step(0.0), track.step(1.0 / CONTROL_RATE));
        Self { track, taken: 2, before, after, along: 0.0, step: CONTROL_RATE / rate }
    }

    pub fn next(&mut self) -> f64 {
        let value = self.before + (self.after - self.before) * self.along;
        self.along += self.step;
        while self.along >= 1.0 {
            self.along -= 1.0;
            self.before = self.after;
            self.after = self.track.step(self.taken as f64 / CONTROL_RATE);
            self.taken += 1;
        }
        value
    }
}

#[derive(Clone, Copy, Default)]
pub struct Bend {
    /// How long sliding to the next note takes.
    pub glide: f64,
    pub vibrato: f64,
    pub vibrato_rate: f64,
    pub vibrato_delay: f64,
}

/// Pitch in hertz for a line of notes, sliding between them, with vibrato that fades in on notes that are held.
pub struct Pitch {
    notes: Vec<Note>,
    bend: Bend,
    pull: f64,
    index: usize,
    current: f64,
    pitch: f64,
}

impl Pitch {
    pub fn new(notes: Vec<Note>, bend: Bend) -> Self {
        let current = notes.first().map_or(0.0, |note| f64::from(note.midi));
        Self { notes, bend, pull: if bend.glide > 0.0 { slope(bend.glide) } else { 1.0 }, index: 0, current, pitch: hertz(current) }
    }
}

impl Track for Pitch {
    fn step(&mut self, t: f64) -> f64 {
        while self.index + 1 < self.notes.len() && self.notes[self.index + 1].time <= t {
            self.index += 1;
            let (before, now) = (self.notes[self.index - 1], self.notes[self.index]);
            // Only tied notes slide; after a gap the line starts on its pitch.
            if now.time > before.time + before.length + 0.01 {
                self.current = f64::from(now.midi);
                self.pitch = hertz(self.current);
            }
        }
        let Some(note) = self.notes.get(self.index) else { return 0.0 };
        let away = f64::from(note.midi) - self.current;
        if away != 0.0 {
            self.current = if away.abs() < 0.001 { f64::from(note.midi) } else { self.current + away * self.pull };
            self.pitch = hertz(self.current);
        }
        let held = t - note.time - self.bend.vibrato_delay;
        if self.bend.vibrato > 0.0 && held > 0.0 {
            self.pitch * (1.0 + self.bend.vibrato * 0.0578 * (held * 2.5).min(1.0) * (TAU * self.bend.vibrato_rate * held).sin())
        } else {
            self.pitch
        }
    }
}

#[derive(Clone, Copy)]
pub struct Shape {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
    pub base: f64,
    pub amount: f64,
    /// How much a harder note reaches higher.
    pub touch: f64,
}

impl Default for Shape {
    fn default() -> Self {
        Self { attack: 0.005, decay: 0.2, sustain: 0.6, release: 0.08, base: 0.0, amount: 1.0, touch: 1.0 }
    }
}

/// When a note begins, when it is let go, and how hard it was struck.
#[derive(Clone, Copy)]
pub struct Press {
    time: f64,
    end: f64,
    velocity: f64,
}

impl From<&Note> for Press {
    fn from(note: &Note) -> Self {
        Self { time: note.time, end: note.time + note.length, velocity: note.velocity }
    }
}

impl From<&Held> for Press {
    fn from(held: &Held) -> Self {
        Self { time: held.time, end: held.time + held.length, velocity: held.velocity }
    }
}

/// Attack, decay, sustain and release for a line. A tied note carries on from where the level is.
pub struct Envelope {
    presses: Vec<Press>,
    shape: Shape,
    ride: Option<Ride>,
    rise: f64,
    fall: f64,
    drop: f64,
    next: usize,
    level: f64,
    rising: bool,
}

impl Envelope {
    pub fn new<'a, N: 'a>(notes: impl IntoIterator<Item = &'a N>, shape: Shape, ride: Option<Ride>) -> Self
    where
        Press: From<&'a N>,
    {
        Self {
            presses: notes.into_iter().map(Press::from).collect(),
            shape,
            ride,
            rise: 1.0 / (shape.attack.max(1.0 / CONTROL_RATE) * CONTROL_RATE),
            fall: slope(shape.decay),
            drop: slope(shape.release),
            next: 0,
            level: 0.0,
            rising: false,
        }
    }
}

impl Track for Envelope {
    fn step(&mut self, t: f64) -> f64 {
        while self.presses.get(self.next).is_some_and(|press| press.time <= t) {
            self.next += 1;
            self.rising = true;
        }
        if let Some(press) = self.next.checked_sub(1).map(|index| self.presses[index]) {
            let peak = 1.0 - self.shape.touch + self.shape.touch * press.velocity;
            if t >= press.end {
                self.rising = false;
                self.level -= self.level * self.drop;
            } else if self.rising {
                self.level += self.rise * peak;
                if self.level >= peak {
                    self.level = peak;
                    self.rising = false;
                }
            } else {
                self.level += (peak * self.shape.sustain - self.level) * self.fall;
            }
        }
        let value = self.shape.base + self.shape.amount * self.level;
        self.ride.as_ref().map_or(value, |ride| value * ride.at(t))
    }
}

/// How far to dip for every kick, so bass and chords make room for the drum and swell back after it.
pub struct Duck {
    kicks: std::rc::Rc<[f64]>,
    release: f64,
    /// The first kick that can still be felt.
    first: usize,
}

impl Duck {
    const LEAD: f64 = 0.004;

    pub fn new(kicks: std::rc::Rc<[f64]>, release: f64) -> Self {
        Self { kicks, release, first: 0 }
    }
}

impl Track for Duck {
    fn step(&mut self, t: f64) -> f64 {
        while self.kicks.get(self.first).is_some_and(|kick| t > kick + self.release) {
            self.first += 1;
        }
        self.kicks[self.first..]
            .iter()
            .map(|kick| t - kick)
            .take_while(|since| *since > -Self::LEAD)
            .map(|since| if since < 0.0 { 1.0 + since / Self::LEAD } else { 0.5 + 0.5 * (PI * since / self.release).cos() })
            .fold(0.0, f64::max)
    }
}

/// A slow move: seconds and values. The way between them is geometric, which is how pitch and loudness are heard.
#[derive(Clone)]
pub struct Ride(pub Vec<(f64, f64)>);

impl Ride {
    pub fn at(&self, time: f64) -> f64 {
        let (start, first) = self.0[0];
        if time <= start {
            return first;
        }
        for pair in self.0.windows(2) {
            let [(from, before), (to, value)] = [pair[0], pair[1]];
            if time < to {
                return before * (value / before).powf((time - from) / (to - from));
            }
        }
        self.0[self.0.len() - 1].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_room_for_a_kick() {
        let mut duck = Duck::new([1.0, 1.5].into(), 0.2);
        let dips: Vec<f64> = (0..16_000).map(|i| duck.step(f64::from(i) / CONTROL_RATE)).collect();
        assert_eq!([dips[0], dips[7000]], [0.0, 0.0]);
        assert!((dips[8000] - 1.0).abs() < 1e-6 && (dips[8800] - 0.5).abs() < 1e-3 && dips[9700] == 0.0);
        assert!((dips[12_000] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_ride_is_even_to_the_ear() {
        let ride = Ride(vec![(0.0, 100.0), (2.0, 400.0)]);
        assert!((ride.at(1.0) - 200.0).abs() < 1e-9);
        assert_eq!([ride.at(-1.0), ride.at(9.0)], [100.0, 400.0]);
    }

    #[test]
    fn a_note_rises_holds_and_lets_go() {
        let note = Note { time: 0.1, length: 0.5, midi: 69, velocity: 0.5 };
        let mut envelope = Envelope::new(&[note], Shape { attack: 0.01, decay: 0.05, sustain: 0.6, release: 0.02, ..Default::default() }, None);
        let levels: Vec<f64> = (0..8000).map(|i| envelope.step(f64::from(i) / CONTROL_RATE)).collect();
        assert_eq!(levels[799], 0.0);
        assert!((levels[880] - 0.5).abs() < 0.02 && (levels[4700] - 0.3).abs() < 0.001 && levels[7000] < 1e-5);
    }
}
