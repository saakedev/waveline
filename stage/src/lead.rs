//! A page that leads with the planet says where it is looked at from, which passage of a song it moves to, and what is
//! struck. Only a plan so far: nothing on the site uses it.

use crate::math::V3;
use crate::Frame;
use std::cell::Cell;

/// Kick, snare, hi-hat, bass and tune, as in [`crate::frame::Hits`].
pub const STRUCK: usize = 5;

#[derive(Clone, Copy, Default)]
pub struct Lead {
    /// How far the planet is moved from where it hangs. Nearer is more in the third.
    pub view: V3,
    /// 0 greets, 1 has a beat, 2 builds up, 3 has dropped. How far the build-up is, 0 to 1.
    pub passage: usize,
    pub climb: f64,
    /// What was struck since the last picture, how hard, and which pitch.
    pub struck: [f64; STRUCK],
    pub pitch: f64,
}

thread_local! { static LEAD: Cell<Lead> = const { Cell::new(Lead { view: [0.0; 3], passage: 0, climb: 0.0, struck: [0.0; STRUCK], pitch: 0.5 }) }; }

pub fn lead() -> Lead {
    LEAD.get()
}

pub fn change(how: impl FnOnce(&mut Lead)) {
    let mut lead = LEAD.get();
    how(&mut lead);
    LEAD.set(lead);
}

/// Lays what was struck over whatever it moves to by itself.
#[derive(Default)]
pub struct Struck {
    left: [f64; STRUCK],
    last: Option<f64>,
}

impl Struck {
    pub fn lay(&mut self, frame: &mut Frame, now: f64) {
        let dt = ((now - self.last.replace(now).unwrap_or(now)) / 1000.0).clamp(0.0, 0.1);
        let mut lead = lead();
        for ((left, new), fades) in self.left.iter_mut().zip(&mut lead.struck).zip([5.0, 6.0, 9.0, 3.2, 3.0]) {
            *left = (*left * (-dt * fades).exp()).max(std::mem::take(new));
        }
        LEAD.set(lead);
        let [low, mid, high, bass, tune] = self.left;
        if low + mid + high + bass + tune < 0.02 {
            return;
        }
        let shapes = [(3.0, 4.0, low * 0.8), (38.0, 9.0, mid * 0.6), (57.0, 5.0, high * 0.6), (8.0, 3.0, bass * 0.7), (lead.pitch * 63.0, 1.9, tune * 0.75)];
        for (i, value) in frame.spectrum.iter_mut().enumerate() {
            let more: f64 = shapes.iter().map(|(centre, wide, strong)| strong * (-((i as f64 - centre) / wide).powi(2)).exp()).sum();
            *value = (f64::from(*value) + more).min(1.0) as f32;
        }
        frame.knows_hits = true;
        let hits = &mut frame.hits;
        (hits.low, hits.mid, hits.high, hits.bass) = (hits.low.max(low), hits.mid.max(mid), hits.high.max(high), hits.bass.max(bass));
        if tune > hits.tune {
            (hits.tune, hits.finger) = (tune, Some(lead.pitch));
        }
        frame.kick = frame.kick.max(low);
        frame.bass = (frame.bass + bass * 0.4 + low * 0.25).min(1.0);
        frame.level = (frame.level + 0.2 * low.max(bass).max(mid)).min(1.0);
    }
}
