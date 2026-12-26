//! Where the song is in its story. Volume says how loud a moment is; this says whether something is building, has just
//! broken loose, or has turned into another part.

use crate::frame::{ease, Frame};

const GROUPS: usize = 8;

pub struct Story {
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
        let falls = if due {
            self.since_drop > 5.0
        } else {
            ahead > 5.0 && self.awake > 3.0 && self.since_drop > 7.0 && jump > 0.16 && low > 0.34 && self.calmed > 0.22
        };
        if falls {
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
        self.coming = f64::INFINITY;
        frame.tension *= (-dt).exp();
        frame.drop *= (-dt).exp();
        frame.travel += dt * 0.1;
    }
}
