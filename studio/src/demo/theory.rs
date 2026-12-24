//! Note maths and the small notation the built-in tracks are written in.

use std::collections::HashMap;

/// "A4" is 69, "Bb3" is 58, "F#5" is 78.
///
/// # Panics
/// When it is no name of a note. The tracks are written by hand, and a test reads all of them.
pub fn midi(name: &str) -> i32 {
    let mut letters = name.chars();
    let tone = match letters.next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => panic!("Not the name of a note: {name}"),
    };
    let rest = letters.as_str();
    let (sign, octave) = match rest.as_bytes().first() {
        Some(b'#') => (1, &rest[1..]),
        Some(b'b') => (-1, &rest[1..]),
        _ => (0, rest),
    };
    let octave: i32 = octave.parse().unwrap_or_else(|_| panic!("Not the name of a note: {name}"));
    tone + sign + 12 * (octave + 1)
}

pub fn hertz(note: f64) -> f64 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// Every random choice in a track comes from here, so a track is the same every time.
#[derive(Clone)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 15)).wrapping_mul(mixed | 1);
        mixed ^= mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(mixed | 61));
        f64::from(mixed ^ (mixed >> 14)) / 4_294_967_296.0
    }
}

pub fn chord(names: &str) -> Vec<i32> {
    names.split_whitespace().map(midi).collect()
}

/// A sound by its name and settings, such as `("key", [76, 3, 7, 0])`.
pub type Name = (&'static str, [i32; 4]);

/// One sound that is struck once.
#[derive(Clone, Debug)]
pub struct Hit {
    pub time: f64,
    pub sound: Name,
    pub gain: f64,
    pub pan: f64,
}

/// One note of a line.
#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub time: f64,
    pub length: f64,
    pub midi: i32,
    pub velocity: f64,
}

/// A chord that is held.
#[derive(Clone, Debug)]
pub struct Held {
    pub time: f64,
    pub length: f64,
    pub notes: Vec<i32>,
    pub velocity: f64,
}

/// Turns bars and sixteenths into seconds. A swing of a half is straight; above that, every second sixteenth is late.
#[derive(Clone, Copy)]
pub struct Grid {
    beat: f64,
    swing: f64,
}

impl Grid {
    pub fn bar(&self) -> f64 {
        self.beat * 4.0
    }

    pub fn sixteenth(&self) -> f64 {
        self.beat / 4.0
    }

    pub fn at(&self, bar: usize, step: f64) -> f64 {
        let late = if step.floor() as i64 % 2 == 1 { (self.swing - 0.5) * 2.0 } else { 0.0 };
        bar as f64 * self.beat * 4.0 + (step + late) * self.sixteenth()
    }
}

/// How a drum pattern is played.
#[derive(Clone, Copy)]
pub struct Touch {
    pub gain: f64,
    pub pan: f64,
    /// Slack in time, in seconds.
    pub loose: f64,
    pub shift: f64,
}

impl Default for Touch {
    fn default() -> Self {
        Self { gain: 1.0, pan: 0.0, loose: 0.0, shift: 0.0 }
    }
}

/// A whole track as plain data: `hits` for sounds that are struck, `lines` and `held` for those that last.
pub struct Score {
    pub grid: Grid,
    pub dice: Dice,
    pub hits: HashMap<&'static str, Vec<Hit>>,
    pub lines: HashMap<&'static str, Vec<Note>>,
    pub held: HashMap<&'static str, Vec<Held>>,
}

impl Score {
    pub fn new(beat: f64, swing: f64, seed: u32) -> Self {
        Self { grid: Grid { beat, swing }, dice: Dice::new(seed), hits: HashMap::new(), lines: HashMap::new(), held: HashMap::new() }
    }

    pub fn hit(&mut self, channel: &'static str, sound: Name, time: f64, gain: f64, pan: f64) {
        self.hits.entry(channel).or_default().push(Hit { time: time.max(0.0), sound, gain, pan });
    }

    /// A pattern is one character for every sixteenth: a digit is how hard, anything else is a rest. It repeats until
    /// the bars are full.
    pub fn drums(&mut self, channel: &'static str, sound: &'static str, [from, to]: [usize; 2], text: &str, touch: Touch) {
        let marks: Vec<u32> = text.chars().filter(|mark| !mark.is_whitespace()).map(|mark| mark.to_digit(10).unwrap_or(0)).collect();
        for start in (from * 16..to * 16).step_by(marks.len()) {
            for (step, mark) in marks.iter().enumerate().filter(|(_, mark)| **mark > 0) {
                let position = start + step;
                if position >= to * 16 {
                    continue;
                }
                let velocity = f64::from(*mark) / 9.0;
                let slack = (self.dice.roll() - 0.5) * touch.loose;
                let time = self.grid.at(position / 16, (position % 16) as f64) + touch.shift + slack;
                let uneven = 1.0 + (self.dice.roll() - 0.5) * if touch.loose > 0.0 { 0.16 } else { 0.0 };
                self.hit(channel, (sound, [0; 4]), time, touch.gain * velocity.powf(1.3) * uneven, touch.pan);
            }
        }
    }

    /// "step note length velocity", split by commas, counted in sixteenths. Notes joined with + sound together.
    /// Velocity runs from 1 to 9, and is 7 when it isn't said.
    pub fn notes(&self, bar: usize, text: &str, transpose: i32) -> Vec<Note> {
        let mut notes = vec![];
        for item in text.split(',') {
            let mut words = item.split_whitespace();
            let step: f64 = words.next().and_then(|word| word.parse().ok()).expect("a step");
            let names = words.next().expect("a note");
            let length: f64 = words.next().and_then(|word| word.parse().ok()).expect("a length");
            let velocity: f64 = words.next().map_or(7.0, |word| word.parse().expect("a velocity"));
            for name in names.split('+') {
                notes.push(Note {
                    time: self.grid.at(bar, step),
                    length: length * self.grid.sixteenth(),
                    midi: midi(name) + transpose,
                    velocity: velocity / 9.0,
                });
            }
        }
        notes
    }

    pub fn line(&mut self, name: &'static str, bar: usize, text: &str, transpose: i32) {
        let notes = self.notes(bar, text, transpose);
        self.lines.entry(name).or_default().extend(notes);
    }

    pub fn hold(&mut self, name: &'static str, time: f64, length: f64, notes: Vec<i32>, velocity: f64) {
        self.held.entry(name).or_default().push(Held { time, length, notes, velocity });
    }

    /// Puts everything in the order it is heard.
    pub fn finish(mut self) -> Self {
        self.hits.values_mut().for_each(|list| list.sort_by(|a, b| a.time.total_cmp(&b.time)));
        self.lines.values_mut().for_each(|list| list.sort_by(|a, b| a.time.total_cmp(&b.time)));
        self.held.values_mut().for_each(|list| list.sort_by(|a, b| a.time.total_cmp(&b.time)));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_notes() {
        assert_eq!([midi("A4"), midi("Bb3"), midi("F#5"), midi("E#1")], [69, 58, 78, 29]);
        assert!((hertz(69.0) - 440.0).abs() < 1e-9);
    }

    #[test]
    fn swing_makes_every_second_sixteenth_late() {
        let grid = Grid { beat: 1.0, swing: 0.6 };
        assert!((grid.at(1, 2.0) - 4.5).abs() < 1e-9);
        assert!((grid.at(1, 3.0) - 4.8).abs() < 1e-9);
    }
}
