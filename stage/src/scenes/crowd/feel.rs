//! What the room understands of the song: how much it drives, whether it is a tender one, and when to go.

use crate::frame::{ease, Frame};
use crate::math::{glide, mix, smoothstep, toward};
use crate::story::STRONG;

pub struct Feel {
    /// How much the drum drives right now, and how much it does in this song.
    drive: f64,
    song: f64,
    /// Fuller than it was: a chorus, and not the verse before it.
    quick: f64,
    slow: f64,
    low: f64,
    /// Seconds since the floor last went.
    since: f64,
    /// A hit that may still grow into one.
    open: bool,
    /// In this picture it is clear that it stays a small one.
    pub hops: bool,
    /// Seconds since the drum was last there, how long a beat was then, and since the last low note of any kind. A few
    /// of those in a break are not the drum: it is back when they come one beat after the other.
    gone: f64,
    /// How long they have waited for it, 0 to 1.
    pub waited: f64,
    struck: f64,
    owed: f64,
    run: f64,
    beat: f64,
}

/// No drum has been there since the floor last went.
const NEVER: f64 = 999.0;
/// For so many seconds a hit can turn out to be harder than it began.
const GROWS: f64 = 0.25;

/// 0 for a hit that is just enough, 1 for the hardest there is.
fn hard(slam: f64) -> f64 {
    ((slam - STRONG) / (1.0 - STRONG)).clamp(0.0, 1.0)
}

impl Feel {
    pub fn new() -> Self {
        Self {
            drive: 0.0,
            song: 0.5,
            quick: 0.0,
            slow: 0.0,
            low: 0.0,
            since: 99.0,
            open: false,
            hops: false,
            gone: NEVER,
            waited: 0.0,
            struck: 9.0,
            owed: 0.0,
            run: 0.0,
            beat: 0.5,
        }
    }

    /// The floor should go now, and how hard, if it should.
    pub fn step(&mut self, frame: &Frame) -> Option<f64> {
        let dt = frame.dt;
        let strikes = frame.hits.low > self.low + 0.25;
        self.low = frame.hits.low;
        (self.gone, self.struck) = (self.gone + dt, self.struck + dt);
        if strikes && self.struck > 0.7 * self.beat {
            self.run = if self.struck < 1.35 * self.beat { self.run + 1.0 } else { 0.0 };
            self.struck = 0.0;
        }
        if self.run >= 3.0 && self.struck == 0.0 {
            self.gone = 0.0;
            // Only while it is there: with no drum to go by the beat is often read wrong.
            if frame.bpm > 30.0 {
                self.beat = mix(self.beat, 60.0 / frame.bpm, 0.25);
            }
        }
        self.drive = (self.drive * (-dt / 2.2).exp() + if strikes { 0.42 } else { 0.0 }).min(1.6);
        let drive = self.drive();
        glide(&mut self.song, drive, dt, 7.0, 30.0);
        let full = frame.spectrum.iter().map(|band| f64::from(*band)).sum::<f64>() / 64.0;
        toward(&mut self.quick, full, ease(dt, 1.6));
        let first = self.slow == 0.0;
        toward(&mut self.slow, full, if first { 1.0 } else { ease(dt, 22.0) });
        self.since += dt;
        // A low note right on the beat they all wait for is the one, whatever else is known about it.
        // The bass is no longer owed in the picture it is back in, so it counts how much it was just before.
        self.owed = frame.owed.max(self.owed - 2.0 * dt);
        let due = strikes && self.owed > 0.6 && self.waited > 0.2 && self.due() && self.since > 9.0;
        let slams = self.slam(frame).or(due.then(|| self.worth(0.75)));
        if slams.is_some() {
            (self.since, self.gone) = (0.0, NEVER);
        }
        slams
    }

    /// The one place that decides it. A hit that is not enough for it makes a few of them hop, and it can still grow into
    /// one that is. The same moment never counts twice, however it was noticed.
    fn slam(&mut self, frame: &Frame) -> Option<f64> {
        if frame.slam_age == 0.0 {
            self.open = true;
        }
        // A light one right after the last would make it a habit. Only a heavy one comes back that soon.
        let strong = frame.slam >= STRONG && self.since > mix(10.0, 4.0, hard(frame.slam));
        self.hops = self.open && !strong && frame.slam_age >= 0.08 && frame.slam_age - frame.dt < 0.08 && self.since > 3.0;
        let goes = self.open && frame.slam_age < GROWS && strong;
        self.open &= !goes;
        goes.then(|| self.worth(frame.slam))
    }

    /// How hard it goes, 0 to 1, for a hit that is enough for it. The longer they waited the more it is, and in a song
    /// without a drum it is softer.
    fn worth(&self, slam: f64) -> f64 {
        (mix(0.35, 1.0, hard(slam)) + 0.3 * self.waited).min(1.0) * (0.5 + 0.5 * smoothstep(0.25, 0.7, self.song))
    }

    /// The bass may still be arriving when the floor goes: for a moment it can turn out to be harder than it began.
    pub fn grows(&self, frame: &Frame) -> Option<f64> {
        (self.since < 2.0 * GROWS && frame.slam_age < GROWS && frame.slam >= STRONG).then(|| self.worth(frame.slam))
    }

    /// The drum was there and has been away for exactly so many beats, or one more.
    fn due(&self) -> bool {
        let gone = self.gone / self.beat.max(0.3);
        [8.0, 9.0, 16.0, 17.0, 32.0, 33.0].iter().any(|whole| (gone - whole).abs() < 0.22)
    }

    /// How dark the last beat is before it has to come back. If the song is known that is the beat before the drop.
    /// Otherwise it is a good guess: a drum that was there is away for 8, 16 or 32 beats, and if it does not come, the
    /// light does again.
    pub fn dark(&self, frame: &Frame) -> f64 {
        let beat = self.beat.max(0.3);
        if frame.ahead < 60.0 {
            return smoothstep(1.05, 0.85, frame.ahead / beat);
        }
        // Counted from the last that was there or from the first that is missing: songs do both.
        let gone = self.gone / beat;
        [8.0, 16.0, 32.0].into_iter().map(|whole| smoothstep(whole - 1.05, whole - 0.85, gone) * smoothstep(whole + 1.2, whole + 1.1, gone)).sum()
    }

    pub fn drive(&self) -> f64 {
        self.drive.min(1.0)
    }

    /// Nothing but a voice and a few notes: this is when the lights in the hands go up.
    pub fn tender(&self) -> f64 {
        smoothstep(0.5, 0.15, self.drive)
    }

    /// This is a song for them, and not just the break of one that drives.
    pub fn ballad(&self) -> f64 {
        smoothstep(0.75, 0.45, self.song)
    }

    /// 0 in a thin part, 1 where everybody plays.
    pub fn full(&self) -> f64 {
        smoothstep(-0.03, 0.06, self.quick - self.slow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A song with a low note every so many seconds that is hit this hard at these moments, and when the floor went.
    fn plays(every: f64, hits: &[f64], hard: f64, fps: usize) -> (Feel, Vec<[f64; 2]>) {
        let (mut feel, mut went) = (Feel::new(), vec![]);
        let mut frame = Frame { dt: 1.0 / fps as f64, rest: 0.0, bpm: 120.0, slam: hard, ..Frame::default() };
        for i in 0..fps * 40 {
            let at = i as f64 / fps as f64;
            frame.hits.low = (-(at % every) * 9.0).exp();
            frame.slam_age = if hits.iter().any(|hit| *hit <= at && at < hit + frame.dt) { 0.0 } else { 1.0 };
            if let Some(force) = feel.step(&frame) {
                went.push([at, force]);
            }
        }
        (feel, went)
    }

    #[test]
    fn light_ones_wait_for_each_other_and_a_heavy_one_hardly() {
        for fps in [24, 60, 144] {
            assert_eq!(plays(0.5, &[15.0, 15.4, 20.0, 26.0], 0.65, fps).1.len(), 2);
            assert_eq!(plays(0.5, &[15.0, 15.4, 20.0, 25.0], 1.0, fps).1.len(), 3);
        }
    }

    #[test]
    fn a_small_hit_makes_them_hop_until_it_grows() {
        for (most, rings) in [(0.5, 0), (0.8, 1)] {
            let (mut feel, mut went, mut hops) = (Feel::new(), vec![], 0);
            for i in 0..1200 {
                let age = i as f64 / 60.0 - 10.0;
                let slam = if age < 0.06 { 0.4 } else { most };
                let frame = Frame { dt: 1.0 / 60.0, rest: 0.0, slam, slam_age: if age < -0.001 { 9.0 } else { age.max(0.0) }, ..Frame::default() };
                went.extend(feel.step(&frame).map(|_| age));
                hops += usize::from(feel.hops);
            }
            assert!(went.len() == rings && hops == 1 - rings && went.iter().all(|age| *age < 0.1), "{most}: {went:?} {hops}");
        }
    }

    #[test]
    fn the_last_beat_before_the_drum_is_due_is_dark() {
        let mut feel = Feel::new();
        let mut frame = Frame { dt: 1.0 / 60.0, rest: 0.0, bpm: 120.0, ..Frame::default() };
        let mut dark = vec![];
        for i in 0..60 * 40 {
            let at = i as f64 / 60.0;
            // A low note here and there in the break is not the drum.
            let strays = [25.3f64, 30.0, 30.6, 34.1];
            let last = strays.iter().filter(|stray| **stray <= at).fold(-9.0, |_, stray| *stray);
            frame.hits.low = if at < 20.0 { (-(at % 0.5) * 9.0).exp() } else { (-(at - last) * 9.0).exp() };
            feel.step(&frame);
            if feel.dark(&frame) > 0.9 {
                dark.push(at);
            }
        }
        // The last one was at 19.5: it is due 8, 16 or 32 beats after that, or one later.
        assert!(dark.iter().all(|at| [23.5, 27.5, 35.5].iter().any(|due| (due - 0.55..due + 0.62).contains(at))), "{dark:?}");
        assert!(dark.iter().any(|at| *at > 35.0) && dark.len() > 40, "{}", dark.len());
    }

    #[test]
    fn the_note_they_wait_for_lets_go_even_if_nobody_calls_it_a_hit() {
        // The drum is away from 20 to 28, and a stray note comes too early.
        let mut feel = Feel::new();
        let mut frame = Frame { dt: 1.0 / 60.0, rest: 0.0, bpm: 120.0, ..Frame::default() };
        let mut went = vec![];
        for i in 0..60 * 34 {
            let at = i as f64 / 60.0;
            let age = if (20.0..27.25).contains(&at) {
                9.0
            } else if at < 27.49 && at > 20.0 {
                at - 27.25
            } else {
                (at - 0.001).rem_euclid(0.5)
            };
            frame.hits.low = (-age * 9.0).exp();
            frame.owed = if (23.0..27.95).contains(&at) { 1.0 } else { 0.0 };
            feel.waited = 1.0;
            if feel.step(&frame).is_some() {
                went.push(at);
            }
        }
        assert!(went.len() == 1 && (27.4..28.1).contains(&went[0]), "{went:?}");
    }

    #[test]
    fn a_song_without_a_drum_is_tender_and_goes_softly() {
        let (feel, went) = plays(5.0, &[39.0], 0.8, 60);
        assert!(feel.tender() > 0.3 && feel.drive() < 0.5 && went[0][1] < 0.6, "{} {} {went:?}", feel.tender(), feel.drive());
        let (feel, went) = plays(0.5, &[39.0], 0.8, 60);
        assert!(feel.tender() == 0.0 && feel.drive() > 0.9 && went[0][1] > 0.6);
    }
}
