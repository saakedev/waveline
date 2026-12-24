//! Finds beats and tempo. Beats come from rises in the low part of the sound, kick and bass. Tempo comes from how well
//! those rises repeat after a while, leaning gently towards common tempos so that half and double lose to the likely one.

use std::collections::VecDeque;

const SLOWEST: f64 = 60.0;
const FASTEST: f64 = 190.0;
/// Below this the pulse is too weak to call it a tempo.
const SURE: f64 = 0.3;
/// How strong half the period must be, next to the chosen one, to win.
const HALF: f64 = 0.8;
const LOW: f64 = 30.0;
const HIGH: f64 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    pub bpm: f64,
    pub confidence: f64,
}

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = values.len() as f64;
    values.sum::<f64>() / count
}

/// The tempo of a line that jumps up on every beat, `rate` numbers a second. Nothing when there is no steady pulse.
pub fn estimate(line: &[f64], rate: f64) -> Option<Tempo> {
    let n = line.len();
    let shortest = ((rate * 60.0 / FASTEST).floor() as usize).max(1);
    let longest = (rate * 60.0 / SLOWEST).ceil() as usize;
    if (n as f64) < (rate * 4.0).max(longest as f64 * 3.0) {
        return None;
    }
    // A steady tone or near silence has no beats worth measuring.
    if line.iter().copied().fold(0.0, f64::max) < 0.1 {
        return None;
    }
    let mut x: Vec<f64> = (0..n).map(|i| 0.25 * line[i.saturating_sub(1)] + 0.5 * line[i] + 0.25 * line[(i + 1).min(n - 1)]).collect();
    let middle = mean(x.iter().copied());
    x.iter_mut().for_each(|value| *value -= middle);
    let energy: f64 = x.iter().map(|value| value * value).sum();
    if energy <= 1e-12 {
        return None;
    }
    let mut alike = vec![0.0; longest + 2];
    for (lag, value) in alike.iter_mut().enumerate().skip((shortest - 1).max(1)) {
        let sum: f64 = x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum();
        // So that no lag at all would be 1.
        *value = (sum / (n - lag) as f64) / (energy / n as f64);
    }
    let peak = |lag: usize| alike[lag] >= alike[lag - 1] && alike[lag] >= alike[lag + 1];
    let mut best: Option<(usize, f64)> = None;
    for lag in (shortest..=longest).filter(|lag| peak(*lag)) {
        let octaves = (60.0 * rate / lag as f64 / 120.0).log2();
        let score = alike[lag] * (-0.5 * (octaves / 1.1).powi(2)).exp();
        if best.is_none_or(|(_, so_far)| score > so_far) {
            best = Some((lag, score));
        }
    }
    let (mut best, _) = best?;
    // A steady beat is just as alike after twice its period, and nothing so far can tell 87 from 174. When half the period
    // is nearly as strong the pulse really is there, so the faster one is right.
    let mut half: Option<usize> = None;
    for lag in shortest.max((best / 2).saturating_sub(1))..=longest.min(best.div_ceil(2) + 1) {
        if peak(lag) && half.is_none_or(|half| alike[lag] > alike[half]) {
            half = Some(lag);
        }
    }
    if let Some(half) = half.filter(|half| alike[*half] >= HALF * alike[best]) {
        best = half;
    }
    // A real pulse swings between strong peaks and nothing; ripple and drift stay flat.
    let mut usual = alike[shortest..=longest].to_vec();
    usual.sort_by(f64::total_cmp);
    let confidence = (alike[best] - usual[usual.len() / 2]).min(1.0);
    if confidence.is_nan() || confidence < SURE {
        return None;
    }
    // Between two lags, from the slope at both sides.
    let (left, right) = (alike[best - 1], alike[best + 1]);
    let bend = left - 2.0 * alike[best] + right;
    let shift = if bend < 0.0 { (0.5 * (left - right) / bend).clamp(-0.5, 0.5) } else { 0.0 };
    let bpm = 60.0 * rate / (best as f64 + shift);
    Some(Tempo { bpm: (bpm * 10.0).round() / 10.0, confidence: (confidence * 100.0).round() / 100.0 })
}

/// The tempo of a whole song, from both sides of it mixed into one.
pub fn of_song(pcm: &[f32], rate: f64) -> Option<Tempo> {
    let hop = (rate / 100.0).round().max(1.0) as usize;
    let low = 1.0 - (-std::f64::consts::TAU * HIGH / rate).exp();
    // Smooth enough to drop the ripple of a steady low note, fast enough to keep a kick inside one or two steps.
    let follow = 1.0 - (-std::f64::consts::TAU * 15.0 / rate).exp();
    let (mut a, mut b, mut c, mut d, mut before) = (0.0, 0.0, 0.0, 0.0, None);
    let line: Vec<f64> = pcm
        .chunks_exact(hop)
        .map(|step| {
            for sample in step {
                a += low * (f64::from(*sample) - a);
                b += low * (a - b);
                c += follow * (b * b - c);
                d += follow * (c - d);
            }
            let loud = (1e4 * d).ln_1p();
            (loud - before.replace(loud).unwrap_or(loud)).max(0.0)
        })
        .collect();
    if line.len() < 2 {
        return None;
    }
    estimate(&line, rate / hop as f64)
}

/// How much the low part of the sound rose since the last look.
#[derive(Default)]
pub struct Rise(Option<Vec<f64>>);

impl Rise {
    pub fn look(&mut self, decibels: &[f32], hertz_a_bin: f64) -> f64 {
        let first = ((LOW / hertz_a_bin).floor() as usize).max(1);
        let last = ((HIGH / hertz_a_bin).round() as usize).min(decibels.len() - 1).max(first);
        let now: Vec<f64> =
            decibels[first..=last].iter().map(|db| if db.is_finite() { (1000.0 * 10f64.powf(f64::from(*db) / 20.0)).ln_1p() } else { 0.0 }).collect();
        let rise = match &self.0 {
            Some(before) if before.len() == now.len() => now.iter().zip(before).map(|(now, before)| (now - before).max(0.0)).sum(),
            _ => 0.0,
        };
        self.0 = Some(now);
        rise
    }

    pub fn forget(&mut self) {
        self.0 = None;
    }
}

/// Follows a song as it plays: one rise and one time in seconds per picture, and it says when there is a beat.
pub struct Tracker {
    line: VecDeque<f64>,
    recent: VecDeque<f64>,
    slot: Option<(i64, f64)>,
    last: f64,
    last_beat: f64,
    last_look: f64,
    looks: VecDeque<Option<Tempo>>,
    now: Option<Tempo>,
}

impl Default for Tracker {
    fn default() -> Self {
        let never = f64::NEG_INFINITY;
        Self { line: VecDeque::new(), recent: VecDeque::new(), slot: None, last: never, last_beat: never, last_look: never, looks: VecDeque::new(), now: None }
    }
}

impl Tracker {
    /// Numbers a second, and how many are kept.
    const RATE: f64 = 50.0;
    const KEPT: usize = 400;
    /// Two beats are at least this far apart.
    const GAP: f64 = 0.25;

    fn keep(&mut self, value: f64) {
        if self.line.len() == Self::KEPT {
            self.line.pop_front();
        }
        self.line.push_back(value);
    }

    pub fn push(&mut self, rise: f64, time: f64) -> bool {
        let value = if rise.is_finite() { rise.max(0.0) } else { 0.0 };
        // A clock that stood still or a long stall breaks the grid: start over.
        if time < self.last || time - self.last > 1.0 {
            *self = Self::default();
        }
        self.last = time;
        let index = (time * Self::RATE).floor() as i64;
        self.slot = Some(match self.slot {
            Some((slot, held)) if slot == index => (slot, held.max(value)),
            Some((slot, held)) => {
                self.keep(held);
                (slot + 1..index).for_each(|_| self.keep(0.0));
                (index, value)
            }
            None => (index, value),
        });
        self.recent.push_back(value);
        if self.recent.len() > 90 {
            self.recent.pop_front();
        }
        let middle = mean(self.recent.iter().copied());
        let spread = mean(self.recent.iter().map(|value| (value - middle).powi(2))).sqrt();
        let enough = (middle + 2.0 * spread).max(middle * 2.2).max(0.05);
        let beat = self.recent.len() > 10 && value > enough && time - self.last_beat >= Self::GAP;
        if beat {
            self.last_beat = time;
        }
        beat
    }

    /// The tempo, once most of the last looks agree on it.
    pub fn tempo(&mut self, time: f64) -> Option<Tempo> {
        if time - self.last_look < 0.5 {
            return self.now;
        }
        self.last_look = time;
        let look = if self.line.len() as f64 >= Self::RATE * 4.0 { estimate(self.line.make_contiguous(), Self::RATE) } else { None };
        self.looks.push_back(look);
        if self.looks.len() > 5 {
            self.looks.pop_front();
        }
        let mut found: Vec<f64> = self.looks.iter().flatten().map(|look| look.bpm).collect();
        found.sort_by(f64::total_cmp);
        self.now = found.get(found.len() / 2).filter(|_| found.len() >= 3).and_then(|middle| {
            let agree = found.iter().filter(|bpm| (*bpm - middle).abs() <= middle * 0.04).count();
            (agree >= 3).then(|| Tempo { bpm: middle.round(), confidence: look.map_or(0.0, |look| look.confidence) })
        });
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kick on every beat, over a soft bass note.
    fn song(bpm: f64, seconds: f64, rate: f64) -> Vec<f32> {
        (0..(seconds * rate) as usize)
            .map(|i| {
                let t = i as f64 / rate;
                let since = t % (60.0 / bpm);
                ((since * 60.0 * std::f64::consts::TAU).sin() * (-since * 18.0).exp() * 0.8 + (t * 82.0 * std::f64::consts::TAU).sin() * 0.05) as f32
            })
            .collect()
    }

    #[test]
    fn the_tempo_of_a_song() {
        for bpm in [72.0, 96.0, 124.0, 140.0, 174.0] {
            let pcm = song(bpm, 20.0, 11_025.0);
            let found = of_song(&pcm, 11_025.0).expect("a tempo");
            assert!((found.bpm - bpm).abs() < 0.6, "{bpm} was heard as {}", found.bpm);
        }
    }

    #[test]
    fn no_tempo_where_there_is_none() {
        let hum: Vec<f32> = (0..220_500).map(|i| (f64::from(i) / 11_025.0 * 440.0).sin() as f32 * 0.4).collect();
        assert_eq!(of_song(&hum, 11_025.0), None);
        assert_eq!(of_song(&vec![0.0; 220_500], 11_025.0), None);
        assert_eq!(of_song(&[], 11_025.0), None);
    }

    #[test]
    fn follows_a_song_as_it_plays() {
        let mut tracker = Tracker::default();
        let mut beats = 0;
        for i in 0..60 * 12 {
            let t = f64::from(i) / 60.0;
            let since = t % 0.5;
            beats += i32::from(tracker.push(if since < 1.0 / 60.0 { 3.0 } else { 0.05 }, t));
            tracker.tempo(t);
        }
        assert!((22..=24).contains(&beats), "{beats} beats");
        assert_eq!(tracker.tempo(12.6).map(|tempo| tempo.bpm), Some(120.0));
        // It begins again after a stall.
        tracker.push(0.0, 20.0);
        assert_eq!(tracker.tempo(20.0), None);
    }
}
