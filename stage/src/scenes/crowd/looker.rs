//! When somebody is feeling spooky, one of the dancers looks over their shoulder at you, now and then. Never two at
//! once, and they dance on.

use super::ring::{APART, ROW};
use crate::frame::ease;
use crate::math::{luck, toward, V3};

/// Seconds one look lasts, and the shortest and the longest wait for the next.
const LOOKS: f64 = 2.6;
const WAITS: [f64; 2] = [18.0, 34.0];
/// How many rows ahead they stand: near enough to be noticed.
const AHEAD: [i64; 3] = [5, 6, 4];

#[derive(Default)]
pub struct Looker {
    /// Their column and row.
    cell: Option<[i64; 2]>,
    seen: f64,
    /// Seconds until the next one, and until this one has looked long enough.
    waits: f64,
    left: f64,
    times: usize,
    spooky: bool,
}

impl Looker {
    /// `eye` is where the lens is, across and along the room, and `slope` how far it looks to the side for every step
    /// ahead.
    pub fn step(&mut self, dt: f64, [x, z]: [f64; 2], slope: f64, spooky: bool) {
        if spooky && !self.spooky {
            self.waits = 0.5;
        }
        self.spooky = spooky;
        self.waits -= dt;
        self.left -= dt;
        if self.cell.is_none() && spooky && self.waits < 0.0 {
            let row = (z / ROW + 0.5).floor() as i64 + AHEAD[self.times % AHEAD.len()];
            let odd = 0.5 * row.rem_euclid(2) as f64;
            let across = x + slope.clamp(-0.5, 0.5) * 0.7 * (row as f64 * ROW - z);
            self.cell = Some([(across / APART - odd).round() as i64, row]);
            self.times += 1;
            self.left = LOOKS;
            self.waits = LOOKS + WAITS[0] + (WAITS[1] - WAITS[0]) * luck(self.times as f64);
        }
        let Some([_, row]) = self.cell else { return };
        let looks = spooky && self.left > 0.0 && row as f64 * ROW - z > 1.2;
        toward(&mut self.seen, f64::from(u8::from(looks)), ease(dt, if looks { 0.20 } else { 0.28 }));
        if !looks && self.seen < 0.02 {
            (self.cell, self.seen) = (None, 0.0);
        }
    }

    /// Their column and row and how far they have come round, for the shader.
    pub fn tell(&self) -> V3 {
        self.cell.map_or([0.0, -1e6, 0.0], |[column, row]| [column as f64, row as f64, self.seen])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_looks_unless_it_is_spooky() {
        let mut looker = Looker::default();
        for i in 0..60 * 120 {
            looker.step(1.0 / 60.0, [0.0, i as f64 * 0.01], 0.0, false);
            assert!(looker.tell()[2] == 0.0);
        }
    }

    #[test]
    fn one_looks_soon_after_the_switch_and_then_only_now_and_then() {
        for fps in [24, 60, 144] {
            let (mut looker, mut looks, mut seen) = (Looker::default(), vec![], 0);
            for i in 0..fps * 180 {
                let z = i as f64 / fps as f64 * 0.5;
                let before = looker.cell;
                looker.step(1.0 / fps as f64, [0.2, z], 0.1, true);
                if before.is_none() && looker.cell.is_some() {
                    looks.push(i as f64 / fps as f64);
                    let away = looker.tell()[1] * ROW - z;
                    assert!((2.0..4.5).contains(&away), "{away}");
                }
                seen += usize::from(looker.seen > 0.1);
            }
            assert!(looks[0] < 1.0 && looks.windows(2).all(|pair| pair[1] - pair[0] > WAITS[0]), "{fps} fps: {looks:?}");
            let part = seen as f64 / (fps * 180) as f64;
            assert!(looks.len() >= 5 && part < 0.18, "{fps} fps: {looks:?}, {part}");
        }
    }

    #[test]
    fn they_turn_back_when_it_is_switched_off() {
        let mut looker = Looker::default();
        (0..90).for_each(|_| looker.step(1.0 / 60.0, [0.0; 2], 0.0, true));
        assert!(looker.seen > 0.8);
        (0..80).for_each(|_| looker.step(1.0 / 60.0, [0.0; 2], 0.0, false));
        assert!(looker.cell.is_none());
    }
}
