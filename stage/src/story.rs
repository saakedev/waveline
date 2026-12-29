//! Where the song is in its story. Volume says how loud a moment is; this says whether something is building, has just
//! broken loose, or has turned into another part.

use crate::frame::{ease, Frame};
use crate::math::{glide, smoothstep};

const GROUPS: usize = 8;

/// A short break can be over before the long-term bass average has fallen.
/// Listen for the low end returning while the rest of the mix carries on.
#[derive(Default)]
struct BassBreak {
    crest: f64,
    floor: f64,
    quiet: f64,
    back: f64,
    /// How long there has been bass again without a return that was sure.
    loud: f64,
    /// How long the bass of this song usually rests between two notes. A
    /// pattern that keeps coming round is the groove and no surprise.
    usual: f64,
    /// How much bass this song is known to have. Slowly forgotten.
    known: f64,
}

impl BassBreak {
    /// So long is a beat, in seconds.
    fn beat(frame: &Frame) -> f64 {
        if frame.bpm > 0.0 {
            (60.0 / frame.bpm).clamp(0.38, 0.75)
        } else {
            0.5
        }
    }

    /// A rest has to be this long before anybody misses the bass.
    fn patience(&self, beat: f64) -> f64 {
        (1.7 * beat).max(1.6 * self.usual)
    }

    /// The rest that is going on is one of those the song is full of.
    fn is_groove(&self, beat: f64) -> bool {
        self.usual > 1.2 * beat && self.quiet < self.patience(beat)
    }

    /// How much is missed, 0 to 1. Whoever never heard any bass waits for none.
    fn owed(&self, beat: f64) -> f64 {
        let over = (self.quiet - self.patience(beat)).max(0.0);
        (1.0 - (-over / (4.0 * beat)).exp()) * smoothstep(0.24, 0.40, self.known)
    }

    fn rested(&mut self, beat: f64) {
        // A long break must not hide the next one.
        self.usual = self.usual.max(self.quiet.min(4.0 * beat));
        (self.quiet, self.loud) = (0.0, 0.0);
    }

    fn read(&mut self, frame: &Frame, dt: f64) -> bool {
        // A thin but clearly audible note can have a low mean across all
        // midrange bands. Keep the break as long as the mix is still there.
        if frame.level < 0.045 || frame.spectrum[14..].iter().all(|band| *band < 0.10) {
            *self = Self::default();
            return false;
        }
        // The first fourteen bands span roughly 40–145 Hz. A narrow bass
        // note still counts when there is little on either side of it.
        let low = (frame.spectrum[..14].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / 14.0).sqrt();
        self.crest = low.max(self.crest * (-dt / 10.0).exp());
        self.known = low.max(self.known * (-dt / 45.0).exp());
        self.usual *= (-dt / 24.0).exp();
        let beat = Self::beat(frame);
        let patience = self.patience(beat);
        let quiet = low < (self.crest * 0.60).clamp(0.16, 0.29);
        let rise = low - self.floor;
        // A downbeat can start with a sharp attack and settle below its
        // peak before the next picture. Confirm the body of the note at
        // a lower threshold, on a separate observation.
        if self.back > 0.0 && rise > 0.08 && low > 0.16 {
            if self.back >= 0.060 {
                self.rested(beat);
                self.back = 0.0;
                return true;
            }
            self.back += dt;
            return false;
        }
        self.back = 0.0;
        let attack = frame.hits.low.max(frame.hits.bass);
        if self.quiet >= patience && low > 0.255 && rise > 0.14 && (attack > 0.28 || rise > 0.28) {
            self.back = dt;
        } else if quiet || self.quiet >= 1.7 * beat && low < 0.255 {
            // A pickup can lead the bass drum by a fraction of a beat.
            if self.quiet == 0.0 {
                self.floor = low;
            }
            // The floor is how low the bass was, so it is quick to fall. A soft first note must not lift it: the kick
            // right after it would hardly rise above that, and a slow screen sees that kick only once.
            self.floor += (low - self.floor) * ease(dt, if low > self.floor { patience } else { 0.18 });
            self.quiet += dt;
            self.loud = 0.0;
        } else {
            // One stray hit does not end a long wait. A groove does.
            self.loud += dt;
            if self.quiet < patience || self.loud > 0.5 * beat {
                self.rested(beat);
            }
        }
        false
    }
}

pub struct Story {
    bass_break: BassBreak,
    quick: [f32; GROUPS + 1],
    slow: [f32; GROUPS + 1],
    low: [f64; 3],
    /// The most bass there was in the last few seconds.
    floor: f64,
    high: [f64; 2],
    since_drop: f64,
    since_chapter: f64,
    awake: f64,
    chapters: Option<i64>,
    calmed: f64,
    coming: f64,
}

fn unit(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

impl Story {
    pub fn new() -> Self {
        Self {
            bass_break: BassBreak::default(),
            quick: [0.0; GROUPS + 1],
            slow: [0.0; GROUPS + 1],
            low: [0.0; 3],
            floor: 0.0,
            high: [0.0; 2],
            since_drop: 99.0,
            since_chapter: 0.0,
            awake: 0.0,
            chapters: None,
            calmed: 0.0,
            coming: f64::INFINITY,
        }
    }

    pub fn update(&mut self, frame: &mut Frame, dt: f64) {
        let heard = |i: usize| f64::from(frame.spectrum[i]);
        let mut chapters = self.chapters.unwrap_or(frame.chapters);
        self.since_drop += dt;
        self.since_chapter += dt;
        self.awake += dt;
        let fast = if self.awake < 1.0 { 1.0 } else { ease(dt, 1.4) };
        let long = if self.awake < 1.0 { 1.0 } else { ease(dt, 11.0) };
        let (mut apart, mut size) = (0.0, 0.08);
        for g in 0..=GROUPS {
            let value = if g < GROUPS { (g * 8..g * 8 + 8).map(|i| heard(i) / 8.0).sum() } else { frame.level };
            let toward = |from: &mut f32, part: f64| *from = (f64::from(*from) + (value - f64::from(*from)) * part) as f32;
            toward(&mut self.quick[g], fast);
            toward(&mut self.slow[g], long);
            apart += (f64::from(self.quick[g]) - f64::from(self.slow[g])).abs();
            size += f64::from(self.slow[g]);
        }
        let bass = (heard(2) + heard(4) + heard(6) + heard(8) + heard(10)) / 5.0;
        let top = (heard(40) + heard(46) + heard(52) + heard(58)) / 4.0;
        for (value, seconds) in self.low.iter_mut().zip([0.16, 2.6, 14.0]) {
            *value += (bass - *value) * ease(dt, seconds);
        }
        for (value, seconds) in self.high.iter_mut().zip([1.2, 7.0]) {
            *value += (top - *value) * ease(dt, seconds);
        }
        let ([low, low_before, low_usual], [high, high_before]) = (self.low, self.high);

        // The floor falls away while the top keeps climbing: something is coming.
        let building = unit((low_usual - low_before) * 2.6) * unit(frame.level * 3.0) + unit((high - high_before) * 5.0) * 0.8;
        // Not in the first moments of a song, which always climb, and not right after something broke loose: then the
        // scenes should let go, however much is still going on.
        let mut aim = unit(building) * unit((self.awake - 5.0) / 6.0) * unit((self.since_drop - 5.0) / 6.0);
        // A song that is known: the climb is as long as it ought to be, and it is over on the very beat.
        let ahead = frame.ahead;
        let due = self.coming < 0.25 && ahead > self.coming + 1.0;
        self.coming = ahead;
        if ahead < 14.0 {
            aim = aim.max(unit((14.0 - ahead) / 12.0).powf(1.4) * unit((self.since_drop - 5.0) / 4.0));
        }
        let pace = if aim > frame.tension {
            1.8
        } else if self.since_drop < 1.0 {
            0.16
        } else {
            0.5
        };
        frame.tension += (aim - frame.tension) * ease(dt, pace);
        self.calmed = (self.calmed * (-dt / 4.0).exp()).max(frame.tension).max(unit((0.28 - low_before) * 3.0) * if self.awake > 4.0 { 1.0 } else { 0.0 });

        frame.drop *= (-dt / 2.6).exp();
        // A bass that rests between its notes comes back all the time. Something breaks loose when there is more of it than
        // there was in a while.
        let jump = low - self.floor;
        self.floor += (low.max(low_before) - self.floor) * ease(dt, if low > self.floor { 0.5 } else { 3.5 });
        let beat = BassBreak::beat(frame);
        let (waited, groove) = (self.bass_break.quiet, self.bass_break.is_groove(beat));
        let returns = self.bass_break.read(frame, dt);
        let falls = if due {
            self.since_drop > 5.0
        } else {
            let swell = self.since_drop > 7.0 && jump > 0.16 && low > 0.34 && self.calmed > 0.22 && !groove;
            ahead > 5.0 && self.awake > 3.0 && (swell || returns && self.since_drop > 4.0)
        };
        if falls {
            // As hard as the wait was long, the climb steep and the bass that came back strong.
            let long = 1.0 - (-waited / (9.0 * beat)).exp();
            let heavy = 0.28 + 0.42 * long + 0.36 * frame.tension + 0.14 * unit(jump / 0.35);
            frame.heavy = heavy.clamp(if due { 0.75 } else { 0.35 }, 1.0);
            frame.drop = 1.0;
            self.since_drop = 0.0;
            self.calmed = 0.0;
            chapters += 1;
            self.since_chapter = 0.0;
        } else if self.since_chapter > 14.0 && apart / size > 0.3 {
            chapters += 1;
            self.since_chapter = 0.0;
            self.slow = self.quick;
        }
        glide(&mut frame.owed, if falls { 0.0 } else { self.bass_break.owed(beat) }, dt, 0.30, 0.09);
        self.chapters = Some(chapters);
        frame.chapters = chapters;
        frame.chapter += (chapters as f64 - frame.chapter) * ease(dt, 0.9);
        frame.travel += dt * (0.12 + frame.energy * 0.9 + frame.bass * 0.35 + frame.drop * 1.3) * (1.0 - frame.tension * 0.45);
    }

    /// Begins at a later part of the song, to try what only comes there.
    pub fn begin(&mut self, chapters: i64) {
        self.chapters = Some(chapters);
    }

    /// Nothing plays: time still moves, slowly.
    pub fn rest(&mut self, frame: &mut Frame, dt: f64) {
        self.awake = 0.0;
        self.bass_break = BassBreak::default();
        self.coming = f64::INFINITY;
        frame.tension *= (-dt).exp();
        frame.drop *= (-dt).exp();
        frame.owed *= (-dt / 0.3).exp();
        frame.travel += dt * 0.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Levels from a compressed mix. During the break the rest of the song
    // keeps playing and the bass falls back without disappearing.
    fn changes(fps: usize, mut describe: impl FnMut(f64, &mut Frame) -> f32) -> Vec<f64> {
        let mut story = Story::new();
        let mut frame = Frame { signal: true, knows_hits: true, bpm: 120.0, dt: 1.0 / fps as f64, ..Frame::default() };
        let mut drops = vec![];
        for i in 0..fps * 16 {
            let t = i as f64 / fps as f64;
            frame.spectrum.fill(0.32);
            (frame.level, frame.mid, frame.treble) = (0.5, 0.35, 0.21);
            frame.hits = Default::default();
            let bass = describe(t, &mut frame);
            frame.spectrum[..14].fill(bass);
            let before = frame.drop;
            let dt = frame.dt;
            story.update(&mut frame, dt);
            if frame.drop > before + 0.25 {
                drops.push(t);
            }
        }
        drops
    }

    #[test]
    fn hears_a_short_bass_break_even_when_the_mix_stays_loud() {
        for fps in [24, 60, 144] {
            let drops = changes(fps, |t, frame| {
                if (6.0..6.2).contains(&t) {
                    frame.hits.bass = 0.9;
                }
                if (4.6..6.0).contains(&t) {
                    0.21
                } else {
                    0.53
                }
            });
            assert_eq!(drops.len(), 1, "{fps} fps: {drops:?}");
            assert!((6.0..6.21).contains(&drops[0]));
        }
    }

    #[test]
    fn repeated_kicks_and_a_single_stray_hit_do_not_start_a_new_section() {
        for fps in [24, 60, 144] {
            let beats = changes(fps, |t, frame| {
                frame.hits.low = (-(t % 0.5) * 10.0).exp();
                0.20 + 0.48 * frame.hits.low as f32
            });
            assert!(beats.is_empty(), "{fps} fps: {beats:?}");
            let isolated = changes(fps, |t, frame| {
                if (6.0..6.04).contains(&t) {
                    frame.hits.low = 1.0;
                    0.85
                } else if t < 4.0 {
                    0.55
                } else {
                    0.16
                }
            });
            assert!(isolated.is_empty(), "{fps} fps: {isolated:?}");
        }
    }

    #[test]
    fn the_test_songs_bass_returns_on_the_same_beat_on_slow_and_fast_screens() {
        for fps in [24, 60, 144] {
            let mut play = crate::song::song();
            let mut sense = crate::sense::Sense::new();
            let dt = 1.0 / fps as f64;
            let mut frame = Frame { dt, ..Frame::default() };
            let mut drops = vec![];
            for i in 0..(42 * fps) {
                let at = i as f64 * dt;
                frame.signal = play(&mut frame, at * 1000.0);
                let before = frame.drop;
                sense.read(&mut frame, dt);
                if frame.drop > before + 0.25 {
                    drops.push(at);
                }
            }
            assert_eq!(drops.len(), 2, "{fps} fps: {drops:?}");
            assert!((8.0..8.5).contains(&drops[0]) && (28.0..28.5).contains(&drops[1]), "{fps} fps: {drops:?}");
        }
    }

    /// How heavy the drop is that ends a break of so many seconds, and the most that was owed before it.
    fn after(rests: f64, fps: usize) -> (f64, f64) {
        let mut story = Story::new();
        let mut frame = Frame { signal: true, knows_hits: true, bpm: 120.0, ..Frame::default() };
        let (mut heavy, mut owed) = (0.0, 0.0f64);
        for i in 0..fps * 30 {
            let t = i as f64 / fps as f64;
            let gone = (8.0..8.0 + rests).contains(&t);
            frame.spectrum.fill(0.32);
            frame.level = 0.5;
            frame.hits.bass = if gone { 0.0 } else { 0.7 };
            frame.spectrum[..14].fill(if gone { 0.12 } else { 0.55 });
            let before = frame.drop;
            story.update(&mut frame, 1.0 / fps as f64);
            owed = owed.max(frame.owed);
            if frame.drop > before + 0.25 {
                heavy = frame.heavy;
            }
        }
        assert!(frame.owed < 0.01, "it is still owed: {}", frame.owed);
        (heavy, owed)
    }

    #[test]
    fn the_longer_the_bass_is_gone_the_harder_it_lands() {
        for fps in [24, 60, 144] {
            let [short, middle, long] = [1.2, 4.0, 14.0].map(|rests| after(rests, fps));
            assert!(short.0 >= 0.35 && short.0 + 0.08 < middle.0 && middle.0 + 0.08 < long.0, "{fps} fps: {short:?} {middle:?} {long:?}");
            assert!(short.1 < 0.3 && middle.1 > 0.6 && long.1 > 0.9, "{fps} fps: {short:?} {middle:?} {long:?}");
        }
    }

    #[test]
    fn a_bass_that_rests_in_every_bar_is_a_groove() {
        // Half-time at 140 beats a minute: one long note, and then more than a second without any.
        for fps in [24, 60, 144] {
            let mut most = 0.0f64;
            let drops = changes(fps, |t, frame| {
                frame.bpm = 140.0;
                if t > 7.0 {
                    most = most.max(frame.owed);
                }
                let on = t % (4.0 * 60.0 / 140.0) < 0.6;
                frame.hits.bass = if on { 0.8 } else { 0.0 };
                if on {
                    0.55
                } else {
                    0.14
                }
            });
            // The first rest may surprise. After that everybody knows how it goes.
            assert!(drops.len() <= 1 && drops.iter().all(|at| *at < 7.0), "{fps} fps: {drops:?}");
            assert!(most < 0.1, "{fps} fps: {most}");
        }
    }

    #[test]
    fn a_stray_hit_does_not_use_up_a_long_wait() {
        for fps in [24, 60, 144] {
            let drops = changes(fps, |t, frame| {
                let (stray, back) = ((9.0..9.04).contains(&t), t >= 10.0);
                frame.hits.low = if stray || (10.0..10.1).contains(&t) { 0.9 } else { 0.0 };
                if t < 5.0 || stray || back {
                    0.55
                } else {
                    0.12
                }
            });
            assert!(drops.len() == 1 && (10.0..10.2).contains(&drops[0]), "{fps} fps: {drops:?}");
        }
    }

    #[test]
    fn nobody_waits_for_a_bass_that_never_was() {
        let mut most = 0.0f64;
        let drops = changes(60, |_, frame| {
            most = most.max(frame.owed);
            0.10
        });
        assert!(drops.is_empty() && most < 0.01, "{drops:?} {most}");
    }

    #[test]
    fn it_does_not_matter_when_a_slow_screen_looks() {
        for fps in [10, 15, 20, 24, 60] {
            for phase in 0..10 {
                let (mut play, mut sense, dt) = (crate::song::song(), crate::sense::Sense::new(), 1.0 / fps as f64);
                let (mut frame, mut drops) = (Frame { dt, ..Frame::default() }, vec![]);
                for i in 0..12 * fps {
                    let at = (i as f64 + phase as f64 / 10.0) * dt;
                    frame.signal = play(&mut frame, at * 1000.0);
                    let before = frame.drop;
                    sense.read(&mut frame, dt);
                    if frame.drop > before + 0.25 {
                        drops.push(at);
                    }
                }
                // The first kick is at 8.23. Nothing may come before it, and one more look has to be enough.
                assert!(drops.len() == 1 && (8.22..8.35 + dt).contains(&drops[0]), "{fps} fps, {phase}: {drops:?}");
            }
        }
    }

    #[test]
    fn a_known_drop_keeps_its_place_and_is_only_counted_once() {
        let marked = changes(60, |t, frame| {
            frame.ahead = if t < 7.0 { 7.0 - t } else { f64::INFINITY };
            frame.hits.low = 0.8;
            if (4.5..6.0).contains(&t) {
                0.18
            } else {
                0.6
            }
        });
        assert_eq!(marked, [7.0]);
    }
}
