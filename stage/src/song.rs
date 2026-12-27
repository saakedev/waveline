//! A forty-second song that was never recorded, for judging scenes: sparse opening, groove at 8 s, the floor drops out
//! at 20 s while the top climbs, everything lands at 28 s. The same numbers every time, so two runs can be compared.

use crate::frame::Hits;
use crate::Frame;

const BPM: f64 = 124.0;

fn noise(n: f64) -> f64 {
    let x = (n * 127.1).sin() * 43758.5453;
    x - x.floor()
}

/// What a start screen moves to while nobody hears anything: two swells that wander over a round planet, a wave now and
/// then, and a soft heartbeat. Without a sound to go with it, a real song only looks nervous.
pub fn greeting() -> impl FnMut(&mut Frame, f64) -> bool {
    const BEAT: f64 = 1.6;
    let mut last = -1.0;
    move |frame, now| {
        let t = now / 1000.0;
        let sway = |every: f64, from: f64| 0.5 + 0.5 * (t * std::f64::consts::TAU / every + from).sin();
        // Up in a fifth of a second and gone in one, so that nothing jumps.
        let pulse = |ago: f64| (ago / 0.2).min(1.0).powi(2) * (-(ago - 0.2).max(0.0) * 3.2).exp();
        let heart = pulse(t % BEAT) * (0.7 + 0.3 * sway(13.0, 0.0));
        // They stay low and round its middle: nearer the ends they would make a hat of it, and it has rings of its own.
        let swells = [
            (32.0 + 9.0 * (2.0 * sway(29.0, 0.0) - 1.0), 6.0, 0.20 + 0.14 * sway(7.3, 1.0)),
            (32.0 - 10.0 * (2.0 * sway(37.0, 0.9) - 1.0), 5.0, 0.13 + 0.14 * sway(11.0, 0.0)),
            (32.0, 24.0, 0.10 * sway(9.0, 0.0)),
        ];
        for i in 0..64 {
            let n = i as f64;
            let at = |centre: f64, wide: f64| (-((n - centre) / wide).powi(2)).exp();
            let value = 0.16 + swells.iter().map(|(centre, wide, strong)| strong * at(*centre, *wide)).sum::<f64>() + heart * 0.05 * at(3.0, 6.0);
            frame.spectrum[i] = value.min(1.0) as f32;
        }
        for i in 0..1024 {
            let x = i as f64 / 1024.0;
            let base = 0.22 * (x * 12.0 + t).sin() * sway(7.3, 1.0) + 0.1 * (x * 31.0 - t * 1.7).sin() * sway(5.9, 0.0);
            frame.wave[i] = base as f32;
            frame.left[i] = (base + 0.05 * (x * 21.0 + t).sin()) as f32;
            frame.right[i] = (base + 0.05 * (x * 21.0 + t).cos()) as f32;
        }
        let mean = |from: usize, to: usize| frame.spectrum[from..to].iter().map(|value| f64::from(*value)).sum::<f64>() / (to - from) as f64;
        (frame.bass, frame.mid, frame.treble) = (mean(0, 12), mean(12, 40), mean(40, 64));
        frame.level = 0.3 * frame.bass + 0.4 * frame.mid + 0.3 * frame.treble + 0.12;
        (frame.kick, frame.bpm) = (heart * 0.16, 60.0 / BEAT);
        frame.guess((t / BEAT) % 1.0);
        // Every third heartbeat something falls into its sea.
        (frame.knows_hits, frame.hits) = (true, Hits { tune: 0.7 * (-((t + 1.2) % (BEAT * 3.0)) * 3.2).exp(), ..Hits::default() });
        let beat = (t / BEAT).floor();
        frame.beat = beat != last;
        last = beat;
        frame.beats = beat as i64;
        true
    }
}

/// Somebody plays the planet like an instrument while nothing else is on: the ring under the pointer rises, and one that
/// is struck jumps up and rings out.
#[derive(Default)]
pub struct Touch {
    near: Option<f64>,
    /// Where the raised ring is, on its way to the pointer, and how far up it has come.
    at: f64,
    up: f64,
    /// What was struck, and how many seconds ago.
    struck: Vec<(f64, f64)>,
    last: Option<f64>,
}

impl Touch {
    /// What the pointer is on, from the lowest ring at 0 to the highest at 1.
    pub fn point(&mut self, pitch: Option<f64>) {
        if self.up < 0.02 {
            self.at = pitch.unwrap_or(self.at);
        }
        self.near = pitch;
    }

    pub fn strike(&mut self, pitch: f64) {
        self.struck.retain(|(other, _)| (other - pitch).abs() > 0.01);
        self.struck.push((pitch, 0.0));
        if self.struck.len() > 6 {
            self.struck.remove(0);
        }
    }

    /// Lays it over what the start moves to by itself.
    pub fn lay(&mut self, frame: &mut Frame, now: f64) {
        let dt = ((now - self.last.replace(now).unwrap_or(now)) / 1000.0).clamp(0.0, 0.1);
        self.at += (self.near.unwrap_or(self.at) - self.at) * (1.0 - (-dt * 14.0).exp());
        self.up += (if self.near.is_some() { 1.0 } else { 0.0 } - self.up) * (1.0 - (-dt * 6.0).exp());
        self.struck.iter_mut().for_each(|(_, ago)| *ago += dt);
        self.struck.retain(|(_, ago)| *ago < 2.5);
        let rings = |ago: f64| (ago / 0.07).min(1.0) * (-(ago - 0.07).max(0.0) * 2.4).exp();
        let mut most: f64 = 0.0;
        for i in 0..64 {
            let n = i as f64;
            let at = |pitch: f64, wide: f64| (-((n - pitch * 63.0) / wide).powi(2)).exp();
            let mut value = f64::from(frame.spectrum[i]) + 0.22 * self.up * at(self.at, 2.4);
            for (pitch, ago) in &self.struck {
                // It spreads a little as it fades, like a ring on water.
                value += 0.72 * rings(*ago) * at(*pitch, 1.7 + ago * 1.6);
            }
            frame.spectrum[i] = value.min(1.0) as f32;
        }
        for (pitch, ago) in &self.struck {
            most = most.max(rings(*ago));
            // What the ground does takes a moment. That it was struck is known at once.
            frame.hits.tune = frame.hits.tune.max((-ago * 2.4).exp());
            frame.hits.finger = Some(*pitch);
            frame.kick = frame.kick.max(rings(*ago) * (0.5 - pitch).max(0.0) * 0.8);
        }
        frame.level += 0.12 * most;
    }
}

/// Drums nobody hears, laid over what a start screen moves to by itself, for the place where it tells what they do: a slow
/// kick, so that every wave can be followed on its way round, and a hat between two of them.
#[derive(Default)]
pub struct Drums {
    /// How much of them there is, so that they come and go without a jump.
    up: f64,
    last: Option<f64>,
}

impl Drums {
    pub fn lay(&mut self, frame: &mut Frame, now: f64, on: bool) {
        const BAR: f64 = 2.8;
        let dt = ((now - self.last.replace(now).unwrap_or(now)) / 1000.0).clamp(0.0, 0.1);
        self.up += (if on { 1.0 } else { 0.0 } - self.up) * (1.0 - (-dt / 0.35).exp());
        if self.up < 0.01 {
            return;
        }
        let since = |from: f64| (now / 1000.0 - from * BAR).rem_euclid(BAR);
        let (kick, hat) = ((-since(0.0).min(since(0.5)) * 4.0).exp(), (-since(0.25).min(since(0.75)) * 7.0).exp() * 0.8);
        for (i, value) in frame.spectrum.iter_mut().enumerate() {
            let at = |centre: f64, wide: f64| (-((i as f64 - centre) / wide).powi(2)).exp();
            *value = (f64::from(*value) + self.up * (kick * 0.45 * at(3.0, 4.0) + hat * 0.25 * at(57.0, 5.0))).min(1.0) as f32;
        }
        (frame.hits.low, frame.hits.high) = (frame.hits.low.max(kick * self.up), frame.hits.high.max(hat * self.up));
        frame.kick = frame.kick.max(kick * self.up * 0.6);
    }
}

/// For a page that tells how the picture hears: the drums somebody presses, and a build-up that goes as far as they have
/// read, laid over what a start screen moves to by itself.
pub struct Lesson {
    /// How much is left of a kick, a hat and a bass note.
    struck: [f64; 3],
    build: Box<Build>,
    last: Option<f64>,
}

struct Build {
    song: Frame,
    play: Box<dyn FnMut(&mut Frame, f64, usize, f64) -> Hits>,
    /// How much of it there is, how far it has climbed, and whether it has broken.
    up: f64,
    climb: f64,
    fell: bool,
}

impl Default for Lesson {
    fn default() -> Self {
        let build = Build { song: Frame::default(), play: Box::new(play()), up: 0.0, climb: 0.0, fell: false };
        Self { struck: [0.0; 3], build: Box::new(build), last: None }
    }
}

impl Lesson {
    /// Strikes a kick, a hat or a bass note, in this order.
    pub fn strike(&mut self, what: usize) {
        if let Some(left) = self.struck.get_mut(what) {
            *left = 1.0;
        }
    }

    /// Whether the build-up has broken. It climbs at its own pace, so that is a little after it was asked to.
    pub fn fell(&self) -> bool {
        self.build.fell
    }

    /// `build` is how far the build-up should be, and at 1 it breaks. Nothing means that there is none.
    pub fn lay(&mut self, frame: &mut Frame, now: f64, build: Option<f64>) {
        let dt = ((now - self.last.replace(now).unwrap_or(now)) / 1000.0).clamp(0.0, 0.1);
        self.build.lay(frame, now, dt, build);
        let [kick, hat, bass] = self.struck;
        for (i, value) in frame.spectrum.iter_mut().enumerate() {
            let at = |centre: f64, wide: f64| (-((i as f64 - centre) / wide).powi(2)).exp();
            *value = (f64::from(*value) + kick * 0.5 * at(3.0, 4.0) + hat * 0.35 * at(57.0, 5.0) + bass * 0.5 * at(8.0, 3.0)).min(1.0) as f32;
        }
        let hits = &mut frame.hits;
        (hits.low, hits.high, hits.bass) = (hits.low.max(kick), hits.high.max(hat), hits.bass.max(bass));
        frame.kick = frame.kick.max(kick * 0.8);
        frame.bass = (frame.bass + bass * 0.35 + kick * 0.2).min(1.0);
        frame.level = (frame.level + 0.2 * kick.max(bass)).min(1.0);
        self.struck.iter_mut().zip([5.0, 9.0, 3.2]).for_each(|(left, fades)| *left *= (-dt * fades).exp());
    }
}

impl Build {
    fn lay(&mut self, frame: &mut Frame, now: f64, dt: f64, wants: Option<f64>) {
        self.up += (if wants.is_some() { 1.0 } else { 0.0 } - self.up) * (1.0 - (-dt / 0.5).exp());
        if self.up < 0.01 {
            (self.climb, self.fell) = (0.0, false);
            return;
        }
        // Whoever scrolls in steps gets one climb out of them all the same.
        let wants = wants.unwrap_or(self.climb);
        self.climb += (wants - self.climb) * (1.0 - (-dt / 0.6).exp());
        let was = std::mem::replace(&mut self.fell, wants >= 1.0 && self.climb > 0.97);
        let hits = (self.play)(&mut self.song, now / 1000.0, if self.fell { 3 } else { 2 }, self.climb);
        // The page knows when it breaks, so the stage does as well.
        frame.ahead = if !self.fell {
            (1.0 - self.climb) * 13.0 + 0.2
        } else if !was {
            0.05
        } else {
            f64::INFINITY
        };
        let part = self.up;
        let mix = |to: &mut f64, from: f64| *to += (from - *to) * part;
        for (to, from) in frame.spectrum.iter_mut().zip(&self.song.spectrum) {
            *to += (from - *to) * part as f32;
        }
        for (to, from) in [(&mut frame.wave, &self.song.wave), (&mut frame.left, &self.song.left), (&mut frame.right, &self.song.right)] {
            to.iter_mut().zip(from).for_each(|(to, from)| *to += (from - *to) * part as f32);
        }
        mix(&mut frame.bass, self.song.bass);
        mix(&mut frame.mid, self.song.mid);
        mix(&mut frame.treble, self.song.treble);
        mix(&mut frame.level, self.song.level);
        mix(&mut frame.kick, self.song.kick);
        for (to, from) in
            [(&mut frame.hits.low, hits.low), (&mut frame.hits.mid, hits.mid), (&mut frame.hits.high, hits.high), (&mut frame.hits.tune, hits.tune)]
        {
            *to = to.max(from * part);
        }
        (frame.bpm, frame.phase) = (self.song.bpm, self.song.phase);
    }
}

pub fn song() -> impl FnMut(&mut Frame, f64) -> bool {
    let mut play = play();
    move |frame, now| {
        let t = now / 1000.0;
        let part = [8.0, 20.0, 28.0].into_iter().filter(|from| t >= *from).count();
        play(frame, t, part, ((t - 21.0) / 7.0).clamp(0.0, 1.0));
        t > 0.5
    }
}

/// One of its four parts: the opening, the groove, the climb and what comes after it. Says what is struck.
fn play() -> impl FnMut(&mut Frame, f64, usize, f64) -> Hits {
    let (mut last, mut beats) = (-1.0, 0);
    move |frame, t, part, climb| {
        let beat = t * BPM / 60.0;
        let in_beat = beat % 1.0;
        let step = (beat * 4.0).floor();
        let in_step = (beat * 4.0) % 1.0;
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
        frame.guess(in_beat);
        frame.beat = beat.floor() != last;
        if frame.beat {
            last = beat.floor();
            beats += 1;
        }
        frame.beats = beats;
        Hits { low: kick, mid: snare, high: hat, tune: pluck, ..Hits::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a page at so many pictures a second: scrolls to the end of a build-up in one step and stays there.
    fn build(pictures: f64) -> (f64, f64, usize) {
        let (mut greets, mut lesson, mut sense, mut frame) = (greeting(), Lesson::default(), crate::sense::Sense::new(), Frame::default());
        let (mut most, mut fell, mut drops, mut was) = (0.0f64, 0.0, 0, 0.0);
        for picture in 0..(24.0 * pictures) as usize {
            let t = picture as f64 / pictures;
            let wants = if t < 2.0 { None } else { Some(if t < 8.0 { 0.7 } else { 1.0 }) };
            frame.signal = greets(&mut frame, t * 1000.0);
            frame.ahead = f64::INFINITY;
            lesson.lay(&mut frame, t * 1000.0, wants);
            sense.read(&mut frame, 1.0 / pictures);
            most = most.max(frame.tension);
            if frame.drop > was + 0.3 {
                (fell, drops) = (t, drops + 1);
            }
            was = frame.drop;
        }
        (most, fell, drops)
    }

    #[test]
    fn a_build_up_that_is_read_climbs_and_breaks_once() {
        for pictures in [30.0, 60.0, 180.0] {
            let (most, fell, drops) = build(pictures);
            assert!(most > 0.4, "{pictures}: it only climbed to {most}");
            assert!((8.5..12.0).contains(&fell) && drops == 1, "{pictures}: broke {drops} times, last at {fell}");
        }
    }

    #[test]
    fn what_is_pressed_is_struck_and_fades() {
        let (mut greets, mut lesson, mut frame) = (greeting(), Lesson::default(), Frame::default());
        greets(&mut frame, 1000.0);
        let before = frame.spectrum;
        lesson.lay(&mut frame, 1000.0, None);
        assert_eq!(before, frame.spectrum);
        lesson.strike(0);
        lesson.lay(&mut frame, 1016.0, None);
        assert!(frame.hits.low == 1.0 && frame.spectrum[3] > before[3] + 0.3);
        for picture in 2..120 {
            greets(&mut frame, 1000.0 + f64::from(picture) * 16.0);
            lesson.lay(&mut frame, 1000.0 + f64::from(picture) * 16.0, None);
        }
        assert!(frame.hits.low < 0.01);
    }

    #[test]
    fn the_start_screen_breathes_and_never_jumps() {
        let (mut play, mut frame) = (greeting(), Frame::default());
        let (mut was, mut low, mut high) = (None::<[f32; 64]>, 1.0f64, 0.0f64);
        for i in 0..60 * 300 {
            assert!(play(&mut frame, f64::from(i) * 1000.0 / 60.0));
            if let Some(was) = was {
                let most = was.iter().zip(frame.spectrum).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                assert!(most < 0.03, "{most} at {i}");
            }
            was = Some(frame.spectrum);
            assert!(frame.kick < 0.35);
            (low, high) = (low.min(frame.level), high.max(frame.level));
        }
        // But it does move.
        assert!(high - low > 0.05, "{low} {high}");
    }

    #[test]
    fn drums_come_and_go_and_throw_a_wave_each() {
        for pictures in [60.0, 180.0] {
            let (mut greets, mut drums, mut body, mut frame) = (greeting(), Drums::default(), crate::body::Body::default(), Frame::default());
            (frame.dt, frame.signal) = (1.0 / pictures, true);
            let (mut low, mut was) = (vec![], None::<f32>);
            for picture in 1..=(20.0 * pictures) as usize {
                let t = picture as f64 / pictures;
                greets(&mut frame, t * 1000.0);
                drums.lay(&mut frame, t * 1000.0, (4.0..12.0).contains(&t));
                body.read(&frame);
                low.extend(body.waves.iter().filter(|wave| wave.wide == 1.0 && wave.ago > 0.0 && wave.ago < 1.5 / pictures).map(|_| t));
                // They leave as softly as they came.
                if t > 12.0 {
                    assert!(was.is_none_or(|was| frame.spectrum[3] - was < 0.3), "a jump at {t}");
                }
                was = Some(frame.spectrum[3]);
            }
            // Every 1.4 seconds while they are on, and a last one while they leave at most.
            assert!((5..=7).contains(&low.len()) && low[0] > 4.0 && low.last().is_some_and(|last| *last < 13.0), "{low:?} at {pictures}");
        }
    }

    #[test]
    fn a_ring_that_is_struck_rises_and_rests() {
        let (mut touch, mut frame) = (Touch::default(), Frame::default());
        let mut after = |touch: &mut Touch, from: f64, to: f64| {
            for i in (from * 60.0) as i32..(to * 60.0) as i32 {
                frame = Frame::default();
                touch.lay(&mut frame, f64::from(i) * 1000.0 / 60.0);
            }
            frame.spectrum
        };
        assert!(after(&mut touch, 0.0, 0.1).iter().all(|value| *value == 0.0));
        touch.strike(0.5);
        let rung = after(&mut touch, 0.1, 0.2);
        assert!(rung[31] > 0.5 && rung[10] < 0.01 && rung[55] < 0.01);
        assert!(after(&mut touch, 0.2, 3.5).iter().all(|value| *value < 0.01));
        // Whoever strikes everything at once still gets no more than there is.
        (0..50).for_each(|i| touch.strike(f64::from(i) / 50.0));
        assert!(after(&mut touch, 3.5, 3.6).iter().all(|value| *value <= 1.0));
    }
}
