//! Where the beat is. Every tempo from a slow walk to a fast run is kept in mind together with every place inside a beat,
//! as one long list of guesses. Each hop of sound makes the guesses that said "now" more likely when something was
//! struck, and less when nothing was. So the beat is known before it comes, goes on when the drums leave, and a doubt
//! between two tempos lasts only as long as the music leaves one.
//!
//! The way of keeping the guesses is that of Krebs, Böck and Widmer, "An efficient state-space model for joint tempo and
//! meter tracking" (2015), worked out forwards only, because a song that is playing has no end yet.

use crate::beat::Tempo;

/// Looks a second.
pub const RATE: f64 = 100.0;
const SLOWEST: f64 = 55.0;
const FASTEST: f64 = 200.0;
/// The part of a beat in which something struck counts as on it.
const ON: usize = 16;
/// It takes so many looks until something struck is heard. A beat that is known before it comes is said that much earlier.
const AHEAD: f64 = 1.2;
/// How many seconds it goes by when it asks whether the music says the same again.
const LATELY: f64 = 7.0;
/// How hard it is to change the tempo from one beat to the next.
const STUBBORN: f64 = 90.0;

/// How well the last seconds are like themselves a while ago. A song says the same again after a beat, and even more so
/// after a bar, which a wrong tempo never falls in with.
struct Again {
    past: Vec<f32>,
    at: usize,
    usual: f32,
    /// How alike it is after so many looks.
    alike: Vec<f32>,
    keep: f32,
}

impl Again {
    fn new(longest: usize) -> Self {
        let count = longest * 4 + 2;
        Self { past: vec![0.0; count], at: 0, usual: 0.0, alike: vec![0.0; count], keep: (-1.0 / (LATELY * RATE)).exp() as f32 }
    }

    fn forget(&mut self) {
        self.past.fill(0.0);
        self.alike.fill(0.0);
        self.usual = 0.0;
    }

    fn push(&mut self, struck: f32) {
        self.usual += (struck - self.usual) * 0.005;
        let now = struck - self.usual;
        let count = self.past.len();
        self.at = (self.at + 1) % count;
        self.past[self.at] = now;
        // The past in two runs, newest first: up to where the ring begins, and then from its end.
        let (new, old) = self.past.split_at(self.at + 1);
        for (alike, then) in self.alike.iter_mut().zip(new.iter().rev().chain(old.iter().rev())) {
            *alike = *alike * self.keep + now * then;
        }
    }

    /// How well a beat of so many looks falls in with it.
    fn fits(&self, long: usize) -> f32 {
        let near = |beats: usize| {
            let at = long * beats;
            // The longer ago, the less exactly.
            let wide = beats.min(3);
            self.alike[at - wide..=(at + wide).min(self.alike.len() - 1)].iter().copied().fold(0.0f32, f32::max)
        };
        near(1) + near(2) + near(3) + 2.0 * near(4)
    }
}

struct Line {
    /// Looks from one beat to the next.
    long: usize,
    /// How likely this tempo is before anything was heard.
    usual: f32,
    /// How well it falls in with the last seconds, 0 to 1.
    fits: f32,
    /// How likely each place in the beat is. The list stays where it is and the places move over it.
    guesses: Vec<f32>,
}

pub struct Pulse {
    lines: Vec<Line>,
    /// How likely the next beat has another length, for every two of them.
    turns: Vec<f32>,
    ends: Vec<f32>,
    again: Again,
    count: usize,
    sure: f64,
    bpm: f64,
    phase: f64,
    since: f64,
}

impl Default for Pulse {
    fn default() -> Self {
        let longs: Vec<usize> = ((60.0 * RATE / FASTEST) as usize..=(60.0 * RATE / SLOWEST) as usize).collect();
        let mut turns: Vec<f32> = vec![];
        for from in &longs {
            let row: Vec<f64> = longs.iter().map(|to| (-STUBBORN * (*to as f64 / *from as f64 - 1.0).abs()).exp()).collect();
            let sum: f64 = row.iter().sum();
            turns.extend(row.iter().map(|value| (value / sum) as f32));
        }
        let lines = longs.iter().map(|long| Line { long: *long, usual: usual(*long), fits: 1.0, guesses: vec![0.0; *long] }).collect();
        let mut pulse = Self {
            lines,
            turns,
            ends: vec![0.0; longs.len()],
            again: Again::new(longs[longs.len() - 1]),
            count: 0,
            sure: 0.0,
            bpm: 0.0,
            phase: 0.0,
            since: 0.0,
        };
        pulse.forget();
        pulse
    }
}

/// Most music walks at about two beats a second.
fn usual(long: usize) -> f32 {
    let octaves = (60.0 * RATE / long as f64 / 118.0).log2();
    (-0.5 * (octaves / 0.75).powi(2)).exp() as f32
}

impl Pulse {
    pub fn forget(&mut self) {
        let all: f32 = self.lines.iter().map(|line| line.usual).sum();
        for line in &mut self.lines {
            line.guesses.fill(line.usual / all / line.long as f32);
            line.fits = 1.0;
        }
        self.again.forget();
        (self.count, self.sure, self.bpm, self.phase, self.since) = (0, 0.0, 0.0, 0.0, 0.0);
    }

    /// One look. `struck` is how much it sounds like a beat, 0 to 1. Says whether a beat begins right now.
    pub fn push(&mut self, struck: f64) -> bool {
        let struck = struck.clamp(0.005, 0.95) as f32;
        let (on, off) = (struck, (1.0 - struck) / (ON as f32 - 1.0));
        for (end, line) in self.ends.iter_mut().zip(&self.lines) {
            *end = line.guesses[(line.long * (self.count + 1) - 1 - self.count) % line.long];
        }
        self.count += 1;
        self.again.push(struck);
        if self.count.is_multiple_of(10) && self.count > 150 {
            let mut best = 1e-9f32;
            for line in &mut self.lines {
                line.fits = self.again.fits(line.long);
                best = best.max(line.fits);
            }
            for line in &mut self.lines {
                line.fits = (9.0 * (line.fits / best - 1.0)).exp() * line.usual;
            }
        }
        // Now and then somebody just begins anew, on whatever was struck.
        let anew = 0.004 * struck;
        let (mut sum, tempos) = (0.0f32, self.lines.len());
        for (to, line) in self.lines.iter_mut().enumerate() {
            let begins: f32 = self.ends.iter().enumerate().map(|(from, end)| end * self.turns[from * tempos + to]).sum();
            // The guess that stands at the end of its beat becomes the one at its beginning.
            let first = (line.long * self.count - self.count) % line.long;
            line.guesses[first] = begins * line.fits + anew * line.usual / tempos as f32;
            let near = line.long.div_ceil(ON);
            for value in &mut line.guesses {
                *value *= off;
            }
            for place in 0..near {
                line.guesses[(first + place) % line.long] *= on / off;
            }
            sum += line.guesses.iter().sum::<f32>();
        }
        let even = 1.0 / sum.max(1e-30);
        self.lines.iter_mut().flat_map(|line| &mut line.guesses).for_each(|value| *value *= even);
        self.read()
    }

    fn read(&mut self) -> bool {
        // The tempo with the most behind it, together with its neighbours.
        let weight = |line: &Line| line.guesses.iter().sum::<f32>();
        for (end, line) in self.ends.iter_mut().zip(&self.lines) {
            *end = weight(line);
        }
        let around = |at: usize| self.ends[at.saturating_sub(1)..(at + 2).min(self.ends.len())].iter().sum::<f32>();
        let best = (0..self.lines.len()).max_by(|a, b| around(*a).total_cmp(&around(*b))).unwrap_or(0);
        let range = best.saturating_sub(2)..(best + 3).min(self.lines.len());
        let (mut long, mut mass, mut x, mut y) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for at in range {
            let line = &self.lines[at];
            long += line.long as f64 * f64::from(self.ends[at]);
            mass += f64::from(self.ends[at]);
            let first = (line.long * self.count - self.count) % line.long;
            for (i, value) in line.guesses.iter().enumerate() {
                let place = (i + line.long - first) % line.long;
                let (sin, cos) = (std::f64::consts::TAU * place as f64 / line.long as f64).sin_cos();
                x += cos * f64::from(*value);
                y += sin * f64::from(*value);
            }
        }
        let mass = mass.max(1e-9);
        self.bpm = 60.0 * RATE / (long / mass);
        self.sure = (x * x + y * y).sqrt().min(1.0);
        let phase = (y.atan2(x) / std::f64::consts::TAU + AHEAD * mass / long).rem_euclid(1.0);
        self.since += 1.0;
        let turned = phase < 0.5 && self.phase > 0.5 && self.since > 0.55 * long / mass;
        self.phase = phase;
        if turned {
            self.since = 0.0;
        }
        turned && self.is_sure()
    }

    pub fn is_sure(&self) -> bool {
        self.sure > 0.35 && self.count > 200
    }

    /// Where in the beat it is, 0 to 1, and how sure that is.
    pub fn phase(&self) -> (f64, f64) {
        (self.phase, self.sure)
    }

    pub fn tempo(&self) -> Option<Tempo> {
        self.is_sure().then(|| Tempo { bpm: (self.bpm * 10.0).round() / 10.0, confidence: self.sure })
    }
}
