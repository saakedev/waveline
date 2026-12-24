//! The room a track is played in: every sound falls into noise that fades, and comes back as an echo of everything.

use super::theory::Dice;
use std::f64::consts::TAU;

/// How many samples are worked on at once.
pub const BLOCK: usize = 8192;
const SIZE: usize = BLOCK * 2;

#[derive(Clone, Copy)]
pub struct Room {
    pub seconds: f64,
    /// How long until the first echo.
    pub wait: f64,
    pub bright: f64,
    pub dark: f64,
    pub low: f64,
    pub seed: u32,
    pub level: f64,
}

impl Default for Room {
    fn default() -> Self {
        Self { seconds: 2.0, wait: 0.018, bright: 7000.0, dark: 1400.0, low: 220.0, seed: 7, level: 1.0 }
    }
}

impl Room {
    /// Noise that loses its treble as it fades.
    fn side(&self, rate: f64, side: u32) -> Vec<f32> {
        let wait = (self.wait * rate).round() as usize;
        let length = (self.seconds * rate).round() as usize;
        let mut dice = Dice::new(self.seed + side * 101);
        let cut = 1.0 - (-TAU * self.low / rate).exp();
        let (mut smooth, mut rumble, mut keep, mut energy) = (0.0, 0.0, 0.0, 0.0);
        let mut out = vec![0.0; wait];
        for i in 0..length {
            let t = i as f64 / rate;
            if i % 32 == 0 {
                keep = 1.0 - (-TAU * (self.dark + (self.bright - self.dark) * (-4.0 * t / self.seconds).exp()) / rate).exp();
            }
            smooth += (dice.roll() * 2.0 - 1.0 - smooth) * keep;
            rumble += (smooth - rumble) * cut;
            let value = (smooth - rumble) * (-6.9 * t / self.seconds).exp() * (t * 90.0).min(1.0) * ((self.seconds - t) * 20.0).min(1.0);
            energy += value * value;
            out.push(value);
        }
        let scale = 1.0 / energy.sqrt();
        out.into_iter().map(|value| (value * scale) as f32).collect()
    }
}

type Complex = [f32; 2];

fn times(a: Complex, b: Complex) -> Complex {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

struct Fourier {
    turns: Vec<Complex>,
}

impl Fourier {
    fn new() -> Self {
        Self { turns: (0..SIZE / 2).map(|i| -TAU * i as f64 / SIZE as f64).map(|angle| [angle.cos() as f32, angle.sin() as f32]).collect() }
    }

    fn run(&self, data: &mut [Complex]) {
        let bits = SIZE.trailing_zeros();
        for i in 0..SIZE {
            let to = i.reverse_bits() >> (usize::BITS - bits);
            if i < to {
                data.swap(i, to);
            }
        }
        let mut half = 1;
        while half < SIZE {
            let apart = SIZE / (half * 2);
            for part in data.chunks_exact_mut(half * 2) {
                let (first, second) = part.split_at_mut(half);
                for ((a, b), turn) in first.iter_mut().zip(second).zip(self.turns.iter().step_by(apart)) {
                    let turned = times(*b, *turn);
                    *b = [a[0] - turned[0], a[1] - turned[1]];
                    *a = [a[0] + turned[0], a[1] + turned[1]];
                }
            }
            half *= 2;
        }
    }

    /// The pitches in two sounds at once. Both are plain numbers, so one can ride along as the other's imaginary half.
    fn pitches(&self, left: &[f32], right: &[f32]) -> Pitches {
        let mut data = vec![[0.0; 2]; SIZE];
        for (to, (left, right)) in data.iter_mut().zip(left.iter().zip(right)) {
            *to = [*left, *right];
        }
        self.run(&mut data);
        (0..=BLOCK)
            .map(|k| {
                let ([a, b], [c, d]) = (data[k], data[(SIZE - k) % SIZE]);
                [[(a + c) / 2.0, (b - d) / 2.0], [(b + d) / 2.0, (c - a) / 2.0]]
            })
            .collect()
    }
}

/// For every pitch, how much of it is left and right.
type Pitches = Vec<[Complex; 2]>;

/// A room that has been built, with everything still hanging in it.
pub struct Echoes {
    fourier: Fourier,
    response: Vec<Pitches>,
    /// What was played lately, the newest first.
    played: std::collections::VecDeque<Pitches>,
    /// The half of the last block that sticks out over its end.
    over: Vec<Complex>,
}

impl Echoes {
    pub fn new(room: &Room, rate: f64) -> Self {
        Self::of(&room.side(rate, 0), &room.side(rate, 1))
    }

    fn of(left: &[f32], right: &[f32]) -> Self {
        let fourier = Fourier::new();
        let response: Vec<Pitches> = left.chunks(BLOCK).zip(right.chunks(BLOCK)).map(|(left, right)| fourier.pitches(left, right)).collect();
        Self { fourier, response, played: Default::default(), over: vec![[0.0; 2]; BLOCK] }
    }

    /// Adds what the room gives back to `out`, for one block of sound.
    pub fn play(&mut self, left: &[f32], right: &[f32], level: f32, [out_left, out_right]: [&mut [f32]; 2]) {
        self.played.push_front(self.fourier.pitches(left, right));
        self.played.truncate(self.response.len());
        let mut sums = vec![[[0.0_f32; 2]; 2]; BLOCK + 1];
        for (played, response) in self.played.iter().zip(&self.response) {
            for (sum, (played, response)) in sums.iter_mut().zip(played.iter().zip(response)) {
                for side in 0..2 {
                    let [real, imaginary] = times(played[side], response[side]);
                    sum[side][0] += real;
                    sum[side][1] += imaginary;
                }
            }
        }
        // Back to sound: the same trick the other way round, on a mirrored picture.
        let mut data = vec![[0.0; 2]; SIZE];
        for (k, [[a, b], [c, d]]) in sums.into_iter().enumerate() {
            data[k] = [a - d, -(b + c)];
            if k > 0 && k < BLOCK {
                data[SIZE - k] = [a + d, b - c];
            }
        }
        self.fourier.run(&mut data);
        let scale = level / SIZE as f32;
        for (i, (left, right)) in out_left.iter_mut().zip(out_right).enumerate() {
            *left += (data[i][0] + self.over[i][0]) * scale;
            *right += (-data[i][1] + self.over[i][1]) * scale;
        }
        for (over, [left, right]) in self.over.iter_mut().zip(&data[BLOCK..]) {
            *over = [*left, -right];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_back_what_was_played_later_and_softer() {
        // A room with one echo on each side, a good way into its second and third block.
        let (mut left, mut right) = (vec![0.0; 20_000], vec![0.0; 20_000]);
        left[9000] = 0.5;
        right[17_000] = -0.25;
        let mut echoes = Echoes::of(&left, &right);
        let mut heard = [vec![], vec![]];
        for block in 0..4 {
            let mut played = vec![0.0; BLOCK];
            if block == 0 {
                played[100] = 1.0;
                played[8000] = 0.5;
            }
            let (mut a, mut b) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
            echoes.play(&played, &played, 1.0, [&mut a, &mut b]);
            heard[0].extend(a);
            heard[1].extend(b);
        }
        for (side, wanted) in [vec![(9100, 0.5), (17_000, 0.25)], vec![(17_100, -0.25), (25_000, -0.125)]].into_iter().enumerate() {
            for (at, value) in heard[side].iter().enumerate() {
                let want = wanted.iter().find(|(place, _)| *place == at).map_or(0.0, |(_, value)| *value);
                assert!((value - want).abs() < 1e-5, "{side} {at}: {value}");
            }
        }
    }
}
