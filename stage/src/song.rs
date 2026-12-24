//! A forty-second song that was never recorded, for judging scenes: sparse opening, groove at 8 s, the floor drops out
//! at 20 s while the top climbs, everything lands at 28 s. The same numbers every time, so two runs can be compared.

use crate::Frame;

const BPM: f64 = 124.0;

fn noise(n: f64) -> f64 {
    let x = (n * 127.1).sin() * 43758.5453;
    x - x.floor()
}

/// The best of it round and round, for a start screen: it climbs, and then everything lands. Thirty-two beats, so the seam is
/// hard to find.
pub fn greeting() -> impl FnMut(&mut Frame, f64) -> bool {
    let mut song = song();
    move |frame, now| song(frame, 24_194.0 + now % 15_484.0)
}

pub fn song() -> impl FnMut(&mut Frame, f64) -> bool {
    let (mut last, mut beats) = (-1.0, 0);
    move |frame, now| {
        let t = now / 1000.0;
        let beat = t * BPM / 60.0;
        let in_beat = beat % 1.0;
        let step = (beat * 4.0).floor();
        let in_step = (beat * 4.0) % 1.0;
        let part = [8.0, 20.0, 28.0].into_iter().filter(|from| t >= *from).count();
        let climb = ((t - 21.0) / 7.0).clamp(0.0, 1.0);
        let kick = [0.0, 1.0, 0.0, 1.0][part] * (-in_beat * 6.0).exp() * if part == 3 { 1.0 } else { 0.8 };
        let snare = if part == 2 {
            climb * (-((beat * (1.0 + (climb * 3.0).floor())) % 1.0) * 5.0).exp() * 0.8
        } else if part > 0 && beat.floor() % 2.0 == 1.0 {
            (-in_beat * 9.0).exp() * 0.8
        } else {
            0.0
        };
        let hat = if part == 0 { 0.25 } else { 0.55 } * (-in_step * 7.0).exp() * (0.6 + 0.4 * noise(step));
        let note = (noise((step / 2.0).floor() + 5.0) * 18.0).floor() + 14.0;
        let half = (beat * 2.0) % 1.0;
        let pluck = (-half * 3.2).exp() * [0.5, 0.75, 0.5, 0.9][part];
        let pad = [0.3, 0.22, 0.34, 0.3][part];
        for i in 0..64 {
            let n = i as f64;
            let at = |centre: f64, wide: f64| (-((n - centre) / wide).powi(2)).exp();
            let low = if part == 1 || part == 3 { 0.42 * at(8.0, 3.0) * (0.5 + 0.5 * (-half * 2.0).exp()) } else { 0.0 };
            let value = kick * at(3.0, 4.0) * 0.95
                + low
                + pluck * (at(note, 1.6) + 0.5 * at(note + 12.0, 1.4)) * 0.8
                + pad * (0.5 + 0.5 * (n * 0.7 + t * 0.6).sin()) * at(26.0, 16.0)
                + snare * at(38.0, 11.0) * 0.7
                + hat * at(56.0, 6.0) * 0.8
                + climb * if part == 2 { 1.0 } else { 0.0 } * at(30.0 + climb * 24.0, 9.0) * 0.7
                + 0.03 * noise(n + (t * 30.0).floor() * 64.0);
            frame.spectrum[i] = value.min(1.0) as f32;
        }
        for i in 0..1024 {
            let x = i as f64 / 1024.0;
            let base = kick * (x * 9.0).sin() * 0.7
                + pluck * (x * (note * 2.4)).sin() * 0.35
                + hat * (noise(i as f64 + step) - 0.5) * 0.4
                + pad * (x * 40.0 + t * 3.0).sin() * 0.25;
            frame.wave[i] = base as f32;
            frame.left[i] = (base + pad * (x * 57.0 + t).sin() * 0.15) as f32;
            frame.right[i] = (base + pad * (x * 49.0 + t).cos() * 0.15) as f32;
        }
        let mean = |from: usize, to: usize| frame.spectrum[from..to].iter().map(|value| f64::from(*value)).sum::<f64>() / (to - from) as f64;
        let (bass, mid, treble) = ((mean(0, 12) * 1.5).min(1.0), (mean(12, 40) * 1.7).min(1.0), (mean(40, 64) * 1.7).min(1.0));
        (frame.bass, frame.mid, frame.treble) = (bass, mid, treble);
        frame.level = (0.3 * bass + 0.4 * mid + 0.3 * treble + 0.12).min(1.0);
        (frame.kick, frame.bpm) = (kick, BPM);
        frame.beat = beat.floor() != last;
        if frame.beat {
            last = beat.floor();
            beats += 1;
        }
        frame.beats = beats;
        t > 0.5
    }
}
