//! When what hides in a scene may be seen. Something that is always there is only decoration, so it stays away while the
//! song dances. It comes close when the song holds its breath, lunges on a drop, and otherwise looks in for a moment
//! every now and then. Whoever has just turned the dark side on sees it at once.

use crate::frame::Frame;
use crate::math::{glide, smoothstep};

/// Seconds between two looks, and how long one takes.
const AWAY: f64 = 21.0;
const LOOK: f64 = 2.4;

#[derive(Default)]
pub struct Haunt {
    /// How much of it is there, 0 to 1.
    pub here: f64,
    look: f64,
    away: f64,
    was: bool,
}

impl Haunt {
    pub fn step(&mut self, frame: &Frame, spooky: bool) -> f64 {
        let dt = frame.dt;
        if spooky && !self.was {
            self.look = LOOK + 0.6;
        }
        self.was = spooky;
        self.look -= dt;
        self.away = if self.here > 0.3 { 0.0 } else { self.away + dt };
        // It comes on a beat, or it would only seem late.
        if self.away > AWAY && frame.beat {
            (self.look, self.away) = (LOOK, 0.0);
        }
        let holds = smoothstep(0.25, 0.65, frame.tension).max(smoothstep(0.15, 0.6, frame.owed));
        let falls = smoothstep(0.35, 0.75, frame.drop) * (0.5 + 0.5 * frame.heavy);
        let looks = if self.look > 0.0 { 0.75 } else { 0.0 };
        let aim = if spooky { holds.max(falls).max(looks) } else { 0.0 };
        glide(&mut self.here, aim, dt, 0.22, 0.75);
        self.here
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_seen_at_once_then_rarely_and_always_before_a_drop() {
        for fps in [24, 60, 144] {
            let mut haunt = Haunt::default();
            let mut frame = Frame { dt: 1.0 / fps as f64, signal: true, energy: 0.6, ..Frame::default() };
            let (mut seen, mut first) = (0, 0.0);
            for i in 0..60 * fps {
                frame.beat = i % (fps / 2) == 0;
                let here = haunt.step(&frame, true);
                if i == fps / 2 {
                    first = here;
                }
                seen += usize::from(here > 0.1);
            }
            let part = seen as f64 / (60 * fps) as f64;
            assert!(first > 0.6 && (0.08..0.30).contains(&part), "{fps} fps: {first} {part}");
            frame.owed = 0.8;
            (0..fps).for_each(|_| _ = haunt.step(&frame, true));
            assert!(haunt.here > 0.9);
            (0..4 * fps).for_each(|_| _ = haunt.step(&frame, false));
            assert!(haunt.here < 0.01);
        }
    }
}
