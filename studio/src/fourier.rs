//! Which pitches a piece of sound is made of, worked out the way browsers do (Web Audio's AnalyserNode), so the picture
//! answers a song the same way wherever it plays.

use std::f64::consts::{PI, TAU};

/// Looks at the last `size` samples, again and again.
pub struct Analyser {
    size: usize,
    /// How much of the last look is kept, 0 to 1.
    smoothing: f64,
    window: Vec<f64>,
    turns: Vec<[f64; 2]>,
    real: Vec<f64>,
    imaginary: Vec<f64>,
    smooth: Vec<f64>,
    pub decibels: Vec<f32>,
}

impl Analyser {
    /// # Panics
    /// When `size` is no power of two.
    pub fn new(size: usize, smoothing: f64) -> Self {
        assert!(size.is_power_of_two() && size > 1);
        let window = (0..size).map(|i| i as f64 / size as f64).map(|x| 0.42 - 0.5 * (TAU * x).cos() + 0.08 * (2.0 * TAU * x).cos()).collect();
        let turns = (0..size / 2).map(|i| -TAU * i as f64 / size as f64).map(|angle| [angle.cos(), angle.sin()]).collect();
        let half = size / 2;
        Self {
            size,
            smoothing,
            window,
            turns,
            real: vec![0.0; size],
            imaginary: vec![0.0; size],
            smooth: vec![0.0; half],
            decibels: vec![f32::NEG_INFINITY; half],
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn forget(&mut self) {
        self.smooth.fill(0.0);
        self.decibels.fill(f32::NEG_INFINITY);
    }

    /// `sample(0)` is the oldest of the last `size` samples.
    pub fn look(&mut self, sample: impl Fn(usize) -> f64) {
        let bits = self.size.trailing_zeros();
        for (i, weight) in self.window.iter().enumerate() {
            let to = i.reverse_bits() >> (usize::BITS - bits);
            self.real[to] = sample(i) * weight;
        }
        self.imaginary.fill(0.0);
        let mut half = 1;
        while half < self.size {
            let apart = self.size / (half * 2);
            for start in (0..self.size).step_by(half * 2) {
                for k in 0..half {
                    let [cos, sin] = self.turns[k * apart];
                    let (a, b) = (start + k, start + k + half);
                    let real = self.real[b] * cos - self.imaginary[b] * sin;
                    let imaginary = self.real[b] * sin + self.imaginary[b] * cos;
                    self.real[b] = self.real[a] - real;
                    self.imaginary[b] = self.imaginary[a] - imaginary;
                    self.real[a] += real;
                    self.imaginary[a] += imaginary;
                }
            }
            half *= 2;
        }
        for (bin, smooth) in self.smooth.iter_mut().enumerate() {
            let much = self.real[bin].hypot(self.imaginary[bin]) / self.size as f64;
            *smooth = self.smoothing * *smooth + (1.0 - self.smoothing) * much;
            self.decibels[bin] = (20.0 * smooth.log10()) as f32;
        }
    }

    /// How loud one pitch is, from 0 to 255, as browsers count it.
    pub fn byte(&self, bin: usize) -> f64 {
        ((f64::from(self.decibels[bin]) + 100.0) / 70.0 * 255.0).clamp(0.0, 255.0).floor()
    }
}

/// A pure tone, for tests.
pub fn tone(hertz: f64, rate: f64) -> impl Fn(usize) -> f64 {
    move |i| (i as f64 / rate * hertz * 2.0 * PI).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_stands_where_its_pitch_is() {
        let mut analyser = Analyser::new(4096, 0.0);
        // Exactly the hundredth pitch, at full loudness: half of it goes to each side, and the window takes its share.
        analyser.look(tone(100.0 * 48_000.0 / 4096.0, 48_000.0));
        let loudest = (0..2048).max_by(|a, b| analyser.decibels[*a].total_cmp(&analyser.decibels[*b]));
        assert_eq!(loudest, Some(100));
        assert!((f64::from(analyser.decibels[100]) - 20.0 * (0.42_f64 / 2.0).log10()).abs() < 1e-4);
        assert!(analyser.decibels[110] < -100.0);
    }

    #[test]
    fn smoothing_lets_go_slowly() {
        let mut analyser = Analyser::new(1024, 0.5);
        analyser.look(tone(3000.0, 48_000.0));
        let loud = analyser.decibels[64];
        analyser.look(|_| 0.0);
        assert!((loud - analyser.decibels[64] - 6.0206).abs() < 0.001);
        analyser.forget();
        assert_eq!(analyser.byte(64), 0.0);
    }
}
