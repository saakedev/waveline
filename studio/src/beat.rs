//! The tempo of a whole song that can be read to its end, from how well the rises in the low part of the sound repeat
//! after a while, leaning gently towards common tempos so that half and double lose to the likely one. A song that is
//! only heard as it plays has `feel/pulse.rs`.

const SLOWEST: f64 = 60.0;
const FASTEST: f64 = 190.0;
/// Below this the pulse is too weak to call it a tempo.
const SURE: f64 = 0.3;
/// How strong half the period must be, next to the chosen one, to win.
const HALF: f64 = 0.8;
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
}
