//! Decides how sharp the stage is drawn: one step down when pictures take too long, back up when they don't. A computer
//! that saves power shows thirty pictures a second however little there is to draw, and a softer picture doesn't change
//! that. So a step that brought nothing is taken back, and that pace is normal.

/// The sides of the picture, next to those of the window.
pub const STEPS: [f64; 5] = [1.0, 0.82, 0.66, 0.5, 0.38];
/// The most dots a picture has, however large the window is.
const MOST: f64 = 2560.0 * 1440.0;
/// A picture that took longer than this is a late one, in milliseconds.
const LONG: f64 = 24.0;

pub struct Pace {
    step: usize,
    slow: f64,
    average: f64,
    frames: u32,
    changed: f64,
    raised: f64,
    /// How long it waits before it tries to be sharper. A try that fails makes the next one wait longer, but it never
    /// gives up: one busy minute must not leave the picture soft for the rest of the evening.
    patience: f64,
    /// What the pictures took before the last step down, and the pace that turned out to be a limit.
    before: f64,
    limit: f64,
}

impl Default for Pace {
    fn default() -> Self {
        let never = f64::NEG_INFINITY;
        Self { step: 0, slow: 0.0, average: 0.0, frames: 0, changed: never, raised: never, patience: 12_000.0, before: 0.0, limit: 0.0 }
    }
}

impl Pace {
    /// How large the picture is made for a place of this size.
    pub fn size(&self, [width, height]: [f64; 2]) -> [f64; 2] {
        let scale = (MOST / (width * height).max(1.0)).sqrt().min(1.0) * STEPS[self.step];
        [width, height].map(|side| (side * scale).round().max(2.0))
    }

    fn failed(&mut self) {
        self.patience = (self.patience * 2.0).clamp(60_000.0, 480_000.0);
    }

    fn change(&mut self, sharper: bool, now: f64) -> bool {
        self.step = if sharper { self.step - 1 } else { self.step + 1 };
        (self.slow, self.frames, self.changed) = (0.0, 0, now);
        if sharper {
            self.raised = now;
        }
        true
    }

    /// Takes the time of a picture and how long it took, in milliseconds. Says whether the size changed.
    pub fn push(&mut self, now: f64, took: f64) -> bool {
        if took > 400.0 {
            return false;
        }
        self.frames += 1;
        self.average = if self.frames > 1 { self.average * 0.95 + took * 0.05 } else { took };
        self.slow = self.slow * 0.95 + if took > LONG.max(self.limit * 1.3) { 0.05 } else { 0.0 };
        // Quicker than what was taken for the limit, so there is none any more: the computer is plugged in again.
        if self.frames > 120 && self.average < self.limit * 0.75 {
            self.limit = 0.0;
        }
        if self.before > 0.0 {
            // Give the last step a moment to show what it brought.
            if self.frames < 40 {
                return false;
            }
            let was = std::mem::take(&mut self.before);
            if self.average >= was * 0.88 && self.average < 45.0 {
                self.limit = was;
                self.failed();
                return self.change(true, now);
            }
        }
        if self.slow > 0.6 && self.step < STEPS.len() - 1 {
            // Back down so soon after going up: stay there for a good while.
            if now - self.raised < 6000.0 {
                self.failed();
            }
            self.before = self.average;
            return self.change(false, now);
        }
        if self.slow < 0.02 && self.step > 0 && now - self.changed > self.patience {
            return self.change(true, now);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long a picture takes at each step.
    fn run(pace: &mut Pace, from: &mut f64, seconds: f64, takes: impl Fn(usize) -> f64) {
        let until = *from + seconds * 1000.0;
        while *from < until {
            let took = takes(pace.step);
            *from += took;
            pace.push(*from, took);
        }
    }

    #[test]
    fn a_weak_computer_gets_a_softer_picture() {
        let (mut pace, mut now) = (Pace::default(), 0.0);
        run(&mut pace, &mut now, 30.0, |step| (60.0 * STEPS[step].powi(2)).max(16.7));
        assert!(pace.step >= 2, "{}", pace.step);
        let [width, _] = pace.size([1920.0, 1080.0]);
        assert!(width < 1300.0);
    }

    #[test]
    fn a_computer_that_saves_power_keeps_its_sharpness() {
        let (mut pace, mut now) = (Pace::default(), 0.0);
        run(&mut pace, &mut now, 60.0, |_| 33.3);
        assert_eq!(pace.step, 0);
    }

    #[test]
    fn it_gets_sharp_again() {
        let (mut pace, mut now) = (Pace::default(), 0.0);
        run(&mut pace, &mut now, 10.0, |step| (60.0 * STEPS[step].powi(2)).max(16.7));
        assert!(pace.step > 0);
        run(&mut pace, &mut now, 600.0, |_| 16.7);
        assert_eq!(pace.step, 0);
    }

    #[test]
    fn a_while_of_saving_power_does_not_make_slow_pictures_normal() {
        let (mut pace, mut now) = (Pace::default(), 0.0);
        // Quick, then thirty a second however soft the picture is, as on a battery or while the wallpaper rests.
        run(&mut pace, &mut now, 60.0, |_| 16.7);
        run(&mut pace, &mut now, 60.0, |_| 33.3);
        assert_eq!(pace.step, 0);
        run(&mut pace, &mut now, 60.0, |_| 16.7);
        // Now there is more to draw than this computer can, and a softer picture helps.
        run(&mut pace, &mut now, 60.0, |step| (32.0 * STEPS[step].powi(2)).max(16.7));
        assert!(pace.step > 0);
    }

    #[test]
    fn a_huge_window_does_not_mean_a_huge_picture() {
        let [width, height] = Pace::default().size([5120.0, 2880.0]);
        assert_eq!((width, height), (2560.0, 1440.0));
    }
}
