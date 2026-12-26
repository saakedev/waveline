//! Three looks at the sound at once. A short one knows when something happens, a long one knows which pitch it was, and
//! a deep one, of only the lowest notes and for longer still, tells two strings of a bass apart.

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Looks at the last `size` samples again and again. Asks for no memory after it was made.
pub struct Look {
    plan: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    given: Vec<f32>,
    turned: Vec<Complex<f32>>,
    spare: Vec<Complex<f32>>,
    /// How much of the last look is kept.
    keep: f32,
    /// How strong every pitch is, 1 for a pure tone at its loudest.
    pub strong: Vec<f32>,
}

impl Look {
    /// `keep` is how much stays from one look to the next, 0 to 1.
    pub fn new(size: usize, keep: f64) -> Self {
        let plan = RealFftPlanner::new().plan_fft_forward(size);
        let window: Vec<f64> = (0..size).map(|i| 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / size as f64).cos()).collect();
        let sum: f64 = window.iter().sum();
        Self {
            window: window.iter().map(|value| (value * 2.0 / sum) as f32).collect(),
            given: plan.make_input_vec(),
            turned: plan.make_output_vec(),
            spare: plan.make_scratch_vec(),
            strong: vec![0.0; size / 2],
            keep: keep as f32,
            plan,
        }
    }

    pub fn size(&self) -> usize {
        self.window.len()
    }

    pub fn forget(&mut self) {
        self.strong.fill(0.0);
    }

    /// `sound` ends with the newest sample.
    pub fn look(&mut self, sound: &[f32]) {
        let sound = &sound[sound.len() - self.window.len()..];
        for ((to, value), weight) in self.given.iter_mut().zip(sound).zip(&self.window) {
            *to = value * weight;
        }
        // It only fails when the sizes don't fit, and they were made to.
        let _ = self.plan.process_with_scratch(&mut self.given, &mut self.turned, &mut self.spare);
        for (strong, turned) in self.strong.iter_mut().zip(&self.turned) {
            *strong += (turned.norm_sqr().sqrt() - *strong) * (1.0 - self.keep);
        }
    }
}

/// The last samples in one piece, however they came in: everything is written down twice, half a ring apart.
pub struct Ring {
    twice: Vec<f32>,
    at: usize,
}

impl Ring {
    pub fn new(size: usize) -> Self {
        Self { twice: vec![0.0; size * 2], at: 0 }
    }

    pub fn push(&mut self, value: f32) {
        let size = self.twice.len() / 2;
        self.twice[self.at] = value;
        self.twice[self.at + size] = value;
        self.at = (self.at + 1) % size;
    }

    /// All of it, the newest last.
    pub fn last(&self) -> &[f32] {
        &self.twice[self.at..self.at + self.twice.len() / 2]
    }

    pub fn forget(&mut self) {
        self.twice.fill(0.0);
    }
}

/// Lets only the lowest notes through and keeps one sample in `skip`.
pub struct Thin {
    skip: usize,
    count: usize,
    parts: [f64; 5],
    memory: [[f64; 4]; 2],
}

impl Thin {
    pub fn new(rate: f64, skip: usize) -> Self {
        // Two filters of the second order in a row, closed well below what the thinned sound can still hold.
        let w = TAU * (rate / skip as f64 * 0.3) / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        Self {
            skip,
            count: 0,
            parts: [(1.0 - cos) / 2.0 / a0, (1.0 - cos) / a0, (1.0 - cos) / 2.0 / a0, -2.0 * cos / a0, (1.0 - alpha) / a0],
            memory: [[0.0; 4]; 2],
        }
    }

    pub fn push(&mut self, value: f32) -> Option<f32> {
        let mut x = f64::from(value);
        let [b0, b1, b2, a1, a2] = self.parts;
        for memory in &mut self.memory {
            let [x1, x2, y1, y2] = *memory;
            // The smallest numbers there are cost a hundred times as much, so silence gets a floor.
            let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2 + 1e-20;
            *memory = [x, x1, y, y1];
            x = y;
        }
        self.count = (self.count + 1) % self.skip;
        (self.count == 0).then_some(x as f32)
    }
}
