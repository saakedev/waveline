//! What a moment of music means to the scenes: what stands out, how strong it is, and where the song is in its story.
//! Nothing is drawn here, so a test can read exactly what a scene would.

use crate::ear::Ear;
use crate::frame::{ease, Frame};
use crate::story::Story;

pub struct Sense {
    pub intensity: f64,
    ear: Ear,
    story: Story,
    peak: f64,
    cue: f64,
}

impl Sense {
    pub fn new() -> Self {
        Self { intensity: 0.5, ear: Ear::new(), story: Story::new(), peak: 0.4, cue: 0.0 }
    }

    /// Begins at a later part of the song, to try what only comes there.
    pub fn begin(&mut self, chapters: i64) {
        self.story.begin(chapters);
    }

    /// Fills in the rest of a frame, once it is known what is heard and whether anything is.
    pub fn read(&mut self, frame: &mut Frame, dt: f64) {
        if frame.signal {
            // Quiet recordings are lifted and loud ones settle, so every song fills the stage.
            self.peak = frame.level.max(self.peak * (-dt / 9.0).exp()).max(0.12);
            let gain = (0.62 / self.peak).clamp(0.85, 2.1) * (0.5 + self.intensity);
            for value in &mut frame.spectrum {
                *value = (f64::from(*value) * (0.62 + self.intensity * 0.76)).min(1.0) as f32;
            }
            for value in [&mut frame.bass, &mut frame.mid, &mut frame.treble, &mut frame.level] {
                *value = (*value * gain).min(1.0);
            }
            frame.kick = (frame.kick * (0.5 + self.intensity)).min(1.0);
            frame.energy = (frame.bass * 0.55 + frame.level * 0.3 + frame.kick * 0.35).clamp(0.0, 1.0);
            self.ear.update(frame, dt);
            self.story.update(frame, dt);
            if frame.beat && frame.beats % 4 == 0 {
                self.cue += 1.0;
            }
        } else {
            frame.idle(frame.time);
            self.ear.reset();
            self.story.rest(frame, dt);
        }
        let (mut sum, mut weighed) = (0.0, 0.0);
        for i in 0..64 {
            let value = f64::from(frame.lift[i]).powi(2) + f64::from(frame.spectrum[i]).powi(3) * 0.2;
            sum += value;
            weighed += value * i as f64 / 63.0;
        }
        frame.rest += (if frame.signal { 0.0 } else { 1.0 } - frame.rest) * ease(dt, 0.7);
        frame.centre += (if sum > 0.001 { weighed / sum } else { 0.35 } - frame.centre) * ease(dt, 0.25);
        frame.cue += (self.cue - frame.cue) * ease(dt, 0.35);
        if !frame.signal {
            frame.cue += dt * 0.12;
            self.cue = frame.cue;
        }
    }
}
