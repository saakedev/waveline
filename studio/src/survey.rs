//! Reads a whole song before it is over: how it is shaped, how fast it goes and where it breaks open. Fed with the song
//! bit by bit, it keeps only what it needs, so an hour of music takes no more room than a photo.

use crate::beat::{self, Tempo};
use crate::foresee;

/// Into how many parts a song is cut for the line that shows it.
pub const PARTS: usize = 600;
/// Frames that are looked at together.
const LOOK: usize = 1024;

pub struct Survey {
    rate: f64,
    /// Bass needs no more than a sample in eight.
    skip: usize,
    thin: Vec<f32>,
    sum: f32,
    summed: usize,
    /// How loud each look is, and how often the wave crosses the middle.
    looks: Vec<[f32; 2]>,
    peak: f32,
    crossings: u32,
    above: bool,
    frames: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// How loud every part is next to the loudest, and how bright, 0 to 1.
    pub loud: Vec<f32>,
    pub bright: Vec<f32>,
    /// When the floor comes back, in seconds.
    pub drops: Vec<f64>,
    pub tempo: Option<Tempo>,
    pub seconds: f64,
}

impl Survey {
    pub fn new(rate: f64) -> Self {
        let skip = (rate / 5500.0).round().max(1.0) as usize;
        Self { rate, skip, thin: vec![], sum: 0.0, summed: 0, looks: vec![], peak: 0.0, crossings: 0, above: true, frames: 0 }
    }

    pub fn take(&mut self, sound: impl IntoIterator<Item = [f32; 2]>) {
        for [left, right] in sound {
            self.sum += (left + right) * 0.5;
            self.summed += 1;
            if self.summed == self.skip {
                self.thin.push(self.sum / self.skip as f32);
                (self.sum, self.summed) = (0.0, 0);
            }
            self.peak = self.peak.max(left.abs()).max(right.abs());
            let above = left >= 0.0;
            self.crossings += u32::from(above != self.above);
            self.above = above;
            self.frames += 1;
            if self.frames.is_multiple_of(LOOK as u64) {
                self.looks.push([self.peak, self.crossings as f32 / LOOK as f32]);
                (self.peak, self.crossings) = (0.0, 0);
            }
        }
    }

    pub fn finish(self, stop: impl Fn() -> bool) -> Shape {
        let slow = self.rate / self.skip as f64;
        let (loud, bright) = self.outline();
        Shape { loud, bright, drops: foresee::drops(&self.thin, slow, stop), tempo: beat::of_song(&self.thin, slow), seconds: self.frames as f64 / self.rate }
    }

    fn outline(&self) -> (Vec<f32>, Vec<f32>) {
        let count = self.looks.len();
        if count == 0 {
            return (vec![0.0; PARTS], vec![0.0; PARTS]);
        }
        let part = |part: usize| {
            let from = part * count / PARTS;
            &self.looks[from..((part + 1) * count / PARTS).max(from + 1)]
        };
        let peak = |list: &[[f32; 2]]| list.iter().fold(0.0f32, |peak, [loud, _]| peak.max(*loud));
        let top = peak(&self.looks).max(0.001);
        // How often the wave crosses the middle tells bass from hats without looking at pitches.
        let bright = |list: &[[f32; 2]]| (list[list.len() / 2][1].sqrt() * 1.9).min(1.0);
        ((0..PARTS).map(|at| peak(part(at)) / top).collect(), (0..PARTS).map(|at| bright(part(at))).collect())
    }
}

impl Shape {
    /// Seconds until the next drop.
    pub fn ahead(&self, now: f64) -> f64 {
        self.drops.iter().map(|drop| drop - now).find(|left| *left > 0.0).unwrap_or(f64::INFINITY)
    }

    /// How wide the line of a song swings. Most songs are loud nearly all the time, so the quietest and the loudest
    /// moments are pulled apart; otherwise every song would draw the same line.
    pub fn swing(&self) -> Vec<f32> {
        let count = self.loud.len();
        let even: Vec<f32> = (0..count)
            .map(|i| {
                let near = &self.loud[i.saturating_sub(4)..(i + 5).min(count)];
                near.iter().sum::<f32>() / near.len() as f32
            })
            .collect();
        let mut order = even.clone();
        order.sort_by(f32::total_cmp);
        let at = |part: f32| order.get((count as f32 * part) as usize).copied().unwrap_or(0.0);
        let (low, high) = (at(0.06), at(0.97));
        even.iter().map(|value| 0.07 + 0.93 * ((value - low) / (high - low).max(0.05)).clamp(0.0, 1.0).powf(1.5)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn reads_a_song_to_the_end() {
        const RATE: f64 = 44_100.0;
        // A kick at 120 with the floor gone from 30 to 40 seconds, and hats over the last ten.
        let song = (0..(70.0 * RATE) as usize).map(|i| {
            let t = i as f64 / RATE;
            let since = t % 0.5;
            let kick = if (30.0..40.0).contains(&t) { 0.0 } else { (since * 55.0 * TAU).sin() * (-since * 6.0).exp() * 0.7 };
            let hat = if t > 60.0 { (t * 9000.0 * TAU).sin() * 0.7 } else { 0.0 };
            let value = (kick * 0.9 + hat + (t * 900.0).sin() * 0.05) as f32;
            [value, value]
        });
        let mut survey = Survey::new(RATE);
        survey.take(song);
        let shape = survey.finish(|| false);
        assert!((shape.seconds - 70.0).abs() < 0.01);
        assert!((shape.tempo.map_or(0.0, |tempo| tempo.bpm) - 120.0).abs() < 0.3, "{:?}", shape.tempo);
        assert!(shape.drops.len() == 1 && (shape.drops[0] - 40.0).abs() < 0.1, "{:?}", shape.drops);
        assert!((shape.ahead(35.0) - 5.0).abs() < 0.1 && shape.ahead(50.0).is_infinite());
        // 600 parts for 70 seconds: 300 is the quiet stretch, 550 the hats.
        assert!(shape.loud[300] < 0.1 && shape.loud[550] > 0.5 && shape.bright[550] > shape.bright[100] + 0.4);
        assert!(shape.swing()[300] < 0.1 && shape.swing().iter().all(|value| (0.0..=1.0).contains(value)));
    }

    #[test]
    fn nothing_is_no_trouble() {
        let shape = Survey::new(48_000.0).finish(|| false);
        assert_eq!((shape.loud.len(), shape.seconds, shape.tempo), (PARTS, 0.0, None));
        assert_eq!(shape.swing().len(), PARTS);
    }
}
