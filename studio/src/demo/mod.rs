//! The songs that come with Waveline. Each is written down as notes and played by a small studio, so there is no
//! recording to download or to license. A song is made one short block after another: the first can be heard while the
//! rest is still being made.

mod after_hours;
mod control;
mod desk;
mod glasshouse;
mod kit;
mod low_tide;
mod master;
mod room;
mod substation;
mod theory;
mod waves;

use desk::{Desk, Draw};
use master::Master;
use room::{Room, BLOCK};
use theory::Score;

pub struct Demo {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub bpm: f64,
    /// Seconds for one beat.
    beat: f64,
    bars: f64,
    /// How long it rings after the last bar.
    ring: f64,
    gain: f64,
    room: Room,
    compose: fn() -> Score,
    draw: Draw,
    wire: fn(&mut Desk),
}

pub static DEMOS: [Demo; 4] = [after_hours::DEMO, low_tide::DEMO, substation::DEMO, glasshouse::DEMO];

pub fn find(id: &str) -> Option<&'static Demo> {
    DEMOS.iter().find(|demo| demo.id == id)
}

impl Demo {
    pub fn seconds(&self) -> f64 {
        self.bars * self.beat * 4.0 + self.ring
    }
}

/// When everything in a demo is played, in seconds, for finding out whether it is heard.
#[derive(Clone, Debug, Default)]
pub struct Played {
    pub kicks: Vec<f64>,
    pub snares: Vec<f64>,
    pub hats: Vec<f64>,
    pub bass: Vec<f64>,
    pub tune: Vec<f64>,
}

impl Demo {
    pub fn played(&self) -> Played {
        let score = (self.compose)();
        let hits = |names: &[&str]| sorted(score.hits.values().flatten().filter(|hit| names.contains(&hit.sound.0)).map(|hit| hit.time));
        let notes = |names: &'static [&str]| score.lines.iter().filter(|(name, _)| names.contains(name)).flat_map(|(_, notes)| notes).map(|note| note.time);
        let keys = score.hits.values().flatten().filter(|hit| ["key", "felt"].contains(&hit.sound.0)).map(|hit| hit.time);
        Played {
            kicks: hits(&["kick", "heart", "boom"]),
            snares: hits(&["snare", "clap", "ghost", "brush"]),
            hats: hits(&["hat", "open", "ride", "shaker", "tick"]),
            bass: sorted(notes(&["bass", "sub", "low", "acid"])),
            tune: sorted(notes(&["lead", "strings", "riff", "high"]).chain(keys)),
        }
    }

    /// Seconds for one beat, as exactly as it is played.
    pub fn beat(&self) -> f64 {
        self.beat
    }
}

/// In the order it is heard, and what begins together counts once.
fn sorted(times: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut times: Vec<f64> = times.collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|next, before| *next - *before < 0.03);
    times
}

/// A demo that is being made.
pub struct Making {
    desk: Desk,
    master: Master,
    rate: f64,
    left: Vec<f32>,
    right: Vec<f32>,
    /// Played by the desk, and finished by the master.
    played: usize,
    ready: usize,
}

impl Making {
    pub fn new(demo: &Demo, rate: f64) -> Self {
        let mut desk = Desk::new((demo.compose)(), demo.draw, &demo.room, rate);
        (demo.wire)(&mut desk);
        let total = (demo.seconds() * rate).ceil() as usize;
        Self { desk, master: Master::new(rate, demo.gain), rate, left: vec![0.0; total], right: vec![0.0; total], played: 0, ready: 0 }
    }

    /// How many samples there will be.
    pub fn total(&self) -> usize {
        self.left.len()
    }

    pub fn done(&self) -> bool {
        self.ready == self.total()
    }

    /// Makes a sixth of a second more, and hands over what can be heard now.
    pub fn step(&mut self) -> [&[f32]; 2] {
        let before = self.ready;
        if !self.done() {
            let (from, to) = (self.played, self.total().min(self.played + BLOCK));
            self.desk.play(&mut self.left[from..to], &mut self.right[from..to]);
            // The last of the echoes fades to nothing.
            let (total, closing) = (self.total(), (self.rate * 0.3) as usize);
            for i in from.max(total.saturating_sub(closing))..to {
                let level = (total - 1 - i) as f32 / closing as f32;
                self.left[i] *= level;
                self.right[i] *= level;
            }
            self.played = to;
            self.ready = self.master.run(&mut self.left, &mut self.right, to, to == total);
        }
        [&self.left[before..self.ready], &self.right[before..self.ready]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_written_is_played() {
        for demo in &DEMOS {
            let making = Making::new(demo, 44_100.0);
            assert_eq!(making.desk.unused(), Vec::<&str>::new(), "{}", demo.id);
        }
    }

    /// Slow without optimising, so only the beginning of each.
    #[test]
    fn begins_with_music() {
        for demo in &DEMOS {
            let mut making = Making::new(demo, 22_050.0);
            let mut heard: Vec<f32> = vec![];
            while heard.len() < 22_050 * 6 {
                heard.extend(making.step()[0]);
            }
            let loud = (heard.iter().map(|value| value * value).sum::<f32>() / heard.len() as f32).sqrt();
            assert!((0.01..0.4).contains(&loud), "{} {loud}", demo.id);
            assert!(heard.iter().all(|value| value.is_finite() && value.abs() < 0.83), "{}", demo.id);
        }
    }
}
