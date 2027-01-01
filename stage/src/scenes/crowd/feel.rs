//! What the room understands of the song: how much it drives, whether it is a tender one, and when to go.

use crate::frame::{ease, Frame};
use crate::math::{glide, mix, smoothstep, toward};

pub struct Feel {
    /// How much the drum drives right now, and how much it does in this song.
    drive: f64,
    song: f64,
    /// Fuller than it was: a chorus, and not the verse before it.
    quick: f64,
    slow: f64,
    low: f64,
    /// Seconds since the floor last went.
    since: f64,
}

impl Feel {
    pub fn new() -> Self {
        Self { drive: 0.0, song: 0.5, quick: 0.0, slow: 0.0, low: 0.0, since: 99.0 }
    }

    /// The floor should go now, and how hard, if it should.
    pub fn step(&mut self, frame: &Frame) -> Option<f64> {
        let dt = frame.dt;
        let strikes = frame.hits.low > self.low + 0.25;
        self.low = frame.hits.low;
        self.drive = (self.drive * (-dt / 2.2).exp() + if strikes { 0.42 } else { 0.0 }).min(1.6);
        let drive = self.drive();
        glide(&mut self.song, drive, dt, 7.0, 30.0);
        let full = frame.spectrum.iter().map(|band| f64::from(*band)).sum::<f64>() / 64.0;
        toward(&mut self.quick, full, ease(dt, 1.6));
        let first = self.slow == 0.0;
        toward(&mut self.slow, full, if first { 1.0 } else { ease(dt, 22.0) });
        self.since += dt;
        let slams = self.slam(frame);
        if slams.is_some() {
            self.since = 0.0;
        }
        slams
    }

    /// The one place that decides it. It goes softer in a song that has no drum, and a light one waits until the last
    /// is over.
    fn slam(&self, frame: &Frame) -> Option<f64> {
        (frame.slam_age == 0.0 && self.since > mix(9.0, 4.0, frame.slam)).then_some(self.force(frame))
    }

    fn force(&self, frame: &Frame) -> f64 {
        frame.slam * (0.5 + 0.5 * smoothstep(0.25, 0.7, self.song))
    }

    /// The bass may still be arriving when the floor goes: for a moment it can turn out to be harder than it began.
    pub fn grows(&self, frame: &Frame) -> Option<f64> {
        (self.since < 0.15).then(|| self.force(frame))
    }

    pub fn drive(&self) -> f64 {
        self.drive.min(1.0)
    }

    /// Nothing but a voice and a few notes: this is when the lights in the hands go up.
    pub fn tender(&self) -> f64 {
        smoothstep(0.5, 0.15, self.drive)
    }

    /// 0 in a thin part, 1 where everybody plays.
    pub fn full(&self) -> f64 {
        smoothstep(-0.03, 0.06, self.quick - self.slow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A song with a low note every so many seconds that is hit this hard at these moments, and when the floor went.
    fn plays(every: f64, hits: &[f64], hard: f64, fps: usize) -> (Feel, Vec<[f64; 2]>) {
        let (mut feel, mut went) = (Feel::new(), vec![]);
        let mut frame = Frame { dt: 1.0 / fps as f64, rest: 0.0, bpm: 120.0, slam: hard, ..Frame::default() };
        for i in 0..fps * 40 {
            let at = i as f64 / fps as f64;
            frame.hits.low = (-(at % every) * 9.0).exp();
            frame.slam_age = if hits.iter().any(|hit| *hit <= at && at < hit + frame.dt) { 0.0 } else { 1.0 };
            if let Some(force) = feel.step(&frame) {
                went.push([at, force]);
            }
        }
        (feel, went)
    }

    #[test]
    fn light_ones_wait_for_each_other_and_a_heavy_one_hardly() {
        for fps in [24, 60, 144] {
            assert_eq!(plays(0.5, &[15.0, 18.0, 21.0, 25.0], 0.3, fps).1.len(), 2);
            assert_eq!(plays(0.5, &[15.0, 20.0, 25.0], 1.0, fps).1.len(), 3);
        }
    }

    #[test]
    fn a_song_without_a_drum_is_tender_and_goes_softly() {
        let (feel, went) = plays(5.0, &[39.0], 0.8, 60);
        assert!(feel.tender() > 0.3 && feel.drive() < 0.5 && went[0][1] < 0.6, "{} {} {went:?}", feel.tender(), feel.drive());
        let (feel, went) = plays(0.5, &[39.0], 0.8, 60);
        assert!(feel.tender() == 0.0 && feel.drive() > 0.9 && went[0][1] > 0.75);
    }
}
