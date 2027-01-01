//! The floor everybody stands on. It lies nearly flat, and when the song lets go it rolls up round the lens until the
//! first and the last of every row stand shoulder to shoulder overhead.

use crate::math::{glide, mix, V3};
use std::collections::VecDeque;
use std::f64::consts::TAU;

/// So deep and so wide is the floor one of them stands on. The shaders know both.
pub const ROW: f64 = 0.66;
pub const APART: f64 = 0.6;
/// How far the floor is from the middle of the ring once it is closed.
const ROUND: f64 = 6.9;
/// Along a row everybody is somebody else for this long, and then it begins again. The shaders know it.
const AGAIN: i64 = 24;
/// How many stand in a closed row. It follows from how large the ring is, and it is a whole number of those
/// stretches, so the one after the last is the first.
pub const PEOPLE: i64 = (TAU * ROUND / APART / AGAIN as f64 + 0.5) as i64 * AGAIN;
/// How far the floor is bent when that many of them fill a whole turn.
pub const CLOSED: f64 = TAU / (PEOPLE as f64 * APART);

/// Seconds it takes the ring to run one metre along the room, and how the shaders are told what it was a moment ago.
pub const RUNS: f64 = 0.020;
pub const MOMENTS: usize = 12;
pub const MOMENT: f64 = 0.05;

#[derive(Default)]
pub struct Ring {
    /// 0 is the floor as it lies, 1 is closed. It gets all the way to 1, however light the hit was.
    at: f64,
    speed: f64,
    /// Seconds it still stays closed, and how hard it was hit.
    holds: f64,
    heavy: f64,
    /// Closed, it goes in a little on every hit, and springs back.
    pub squeeze: f64,
    squeezes: f64,
    clock: f64,
    bends: VecDeque<[f64; 2]>,
}

impl Ring {
    /// It turns out to be a harder hit than it began as.
    pub fn harder(&mut self, heavy: f64) {
        if self.holds > 0.0 && heavy > self.heavy {
            self.holds += 2.7 * (heavy - self.heavy);
            self.heavy = heavy;
        }
    }

    /// `slam` is how hard the floor is hit in this picture, if it is. `flat` is how far it is bent between two of
    /// them, `kick` the drum, and whoever asked for `calm` only sees it lean in.
    pub fn step(&mut self, dt: f64, slam: Option<f64>, flat: f64, kick: f64, calm: bool) {
        if let Some(heavy) = slam {
            self.heavy = if self.holds > 0.0 { self.heavy.max(heavy) } else { heavy };
            self.holds = 0.7 + 2.7 * heavy;
            self.squeezes += 1.1 * heavy * self.at;
        }
        let steps = (dt * 240.0).ceil().max(1.0);
        let step = dt / steps;
        for _ in 0..steps as usize {
            self.holds -= step;
            let (aim, quick) = if self.holds > 0.0 { (1.15, mix(10.5, 8.0, self.heavy)) } else { (0.0, mix(2.7, 1.7, self.heavy)) };
            self.speed += ((aim - self.at) * quick * quick - self.speed * 2.0 * quick) * step;
            self.at += self.speed * step;
            if self.at >= 1.0 {
                // It claps shut, and what was left of the way goes into everybody in it.
                self.squeezes += 0.16 * self.speed.max(0.0) * self.heavy;
                (self.at, self.speed) = (1.0, 0.0);
            }
            self.squeezes += ((0.45 * kick * self.at - self.squeeze) * 190.0 - self.squeezes * 15.0) * step;
            self.squeeze = (self.squeeze + self.squeezes * step).clamp(-0.5, 1.0);
        }
        self.at = self.at.max(0.0);
        self.clock += dt;
        self.bends.push_front([self.clock, mix(flat, CLOSED, self.roll() * if calm { 0.14 } else { 1.0 })]);
        while self.bends.len() > 2 && self.bends[self.bends.len() - 2][0] < self.clock - MOMENT * MOMENTS as f64 {
            self.bends.pop_back();
        }
    }

    pub fn roll(&self) -> f64 {
        self.at
    }

    /// How far the floor was bent this long ago: what happens under the lens gets to the stage a little later.
    fn then(&self, ago: f64) -> f64 {
        let at = self.clock - ago;
        for pair in self.bends.iter().zip(self.bends.iter().skip(1)) {
            let ([late, new], [early, old]) = pair;
            if *early <= at {
                return mix(*old, *new, ((at - early) / (late - early).max(1e-9)).clamp(0.0, 1.0));
            }
        }
        self.bends.back().map_or(0.01, |last| last[1])
    }

    /// The same for every moment the shaders want to know.
    pub fn moments(&self) -> [f64; MOMENTS] {
        std::array::from_fn(|i| self.then(i as f64 * MOMENT))
    }

    /// How far it is bent so far from the lens, and how far the floor is from the middle there.
    pub fn bent(&self, away: f64) -> [f64; 2] {
        let bent = self.then((away.abs() * RUNS).min(MOMENT * (MOMENTS - 1) as f64));
        [bent, self.small() / bent]
    }

    /// How much smaller the ring is for being squeezed.
    pub fn small(&self) -> f64 {
        1.0 - 0.07 * self.squeeze * self.at
    }

    /// Where a place on the floor is in the room: so far along the row, so high above it, so far from the lens.
    pub fn place(&self, along: f64, high: f64, away: f64) -> V3 {
        let [bent, round] = self.bent(away);
        let (turn, out) = (along * bent, round - high);
        [out * turn.sin(), round - out * turn.cos(), away]
    }
}

/// How far ahead of the lens the middle of it is: you stand on it yourself, near its edge.
pub const MIDDLE: f64 = 1.2;

/// The piece of floor they leave free round you, before a heavy one. Everybody moves out as far as leaves them as
/// close together as before.
#[derive(Default)]
pub struct Pit {
    pub open: f64,
}

impl Pit {
    /// They step back while the song holds its breath, and when it lets go they all come in at once.
    pub fn step(&mut self, dt: f64, hold: f64, slammed: bool) {
        let aim = ((hold - 0.7) / 0.3).clamp(0.0, 1.0);
        if slammed {
            self.open = self.open.min(0.75);
        }
        glide(&mut self.open, aim, dt, 1.3, 0.16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(heavy: f64, fps: usize, seconds: f64) -> Vec<f64> {
        let mut ring = Ring::default();
        let dt = 1.0 / fps as f64;
        (0..(seconds * fps as f64) as usize)
            .map(|i| {
                ring.step(dt, (i == 0).then_some(heavy), 0.02, 0.0, false);
                ring.roll()
            })
            .collect()
    }

    #[test]
    fn a_closed_row_is_a_whole_turn_and_the_one_after_the_last_is_the_first() {
        assert_eq!(PEOPLE % AGAIN, 0);
        assert!((PEOPLE as f64 * APART * CLOSED - TAU).abs() < 1e-12);
        let mut ring = Ring::default();
        (0..120).for_each(|i| ring.step(1.0 / 60.0, (i == 0).then_some(1.0), 0.02, 0.0, false));
        for away in [0.0, 3.0, 20.0] {
            for odd in [0.0, 0.5] {
                let (first, next) = (-(PEOPLE / 2) as f64 + odd, (PEOPLE / 2) as f64 + odd);
                let [a, b] = [first, next].map(|column| ring.place(column * APART, 1.7, away));
                assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-9), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn it_closes_all_the_way_however_light_the_hit() {
        for fps in [24, 60, 144] {
            for heavy in [0.1, 0.35, 0.7, 1.0] {
                let went = after(heavy, fps, 9.0);
                let shut = went.iter().filter(|at| **at == 1.0).count() as f64 / fps as f64;
                let first = went.iter().position(|at| *at == 1.0).expect("it closes") as f64 / fps as f64;
                assert!(first < 0.6, "{fps} fps, {heavy}: closed after {first} s");
                assert!(shut > 0.4, "{fps} fps, {heavy}: closed for {shut} s");
                assert!(went.iter().all(|at| (0.0..=1.0).contains(at)) && went.last().is_some_and(|at| *at < 0.02));
            }
        }
    }

    #[test]
    fn a_light_one_is_quicker_and_shorter() {
        let (light, heavy) = (after(0.3, 60, 9.0), after(1.0, 60, 9.0));
        let (shut, open) = (|went: &[f64]| went.iter().position(|at| *at == 1.0), |went: &[f64]| went.iter().rposition(|at| *at > 0.1));
        assert!(shut(&light) < shut(&heavy) && open(&light) < open(&heavy));
    }

    #[test]
    fn another_hit_keeps_it_closed() {
        let mut ring = Ring::default();
        for i in 0..240 {
            ring.step(1.0 / 60.0, (i % 60 == 0).then_some(0.4), 0.02, 0.0, false);
            assert!(i < 60 || ring.roll() == 1.0);
        }
    }

    #[test]
    fn whoever_wants_it_calm_never_sees_it_turn_over() {
        let mut ring = Ring::default();
        for i in 0..300 {
            ring.step(1.0 / 60.0, (i == 0).then_some(1.0), 0.02, 1.0, true);
            assert!(ring.moments().iter().all(|bent| *bent < 0.3 * CLOSED));
        }
    }
}
