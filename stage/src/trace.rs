//! The sound's own shape, made fit to be drawn as a line. The last few milliseconds begin somewhere else in the wave with
//! every picture, so a steady note drawn as it comes flickers like noise. This looks for the place where the new piece
//! fits what is on the screen, the way an oscilloscope waits for its trigger: a note stands still, and only what changes
//! in the sound moves.

use crate::frame::{ease, Frame};
use crate::math::{glide, toward};

/// Points along the line. The shaders that draw it know the number too.
pub const POINTS: usize = 64;
/// Samples for one point, which are averaged: a line has no room for a hiss.
const STRIDE: usize = 10;
/// How many samples it may be moved.
const ROOM: usize = 1024 - POINTS * STRIDE;

pub struct Trace {
    /// Left and right, -1 to 1.
    pub line: [[f64; 2]; POINTS],
    loudest: f64,
}

impl Default for Trace {
    fn default() -> Self {
        Self { line: [[0.0; 2]; POINTS], loudest: 0.1 }
    }
}

impl Trace {
    pub fn read(&mut self, frame: &Frame) {
        let dt = frame.dt.clamp(0.0, 0.1);
        let mut sums = [[0.0f64; 2]; 1025];
        for i in 0..1024 {
            sums[i + 1] = [sums[i][0] + f64::from(frame.left[i]), sums[i][1] + f64::from(frame.right[i])];
        }
        let piece = |from: usize| -> [[f64; 2]; POINTS] {
            let mut line: [[f64; 2]; POINTS] = std::array::from_fn(|n| {
                let at = from + n * STRIDE;
                [0, 1].map(|side| (sums[at + STRIDE][side] - sums[at][side]) / STRIDE as f64)
            });
            for side in [0, 1] {
                let middle = line.iter().map(|point| point[side]).sum::<f64>() / POINTS as f64;
                line.iter_mut().for_each(|point| point[side] -= middle);
            }
            line
        };
        let fits = |from: usize| {
            let (mut both, mut own) = (0.0, 1e-6);
            for (new, old) in piece(from).iter().zip(&self.line) {
                // Each side with itself: added up, two that go against each other would be nothing to look for.
                both += new[0] * old[0] + new[1] * old[1];
                own += new[0] * new[0] + new[1] * new[1];
            }
            both / own.sqrt()
        };
        let best = |places: &mut dyn Iterator<Item = usize>| places.map(|from| (from, fits(from))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |best| best.0);
        let near = best(&mut (0..=ROOM).step_by(8));
        let new = piece(best(&mut (near.saturating_sub(7)..=(near + 7).min(ROOM))));
        // Quiet songs draw a line as well, but silence stays flat.
        let peak = new.iter().flatten().fold(0.0f64, |most, value| most.max(value.abs()));
        glide(&mut self.loudest, peak.max(0.08), dt, 0.03, 2.0);
        let gain = if frame.signal { 0.8 / self.loudest } else { 0.0 };
        for (old, new) in self.line.iter_mut().zip(new) {
            for side in [0, 1] {
                toward(&mut old[side], (new[side] * gain).clamp(-1.0, 1.0), ease(dt, 0.05));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_note_stands_still_and_silence_is_flat() {
        // As a mix usually has it, and with the two sides against each other.
        for (fps, right) in [24, 60, 144].into_iter().flat_map(|fps| [(fps, 0.8), (fps, -1.0)]) {
            let mut trace = Trace::default();
            let mut frame = Frame { signal: true, dt: 1.0 / fps as f64, ..Frame::default() };
            let (mut moved, mut raw, mut was) = (0.0f64, 0.0f64, (trace.line, [0.0f32; 1024]));
            for picture in 0..3 * fps {
                let end = picture as f64 / fps as f64;
                for i in 0..1024 {
                    let t = end + i as f64 / 48_000.0;
                    let tone = |hertz: f64| (t * hertz * std::f64::consts::TAU).sin();
                    frame.left[i] = (0.3 * tone(220.0) + 0.15 * tone(440.0)) as f32;
                    frame.right[i] = frame.left[i] * right;
                }
                trace.read(&frame);
                if picture > fps {
                    moved = trace.line.iter().zip(&was.0).fold(moved, |most, (a, b)| most.max((a[0] - b[0]).abs()));
                    raw = frame.left.iter().zip(&was.1).fold(raw, |most, (a, b)| most.max(f64::from((a - b).abs()) * 2.0));
                }
                was = (trace.line, frame.left);
            }
            let high = trace.line.iter().fold(0.0f64, |most, point| most.max(point[0]));
            assert!(high > 0.5 && moved < 0.12 && raw > 0.5, "{fps} fps, {right}: {high} {moved} {raw}");
            // How wide it is stays as it was: the other side is this much of the first one, and no other.
            assert!(trace.line.iter().all(|[a, b]| (b - a * f64::from(right)).abs() < 0.02), "{fps} fps, {right}");
            frame.signal = false;
            (0..2 * fps).for_each(|_| trace.read(&frame));
            assert!(trace.line.iter().flatten().all(|value| value.abs() < 0.01));
        }
    }
}
