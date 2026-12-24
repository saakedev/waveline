//! The last stage: gentle glue compression, rounded peaks and a limiter that looks ahead. It works through the finished
//! mix in order and never looks further than three milliseconds, so what is ready can be heard while the rest is made.

const LOOK: f64 = 0.003;
const BLOCK: usize = 32;
const THRESHOLD: f64 = 0.16;
const RATIO: f64 = 1.6;
const CEILING: f64 = 0.82;

pub struct Master {
    gain: f64,
    look: usize,
    // Second-order high-pass at 24 Hz: takes away any offset, and rumble no speaker plays.
    b: f64,
    a1: f64,
    a2: f64,
    memory: [[f64; 4]; 2],
    listen: f64,
    squeeze: f64,
    relax: f64,
    recover: f64,
    settle: f64,
    power: f64,
    glue: f64,
    prepared: usize,
    written: usize,
    held: f64,
    hold: usize,
    limit: f64,
}

/// Straight up to 0.6, then bends towards 1.
fn round(x: f64) -> f64 {
    let size = x.abs();
    if size <= 0.6 {
        x
    } else {
        x.signum() * (0.6 + 0.4 * ((size - 0.6) / 0.4).tanh())
    }
}

/// The loudest point near a sample, counting the curve between it and the next one, which is what a speaker plays.
fn peak(data: &[f32], i: usize) -> f64 {
    let at = |i: usize| f64::from(data[i]);
    if at(i).abs() < CEILING / 2.0 && at(i + 1).abs() < CEILING / 2.0 {
        return 0.0;
    }
    let between = 0.63 * (at(i) + at(i + 1)) - 0.187 * (at(i - 1) + at(i + 2)) + 0.078 * (at(i - 2) + at(i + 3)) - 0.026 * (at(i - 3) + at(i + 4));
    at(i).abs().max(between.abs() * 1.04)
}

impl Master {
    pub fn new(rate: f64, gain: f64) -> Self {
        let look = (LOOK * rate).round();
        let w = std::f64::consts::TAU * 24.0 / rate;
        let alpha = w.sin() / std::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        let block = BLOCK as f64;
        let ease = |seconds: f64| 1.0 - (-block / (seconds * rate)).exp();
        Self {
            gain,
            look: look as usize,
            b: (1.0 + w.cos()) / 2.0 / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            memory: [[0.0; 4]; 2],
            listen: ease(0.03),
            squeeze: ease(0.025),
            relax: ease(0.18),
            recover: 1.0 - (-1.0 / (0.09 * rate)).exp(),
            settle: 1.0 - (-6.0 / look).exp(),
            power: 0.0,
            glue: 1.0,
            prepared: 0,
            written: 0,
            held: 1.0,
            hold: 0,
            limit: 1.0,
        }
    }

    fn highpass(&mut self, side: usize, data: &mut [f32]) {
        let [mut x1, mut x2, mut y1, mut y2] = self.memory[side];
        for value in data {
            let x = f64::from(*value);
            let y = self.b * (x - 2.0 * x1 + x2) - self.a1 * y1 - self.a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            *value = y as f32;
        }
        self.memory[side] = [x1, x2, y1, y2];
    }

    fn prepare(&mut self, left: &mut [f32], right: &mut [f32], to: usize) {
        self.highpass(0, &mut left[self.prepared..to]);
        self.highpass(1, &mut right[self.prepared..to]);
        for from in (self.prepared..to).step_by(BLOCK) {
            let end = to.min(from + BLOCK);
            let count = (end - from) as f64;
            let sum: f64 = left[from..end].iter().chain(&right[from..end]).map(|value| f64::from(*value).powi(2)).sum();
            self.power += (sum * self.gain * self.gain / (2.0 * count) - self.power) * self.listen;
            let loud = self.power.sqrt();
            let target = if loud > THRESHOLD { (loud / THRESHOLD).powf(1.0 / RATIO - 1.0) } else { 1.0 };
            let next = self.glue + (target - self.glue) * if target < self.glue { self.squeeze } else { self.relax };
            let step = (next - self.glue) / count;
            for i in from..end {
                self.glue += step;
                left[i] = round(f64::from(left[i]) * self.gain * self.glue) as f32;
                right[i] = round(f64::from(right[i]) * self.gain * self.glue) as f32;
            }
            self.glue = next;
        }
        self.prepared = to;
    }

    /// Finishes everything before `until`, in place. The outcome is the same however a track is split. Says how many
    /// samples are ready to be heard.
    pub fn run(&mut self, left: &mut [f32], right: &mut [f32], until: usize, last: bool) -> usize {
        let ready = if last { until } else { until / BLOCK * BLOCK };
        if ready > self.prepared {
            self.prepare(left, right, ready);
        }
        let end = if last { until } else { self.written.max(ready.saturating_sub(self.look + 4)) };
        for i in self.written..end {
            let ahead = i + self.look;
            let need = if ahead + 4 < left.len() { CEILING / CEILING.max(peak(left, ahead)).max(peak(right, ahead)) } else { 1.0 };
            if need <= self.held {
                self.held = need;
                self.hold = self.look;
            } else if self.hold > 0 {
                self.hold -= 1;
            } else {
                self.held = need.min(self.held + (1.0 - self.held) * self.recover);
            }
            self.limit += (self.held - self.limit) * self.settle;
            left[i] = (f64::from(left[i]) * self.limit).clamp(-CEILING, CEILING) as f32;
            right[i] = (f64::from(right[i]) * self.limit).clamp(-CEILING, CEILING) as f32;
        }
        self.written = end;
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loud(count: usize) -> Vec<f32> {
        (0..count).map(|i| ((i as f64 * 0.05).sin() * if i % 9000 < 3000 { 1.6 } else { 0.1 }) as f32).collect()
    }

    #[test]
    fn stays_under_the_ceiling_and_does_not_care_about_the_pieces() {
        let (mut whole, mut other) = (loud(40_000), loud(40_000));
        assert_eq!(Master::new(48_000.0, 1.0).run(&mut whole, &mut other, 40_000, true), 40_000);
        assert!(whole.iter().all(|value| f64::from(value.abs()) <= CEILING + 1e-6));

        let (mut pieces, mut other) = (loud(40_000), loud(40_000));
        let mut master = Master::new(48_000.0, 1.0);
        for until in [5000, 17_777, 30_001] {
            master.run(&mut pieces, &mut other, until, false);
        }
        master.run(&mut pieces, &mut other, 40_000, true);
        assert_eq!(whole, pieces);
    }
}
