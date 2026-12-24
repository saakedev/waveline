//! The four plain waves, drawn without any pitch the sound can't carry.

use super::kit::sine;
use std::f64::consts::PI;
use std::sync::OnceLock;

const TABLE: usize = 4096;
const MOST: usize = TABLE / 2;
/// Tables for every octave: each has a quarter fewer overtones than the one before.
const STEPS: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
}

/// One table for every number of overtones, the richest first.
type Tables = Vec<Vec<f32>>;

fn overtones(step: usize) -> usize {
    (MOST as f64 / (step as f64 / STEPS).exp2()).floor() as usize
}

impl Wave {
    /// How strong one overtone is.
    fn strength(self, n: usize) -> f64 {
        let x = n as f64 * PI;
        match self {
            Self::Sine => f64::from(n == 1),
            Self::Saw => 2.0 / x * if n % 2 == 1 { 1.0 } else { -1.0 },
            Self::Square => 2.0 / x * if n % 2 == 1 { 2.0 } else { 0.0 },
            Self::Triangle => 8.0 * (x / 2.0).sin().round() / (x * x),
        }
    }

    fn tables(self) -> &'static Tables {
        static TABLES: [OnceLock<Tables>; 4] = [const { OnceLock::new() }; 4];
        TABLES[self as usize].get_or_init(|| {
            let count = (0..).find(|step| overtones(*step) < 1).unwrap_or(1);
            let mut tables = vec![vec![]; count];
            let mut sum = vec![0.0; TABLE];
            let mut n = 1;
            // From the plainest to the richest, each builds on the one before.
            for step in (0..count).rev() {
                while n <= overtones(step) {
                    let strength = self.strength(n);
                    if strength != 0.0 {
                        for (i, value) in sum.iter_mut().enumerate() {
                            *value += strength * sine((i * n % TABLE) as f64 / TABLE as f64);
                        }
                    }
                    n += 1;
                }
                tables[step] = sum.clone();
            }
            // Browsers scale a wave so that its richest table just reaches 1, and the tracks were mixed that way.
            let peak = tables[0].iter().fold(0.0, |peak, value: &f64| value.abs().max(peak));
            tables.into_iter().map(|table| (0..=TABLE).map(|i| (table[i % TABLE] / peak) as f32).collect()).collect()
        })
    }

    /// The table for one pitch.
    pub fn at(self, hertz: f64, rate: f64) -> &'static [f32] {
        let tables = self.tables();
        let room = rate / 2.0 / hertz.abs().max(1.0);
        let step = ((MOST as f64 / room).log2() * STEPS).ceil().max(0.0) as usize;
        &tables[step.min(tables.len() - 1)]
    }
}

/// `turns` is between 0 and 1.
pub fn read(table: &[f32], turns: f64) -> f64 {
    let position = turns * TABLE as f64;
    let index = (position as usize).min(TABLE - 1);
    let (a, b) = (f64::from(table[index]), f64::from(table[index + 1]));
    a + (b - a) * (position - index as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_look_like_their_names() {
        let low = |wave: Wave, turns| read(wave.at(30.0, 48_000.0), turns);
        assert!((low(Wave::Triangle, 0.25) - 1.0).abs() < 0.01 && low(Wave::Triangle, 0.5).abs() < 0.01);
        // Halfway up at a quarter, and scaled by its own overshoot.
        assert!((low(Wave::Saw, 0.25) - 0.5 / 1.179).abs() < 0.01 && (low(Wave::Saw, 0.75) + 0.5 / 1.179).abs() < 0.01);
        assert!((low(Wave::Square, 0.25) - 1.0 / 1.179).abs() < 0.01);
    }

    #[test]
    fn nothing_above_what_the_sound_can_carry() {
        for hertz in [30.0, 440.0, 3000.0, 11_000.0] {
            let room = 24_000.0 / hertz;
            let step = ((MOST as f64 / room).log2() * STEPS).ceil().max(0.0) as usize;
            assert!(overtones(step) as f64 <= room && overtones(step) as f64 > room * 0.6 - 1.0, "{hertz}");
        }
    }
}
