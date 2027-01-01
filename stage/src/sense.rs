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
            let lift = (0.62 / self.peak).clamp(0.85, 2.1);
            self.story.hear(frame, (frame.level * lift).min(1.0));
            let gain = lift * (0.5 + self.intensity);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A beat with a bass that is gone from 8 to 14 seconds: when the floor goes, and how heavy it is then and later.
    fn slams(fps: f64, intensity: f64) -> Vec<(f64, f64, f64)> {
        let (mut sense, mut frame) = (Sense::new(), Frame::default());
        sense.intensity = intensity;
        let mut all: Vec<(f64, f64, f64)> = vec![];
        for i in 1..(24.0 * fps) as usize {
            let at = i as f64 / fps;
            let there = !(8.0..14.0).contains(&at);
            let kick = if there { (-(at % 0.5) / 0.12).exp() } else { 0.0 };
            (frame.signal, frame.knows_hits, frame.time, frame.dt) = (true, true, at, 1.0 / fps);
            (frame.sub, frame.level, frame.hits.low) = (0.25 * kick, if there { 0.5 + 0.1 * kick } else { 0.3 }, kick);
            (frame.bass, frame.mid, frame.treble, frame.tonal, frame.bpm) = (0.5 * kick, 0.4, 0.4, 0.3, 120.0);
            frame.spectrum = std::array::from_fn(|band| if band < 14 { 0.7 * kick as f32 } else { 0.55 });
            sense.read(&mut frame, 1.0 / fps);
            if frame.slam_age == 0.0 {
                all.push((at, frame.slam, frame.slam));
            } else if let Some(last) = all.last_mut() {
                assert!(frame.slam >= last.2, "it was taken back at {at}");
                last.2 = frame.slam;
            }
        }
        all
    }

    #[test]
    fn the_floor_goes_at_once_when_the_bass_is_back_whatever_the_screen_and_the_strength() {
        for fps in [30.0, 60.0, 144.0] {
            for intensity in [0.0, 0.5, 1.0] {
                let all = slams(fps, intensity);
                let back: Vec<_> = all.iter().filter(|slam| slam.0 > 5.0).collect();
                assert_eq!(back.len(), 1, "{fps} pictures, {intensity}: {all:?}");
                assert!((13.99..14.09).contains(&back[0].0), "{fps} pictures, {intensity}: {all:?}");
                assert!(back[0].2 > 0.6, "{all:?}");
            }
        }
    }

    #[test]
    fn a_voice_alone_is_followed_and_its_breath_is_seen() {
        let (mut sense, mut frame) = (Sense::new(), Frame::default());
        let mut seen = vec![];
        for i in 1..1200 {
            let at = f64::from(i) / 60.0;
            // Two seconds of a line that climbs, then one of rest.
            let (sings, note) = (at % 3.0 < 2.0, 20 + (at % 3.0 * 8.0) as usize);
            (frame.signal, frame.knows_hits, frame.time, frame.tonal) = (true, true, at, 0.9);
            (frame.sub, frame.level, frame.bass, frame.kick, frame.hits) = (0.0, if sings { 0.3 } else { 0.08 }, 0.05, 0.0, Default::default());
            frame.spectrum = std::array::from_fn(|band| if sings && band == note { 0.6 } else { 0.05 });
            sense.read(&mut frame, 1.0 / 60.0);
            seen.push((at, frame.quiet));
        }
        let at = |when: f64| seen.iter().find(|(at, _)| *at >= when).unwrap().1;
        assert!(at(16.0).voice > 0.8 && at(16.0).breath < 0.05);
        assert!(at(17.9).voice < 0.3 && at(17.9).breath > 0.8);
        assert!(at(16.8).line > at(15.5).line + 0.2);
        assert!(seen.iter().all(|(_, quiet)| (0.0..=1.0).contains(&quiet.voice) && (0.0..=1.0).contains(&quiet.breath)));
    }
}
