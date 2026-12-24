//! A trip: an evening with a beginning, a middle and an end. It starts so gently that nobody can say when it began,
//! goes a long way out, and brings everybody back. Only time with music in it counts.

use crate::director::Pace;
use std::f64::consts::TAU;

/// How long one can be, in minutes.
pub const TRIPS: [u32; 3] = [15, 30, 60];

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Trip {
    minutes: f64,
    seconds: f64,
}

impl Trip {
    pub fn new(minutes: u32) -> Self {
        Self { minutes: f64::from(minutes), seconds: 0.0 }
    }

    fn part(&self) -> f64 {
        (self.seconds / (self.minutes * 60.0)).min(1.0)
    }

    /// Minutes left.
    pub fn left(&self) -> u32 {
        (self.minutes - self.seconds / 60.0).ceil().max(0.0) as u32
    }

    /// How far from solid the picture is.
    pub fn depth(&self) -> f64 {
        let part = self.part();
        let (up, down) = (smooth(0.05, 0.52, part).powf(1.25), 1.0 - smooth(0.74, 0.97, part));
        // The top comes in waves.
        up * down * (1.0 - 0.22 * (0.5 - 0.5 * ((part - 0.52) * TAU * 6.0).cos()) * smooth(0.5, 0.56, part))
    }

    pub fn pace(&self) -> Pace {
        match self.part() {
            part if !(0.22..=0.84).contains(&part) => Pace::Slow,
            part if part > 0.45 && part < 0.74 => Pace::Quick,
            _ => Pace::Steady,
        }
    }

    /// False once it is over.
    pub fn update(&mut self, dt: f64) -> bool {
        self.seconds += dt;
        self.part() < 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_and_back() {
        let mut trip = Trip::new(15);
        assert_eq!((trip.left(), trip.depth(), trip.pace()), (15, 0.0, Pace::Slow));
        let (mut before, mut top) = (0.0, 0.0f64);
        while trip.update(1.0) {
            let now = trip.depth();
            assert!((now - before).abs() < 0.01, "it jumped");
            (before, top) = (now, top.max(now));
        }
        assert!(top > 0.95 && before < 1e-9);
        assert_eq!(trip.left(), 0);
    }
}
