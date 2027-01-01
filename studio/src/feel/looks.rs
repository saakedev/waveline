//! Three looks at the sound at once. A short one knows when something happens, a long one knows which pitch it was, and
//! a deep one, of only the lowest notes and for longer still, tells two strings of a bass apart.

use std::f64::consts::TAU;

/// Takes a sound apart into pitches. Two samples are worked out as one number with two sides, which halves the work, and
/// the sides lie in rows of their own, so that the processor can take several at once.
struct Fourier {
    /// Where every pair has to stand before the first turn.
    order: Vec<u16>,
    /// The turns of every round, one round after the other, and those that take the pairs apart again.
    turns: [Vec<f32>; 2],
    apart: [Vec<f32>; 2],
    real: Vec<f32>,
    other: Vec<f32>,
}

fn turns(parts: impl Iterator<Item = f64>) -> [Vec<f32>; 2] {
    parts.map(|part| ((-TAU * part).cos() as f32, (-TAU * part).sin() as f32)).unzip().into()
}

impl Fourier {
    /// `size` is a power of two, 16 at least.
    fn new(size: usize) -> Self {
        let pairs = size / 2;
        let bits = pairs.trailing_zeros();
        let rounds = (2..bits).map(|round| 1usize << round);
        Self {
            order: (0..pairs).map(|i| (i.reverse_bits() >> (usize::BITS - bits)) as u16).collect(),
            turns: turns(rounds.flat_map(|half| (0..half).map(move |k| k as f64 / (half * 2) as f64))),
            apart: turns((0..pairs).map(|k| k as f64 / size as f64)),
            real: vec![0.0; pairs],
            other: vec![0.0; pairs],
        }
    }

    /// Writes how strong every pitch of `sound`, times `window`, is into `found`.
    fn run(&mut self, sound: &[f32], window: &[f32], found: &mut [f32]) {
        let (real, other) = (&mut self.real[..], &mut self.other[..]);
        let pairs = real.len();
        for ((real, other), from) in real.iter_mut().zip(other.iter_mut()).zip(&self.order) {
            let at = usize::from(*from) * 2;
            (*real, *other) = (sound[at] * window[at], sound[at + 1] * window[at + 1]);
        }
        // The first two rounds in one: there every turn is a quarter or none.
        for (r, o) in real.as_chunks_mut::<4>().0.iter_mut().zip(other.as_chunks_mut::<4>().0) {
            let (a, b, c, d) = (r[0] + r[1], r[0] - r[1], r[2] + r[3], r[2] - r[3]);
            let (e, f, g, h) = (o[0] + o[1], o[0] - o[1], o[2] + o[3], o[2] - o[3]);
            *r = [a + c, b + h, a - c, b - h];
            *o = [e + g, f - d, e - g, f + d];
        }
        let (mut half, mut from) = (4, 0);
        while half < pairs {
            let (cos, sin) = (&self.turns[0][from..from + half], &self.turns[1][from..from + half]);
            for (real, other) in real.chunks_exact_mut(half * 2).zip(other.chunks_exact_mut(half * 2)) {
                let ((ra, rb), (oa, ob)) = (real.split_at_mut(half), other.split_at_mut(half));
                let sides = ra.iter_mut().zip(rb).zip(oa.iter_mut().zip(ob)).zip(cos.iter().zip(sin));
                for (((ra, rb), (oa, ob)), (cos, sin)) in sides {
                    let (r, o) = (*rb * cos - *ob * sin, *rb * sin + *ob * cos);
                    (*rb, *ob) = (*ra - r, *oa - o);
                    (*ra, *oa) = (*ra + r, *oa + o);
                }
            }
            (half, from) = (half * 2, from + half);
        }
        // Every pitch and the one as far from the other end hold each other's halves.
        let (cos, sin) = (&self.apart[0][1..], &self.apart[1][1..]);
        found[0] = (real[0] + other[0]).abs();
        let ends = real[1..].iter().zip(&other[1..]).zip(real[1..].iter().rev().zip(other[1..].iter().rev()));
        for (((found, ((a, b), (c, d))), cos), sin) in found[1..].iter_mut().zip(ends).zip(cos).zip(sin) {
            let (x, y) = (b + d, c - a);
            let (r, o) = (a + c + x * cos - y * sin, b - d + x * sin + y * cos);
            *found = (r * r + o * o).sqrt() / 2.0;
        }
    }
}

/// Looks at the last `size` samples again and again. Asks for no memory after it was made.
pub struct Look {
    fourier: Fourier,
    window: Vec<f32>,
    /// How much of the last look is kept.
    keep: f32,
    now: Vec<f32>,
    /// How strong every pitch is, 1 for a pure tone at its loudest.
    pub strong: Vec<f32>,
}

impl Look {
    /// `keep` is how much stays from one look to the next, 0 to 1.
    pub fn new(size: usize, keep: f64) -> Self {
        let window: Vec<f64> = (0..size).map(|i| 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / size as f64).cos()).collect();
        let sum: f64 = window.iter().sum();
        Self {
            fourier: Fourier::new(size),
            window: window.iter().map(|value| (value * 2.0 / sum) as f32).collect(),
            now: vec![0.0; size / 2],
            strong: vec![0.0; size / 2],
            keep: keep as f32,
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
        self.fourier.run(&sound[sound.len() - self.window.len()..], &self.window, &mut self.now);
        for (strong, now) in self.strong.iter_mut().zip(&self.now) {
            *strong += (now - *strong) * (1.0 - self.keep);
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

    pub fn forget(&mut self) {
        self.count = 0;
        self.memory = [[0.0; 4]; 2];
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
