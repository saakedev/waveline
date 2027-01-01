//! Where the song is in its story. Volume says how loud a moment is; this says whether something is building, has just
//! broken loose, or has turned into another part.

use std::collections::VecDeque;

use crate::frame::{ease, Frame};
use crate::math::{glide, smoothstep};

const GROUPS: usize = 8;

/// A short break can be over before the long-term bass average has fallen.
/// Listen for the low end returning while the rest of the mix carries on.
struct BassBreak {
    /// How strong the bass of this song is when it is there. Everything is measured by that: a soft pickup, a pad or
    /// what a loud master leaves down there is not the bass that was missed.
    full: f64,
    /// The highest and the lowest of the note that sounds.
    crest: f64,
    dip: f64,
    /// Whether the bass is there right now.
    there: bool,
    floor: f64,
    /// How long it has been gone, and for how long something that may be it has been back.
    quiet: f64,
    back: f64,
    /// And whether that was as strong as the bass that left.
    reached: bool,
    /// How long there has been bass again without a return that was sure.
    loud: f64,
    /// How long the bass of this song usually rests between two notes. A
    /// pattern that keeps coming round is the groove and no surprise.
    usual: f64,
    /// The last rest, and how long ago it ended. One rest alone may be a break. Only when the next one follows soon is
    /// it how the song goes.
    last: f64,
    since: f64,
    /// And how long it was from the end of the one before to the end of that one.
    turn: f64,
    /// How long the song has been playing with its bass, and whether it had any yet. Nobody misses what was only there
    /// for a moment.
    home: f64,
    began: bool,
    /// How long it was gone before the last return, and how long it had been there before that. A single kick may turn
    /// out to have been none.
    before: Option<[f64; 2]>,
    /// How long the bass was gone before it came back just now, and how long ago that was.
    ended: [f64; 2],
    /// The last rest was no break.
    only_rested: bool,
    /// How loud the loudest pitch above the bass usually is.
    top: f64,
    /// How long nothing at all has been playing.
    hush: f64,
}

impl Default for BassBreak {
    fn default() -> Self {
        Self {
            full: 0.0,
            crest: 0.0,
            dip: 0.0,
            there: false,
            floor: 0.0,
            quiet: 0.0,
            back: 0.0,
            reached: false,
            loud: 0.0,
            usual: 0.0,
            last: 0.0,
            since: 0.0,
            turn: 0.0,
            home: f64::INFINITY,
            began: false,
            before: None,
            ended: [0.0; 2],
            only_rested: false,
            top: 0.0,
            hush: 0.0,
        }
    }
}

impl BassBreak {
    /// No groove rests for longer than this, in seconds: two bars of a slow song.
    const LONGEST: f64 = 4.5;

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
        let again = if self.follows(beat) { self.last } else { 0.0 };
        (2.1 * beat).max(1.6 * self.usual.max(again))
    }

    /// The rest that is going on came soon after the last one, or just as long after it as that one after its own.
    fn follows(&self, beat: f64) -> bool {
        let soon = (1.5 * self.quiet).max(8.0 * beat - self.quiet);
        self.since - self.quiet < soon || self.since < 17.0 * beat && (self.since - self.turn).abs() < 0.08 * self.turn
    }

    /// The bass had hardly begun when it left.
    fn is_early(&self, beat: f64) -> bool {
        self.home - self.quiet < 8.0 * beat
    }

    /// The rest that is going on is one of those the song is full of.
    fn is_groove(&self, beat: f64) -> bool {
        if self.quiet == 0.0 && self.only_rested && self.since < 2.0 * beat {
            return true;
        }
        self.quiet > 0.0 && self.is_early(beat) || self.usual > 1.2 * beat && self.quiet < self.patience(beat)
    }

    /// How much is missed, 0 to 1. Whoever never heard any bass waits for none.
    fn owed(&self, beat: f64) -> f64 {
        if self.is_early(beat) {
            return 0.0;
        }
        let over = (self.quiet - self.patience(beat)).max(0.0);
        (1.0 - (-over / (4.0 * beat)).exp()) * smoothstep(0.24, 0.40, self.full)
    }

    /// The bass is there again, and it was a break or only a rest.
    fn rested(&mut self, beat: f64, was_break: bool) {
        if self.quiet > 1.2 * beat {
            self.only_rested = !was_break;
            let rest = if self.quiet < Self::LONGEST { self.quiet } else { 0.0 };
            if self.follows(beat) {
                self.usual = self.usual.max(rest.min(self.last));
            }
            (self.last, self.turn, self.since) = (rest, self.since, 0.0);
        }
        if was_break {
            self.before = Some([self.quiet, self.home - self.quiet]);
            self.home = 0.0;
        }
        if self.quiet > 0.0 {
            self.ended = [self.quiet, 0.0];
        }
        (self.quiet, self.loud, self.back) = (0.0, 0.0, 0.0);
    }

    /// Learns how strong the bass of this song is: at once when there is more of it, and note by note when there is
    /// less, so that a few soft ones are only a pickup and many are how it goes on.
    fn weigh(&mut self, low: f64, dt: f64) {
        if low > self.full {
            self.full += (low - self.full) * ease(dt, 0.12);
        } else {
            self.full -= (0.002 * dt).min(self.full);
        }
        self.crest = self.crest.max(low);
        self.dip = self.dip.min(low);
        if low < self.crest - 0.06 {
            if self.crest - self.dip > 0.12 && self.crest > 0.255 {
                self.full += (self.crest - self.full).min(0.0) * 0.04;
                self.dip = low;
            }
            self.crest = low;
        }
    }

    fn read(&mut self, frame: &Frame, dt: f64) -> bool {
        // A thin but clearly audible note can have a low mean across all
        // midrange bands. Keep the break as long as the mix is still there.
        if frame.level < 0.045 || frame.spectrum[14..].iter().all(|band| *band < 0.10) {
            // Silence is no break. A short one changes nothing, and after a long one it is another song.
            self.hush += dt;
            self.back = 0.0;
            if self.hush > 3.0 {
                *self = Self::default();
            }
            return false;
        }
        self.hush = 0.0;
        // The first fourteen bands span roughly 40–145 Hz. A narrow bass
        // note still counts when there is little on either side of it.
        let low = (frame.spectrum[..14].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / 14.0).sqrt();
        let known = self.full;
        self.weigh(low, dt);
        self.usual *= (-dt / 24.0).exp();
        self.since += dt;
        self.home += dt;
        let beat = Self::beat(frame);
        let least = (self.full - 0.11).max(0.19);
        self.there = low > least;
        // Where everything gets quieter at once, somebody turned it down, stopped it or went to another place.
        let top = f64::from(frame.spectrum[14..].iter().copied().fold(0.0, f32::max));
        self.top += (top - self.top) * ease(dt, if top > self.top { 0.05 } else { 3.0 });
        let carries_on = top > 0.75 * self.top;
        let rise = low - self.floor;
        // Where only a part of the bass had left, an accent is soon as strong as that. Then all of it has to come back.
        let whole = self.there && (self.floor < 0.38 || low > known - 0.05);
        // A downbeat can start with a sharp attack and settle below its
        // peak before the next picture. Confirm the body of the note at
        // a lower threshold, on a separate observation.
        if self.back > 0.0 && rise > 0.08 && low > (least - 0.15).max(0.16) && self.back < 0.25 {
            self.reached |= whole;
            if self.back >= 0.060 && self.reached {
                self.rested(beat, true);
                return true;
            }
            self.back += dt;
            self.quiet += dt;
            self.loud += if self.there { dt } else { 0.0 };
            return false;
        }
        self.back = 0.0;
        let attack = frame.hits.low.max(frame.hits.bass);
        // Far more bass than the song ever had needs no long wait.
        // It may take a few pictures to rise, and the first of them ended the rest already.
        self.ended[1] += dt;
        let rest = if self.quiet == 0.0 && self.ended[1] < 0.06 { self.ended[0] } else { self.quiet };
        let more = low > known + 0.20 && rise > 0.28 && rest >= 1.6 * self.usual.max(0.6);
        if more {
            self.quiet = rest;
        }
        let missed = self.quiet >= self.patience(beat) && !self.is_early(beat) || more;
        if self.there && !self.began {
            self.began = true;
            if !missed {
                self.home = 0.0;
            }
        }
        if missed && self.loud <= 0.5 * beat && low > (least - 0.15).max(0.255) && rise > 0.14 && (attack > 0.28 || rise > 0.28) {
            (self.back, self.reached) = (dt, whole);
        } else if !self.there {
            // A pickup can lead the bass drum by a fraction of a beat.
            if self.quiet == 0.0 {
                self.floor = low;
            }
            // The floor is how low the bass was, so it is quick to fall. A soft first note must not lift it: the kick
            // right after it would hardly rise above that, and a slow screen sees that kick only once.
            let patience = self.patience(beat);
            self.floor += (low - self.floor) * ease(dt, if low > self.floor { patience } else { 0.18 });
            if carries_on {
                self.quiet += dt;
            }
            self.loud = 0.0;
            // What came back was one kick and nothing more, so the wait goes on.
            if self.quiet > Self::LONGEST && self.home - self.quiet < beat {
                if let Some([quiet, home]) = self.before.take() {
                    self.quiet = quiet + self.home;
                    self.home = home + self.quiet;
                    self.since = self.home;
                }
            }
        } else {
            // One stray hit does not end a long wait. A groove does.
            self.loud += dt;
            if !missed || self.loud > 0.5 * beat {
                self.rested(beat, false);
            }
        }
        false
    }
}

/// The deepest octave can return under a sustained chord or voice. Track its
/// peaks separately from the wider bass average that decides chapter changes.
#[derive(Default)]
struct Entry {
    // Peaks in tenths of a second, newest first. Leave the attack itself out
    // of the comparison, even when a slow screen sees it over two pictures.
    peaks: [f64; 14],
    elapsed: f64,
    full: f64,
    valley: f64,
    level: f64,
    attack: f64,
    kick: f64,
    since: f64,
    interval: f64,
    pending: f64,
    bright: f64,
    loud: f64,
}

impl Entry {
    fn read(&mut self, frame: &Frame, level: f64, dt: f64) -> (bool, f64) {
        let bands = &frame.spectrum[..9];
        let peak = bands.iter().copied().fold(0.0, f32::max);
        let deep = f64::from(peak * 0.7 + bands.iter().sum::<f32>() / 30.0);
        self.elapsed += dt;
        if self.elapsed >= 0.1 {
            self.peaks.rotate_right(1);
            self.peaks[0] = 0.0;
            self.elapsed -= 0.1;
        }
        let before = self.peaks[2..].iter().copied().fold(0.0, f64::max);
        self.peaks[0] = self.peaks[0].max(deep);
        self.full = deep.max(self.full - dt * 0.008);
        self.kick = frame.hits.low.max(self.kick - dt * 2.0);
        let rise = deep - self.valley;
        let cut = self.level < 0.085 && self.valley < 0.10 && rise > 0.26 && deep > 0.39 && frame.hits.low > 0.20;
        self.valley = deep.min(self.valley + dt * 0.23);
        self.level = level.min(self.level + dt * 0.35);
        // A low piano key can be as loud as a kick. A nearly pure tone alone
        // should still move the stage, without throwing it into a drop.
        let drums = frame.tonal < 0.88;
        self.attack = rise.max(self.attack - dt * 0.4);
        let body = !frame.knows_hits || (deep > 0.44 && self.attack > 0.18 && drums);
        let strong = deep > 0.60 && deep > self.full - 0.16 && rise > 0.18;
        let soft = deep > 0.47 && self.full < 0.66 && deep > self.full - 0.08 && level > 0.44 && (self.kick > 0.4 || frame.hits.bass > 0.2) && rise > 0.12;
        // A chorus can open out above an unbroken bass line.
        let top = f64::from(frame.spectrum[40..].iter().sum::<f32>()) / 24.0;
        let chorus = before > 0.48 && deep > 0.58 && top > self.bright + 0.17 && level > self.loud + 0.14 && level > 0.52;
        self.bright = top.max(self.bright - dt * 0.075);
        self.loud = level.max(self.loud - dt * 0.12);
        let punch = self.valley < 0.10 && deep > 0.68 && self.kick > 0.55;
        let entrance = drums && (cut || punch || chorus || (strong || soft) && deep > before + 0.105);
        self.since += dt;
        let mut weight = 0.0;
        if entrance && self.since > 1.0 && self.pending == 0.0 {
            self.pending = dt;
        } else if deep < 0.36 {
            self.pending = 0.0;
        } else if self.pending > 0.0 {
            self.pending += dt;
        }
        if self.pending >= 0.05 {
            self.pending = 0.0;
            // Learn a repeated space between notes even during the hold-off.
            let groove = self.since < 4.5 && (self.since - self.interval).abs() < 0.15 * self.since;
            self.interval = self.since;
            self.since = 0.0;
            if !groove {
                weight = unit(0.18 + 0.42 * rise + 0.2 * self.kick + 0.28 * frame.owed);
            }
        }

        (body, weight)
    }
}

/// Counts in steps of a sixtieth of a second, whatever the screen does, so a slow and a fast one hear the same.
const TICK: f64 = 1.0 / 60.0;

/// What is asked about every low note, and always against the song itself: how deep the lowest octave was in the last
/// 0.3, 1.2 and 5 seconds and how deep it is now, all as a part of the deepest of the last twelve; how often the song
/// leaves such a gap; how loud this is among the last half minute; how much louder it got; how long a bass was owed.
/// And, once it can be known, whether [`Entry`] heard one too.
const ASKED: usize = 9;

/// When it is asked, in ticks after the note began, how much each answer counts and what to take away. Learned from
/// real songs marked by hand, each judged only by what the others taught.
const WEIGHTS: [(usize, [f64; ASKED], f64); 3] = [
    (1, [-2.355, -4.731, 2.544, 3.978, -0.688, 0.636, 2.972, 1.517, 0.0], 3.739 + 0.5),
    (4, [-1.911, -4.916, 2.653, 5.020, -0.710, -0.147, 2.066, 1.369, 0.0], 4.239 + 0.1),
    (10, [-1.694, -2.439, 2.210, 2.653, -0.610, -0.534, 3.633, 0.821, 3.482], 4.034 - 1.5),
];

/// From this strength on the floor goes. Below it somebody may hop.
pub const STRONG: f64 = 0.6;

/// A low note that has just begun.
struct Note {
    age: usize,
    before: [f64; 3],
    full: f64,
    often: f64,
    owed: f64,
    /// The level it rose from, and the loudest and the deepest since.
    level: f64,
    loud: f64,
    deep: f64,
    /// How long the floor had been still, and whether this was told already.
    since: f64,
    told: bool,
}

/// How much the floor should go with a low note: a kick that comes back after a long wait lifts everybody, the same
/// kick a beat later nobody.
struct Impact {
    /// The lowest octave and the level of the last half minute, newest first.
    past: VecDeque<[f64; 2]>,
    /// How long ago each low note of the last 25 seconds began, in ticks, and how long the gap before it was.
    gaps: VecDeque<(usize, f64)>,
    /// How long the lowest octave has been away at each of the last three ticks.
    away: [f64; 3],
    note: Option<Note>,
    /// Ticks since [`Entry`] heard one, and seconds since the floor went and since anything was told.
    entry: usize,
    since: f64,
    told: f64,
    left: f64,
    awake: f64,
}

impl Default for Impact {
    fn default() -> Self {
        Self {
            past: VecDeque::with_capacity(1802),
            gaps: VecDeque::with_capacity(128),
            away: [15.0; 3],
            note: None,
            entry: 9999,
            since: 99.0,
            told: 99.0,
            left: 0.0,
            awake: 0.0,
        }
    }
}

/// What is told about a note: that one begins, or that the one just told is stronger than it seemed.
enum Told {
    Begins(f64),
    Grows(f64),
}

impl Impact {
    /// The strongest of one meter between two moments, in ticks ago.
    fn most(&self, which: usize, from: usize, to: usize) -> f64 {
        self.past.range(from.min(self.past.len())..to.min(self.past.len())).map(|v| v[which]).fold(0.0, f64::max)
    }

    fn read(&mut self, now: [f64; 2], tonal: f64, owed: f64, entry: bool, dt: f64) -> Option<Told> {
        if entry {
            self.entry = 0;
        }
        self.left += dt.min(0.25);
        let mut told = None;
        while self.left > 0.5 * TICK {
            self.left -= TICK;
            told = self.tick(now, tonal, owed).or(told);
        }
        told
    }

    fn tick(&mut self, now: [f64; 2], tonal: f64, owed: f64) -> Option<Told> {
        self.awake += TICK;
        self.since += TICK;
        self.told += TICK;
        self.entry += 1;
        self.gaps.iter_mut().for_each(|gap| gap.0 += 1);
        while self.gaps.front().is_some_and(|gap| gap.0 >= 1500) {
            self.gaps.pop_front();
        }
        self.past.push_front(now);
        self.past.truncate(1801);
        let [sub, level] = now;
        let full = self.most(0, 6, 721).max(0.03);
        let gap = self.away[2];
        let valley = self.past.iter().skip(1).take(5).map(|v| v[0]).fold(f64::INFINITY, f64::min);
        let begins = self.past.len() > 60 && sub > (0.13 * full).max(0.018) && sub > 1.45 * valley + 0.004;
        if begins && self.gaps.back().is_none_or(|last| last.0 > 12) {
            let often = self.gaps.iter().filter(|other| other.1 > 0.75 * gap).count() as f64;
            self.gaps.push_back((0, gap));
            self.note = Some(Note {
                age: 0,
                before: [19, 73, 301].map(|to| (self.most(0, 6, to) / full).min(1.0)),
                full,
                often: (often + 1.0).ln(),
                owed,
                level: self.most(1, 5, 61),
                loud: 0.0,
                deep: 0.0,
                since: self.since,
                told: false,
            });
        }
        let gone = if sub > 0.45 * full { 0.0 } else { self.away[0] };
        self.away = [(gone + TICK).min(15.0), self.away[0], self.away[1]];
        let note = self.note.as_mut()?;
        (note.loud, note.deep) = (note.loud.max(level), note.deep.max(sub));
        let age = note.age;
        note.age += 1;
        let (_, weights, least) = WEIGHTS.iter().find(|(when, ..)| *when == age)?;
        // The lowest key of a piano that plays alone is as deep as a drum, and nothing in it is noise.
        if tonal >= 0.97 || self.awake < 1.65 {
            return None;
        }
        let before = self.past.range((age + 1).min(self.past.len())..);
        let rank = before.clone().filter(|v| v[1] < note.loud).count() as f64 / before.len().max(1) as f64;
        let heard = f64::from(u8::from(self.entry <= age + 12));
        let [a, b, c] = note.before;
        let asked = [a, b, c, (note.deep / note.full).min(1.5), note.often, rank, level - note.level, note.owed, heard];
        let sure = asked.iter().zip(weights).map(|(asked, weight)| asked * weight).sum::<f64>() - least;
        // Right after the floor went only something much stronger moves it again.
        let sure = sure - 3.0 * (1.0 - note.since / 8.0).max(0.0);
        let strong = sure > 0.0 && note.since > 4.0;
        let strength = if strong { (STRONG + 0.1 * sure).min(1.0) } else { (STRONG + 0.2 * sure).min(STRONG - 0.05) };
        if strength < 0.3 || !note.told && !strong && self.told < 1.0 {
            return None;
        }
        if strong {
            self.since = 0.0;
        }
        if note.told {
            return Some(Told::Grows(strength));
        }
        (note.told, self.told) = (true, 0.0);
        Some(Told::Begins(strength))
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
    /// The lowest octave and the level, before anybody's taste made them stronger or softer.
    heard: [f64; 2],
    impact: Impact,
    entry: Entry,
    /// Whether there is a body to what is heard, and how heavy an entry it is.
    entered: (bool, f64),
    since_entry: f64,
    waited: f64,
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
            heard: [0.0; 2],
            impact: Impact::default(),
            entry: Entry::default(),
            entered: (true, 0.0),
            since_entry: 99.0,
            waited: 0.0,
            since_chapter: 0.0,
            awake: 0.0,
            chapters: None,
            calmed: 0.0,
            coming: f64::INFINITY,
        }
    }

    /// What was heard, before the strength somebody chose changes it: that is for the picture, not for what the song did.
    pub fn hear(&mut self, frame: &Frame, level: f64, dt: f64) {
        self.heard = [frame.sub, level];
        self.entered.1 = 0.0;
        // A fast screen must not hear other things than a slow one, so it does not look more often either.
        self.waited += dt;
        if self.waited > 0.75 * TICK {
            self.entered = self.entry.read(frame, level, self.waited);
            self.waited = 0.0;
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
        let beat = BassBreak::beat(frame);
        let (waited, groove) = (self.bass_break.quiet, self.bass_break.is_groove(beat));
        let returns = self.bass_break.read(frame, dt);
        // Whoever stops the music takes no bass away from it.
        if self.bass_break.hush == 0.0 {
            self.floor += (low.max(low_before) - self.floor) * ease(dt, if low > self.floor { 0.5 } else { 3.5 });
        }
        let (body, entry) = self.entered;
        let falls = if due {
            self.since_drop > 5.0
        } else {
            let swell = self.since_drop > 7.0
                && jump > 0.16
                && low > 0.34
                && self.calmed > 0.22
                && (!frame.knows_hits || frame.tension > 0.28)
                && !groove
                && self.bass_break.there;
            ahead > 5.0 && self.awake > 3.0 && body && (swell || returns && self.since_drop > 4.0)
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
        // An impact can lift the room without starting a chapter. A kick after a cut
        // can lead the slower bass reading, so count the two as one entrance.
        frame.slam_age += dt;
        self.since_entry += dt;
        let entry = falls && self.since_entry > 1.0 || entry > 0.0 && self.awake > 1.65 && self.since_entry > 2.5 && ahead > 1.0;
        if entry {
            self.since_entry = 0.0;
        }
        let told = self.impact.read(self.heard, frame.tonal, frame.owed, entry, dt).filter(|_| ahead > 1.0);
        if falls && (due || !frame.knows_hits) && frame.slam_age > 1.0 {
            (frame.slam, frame.slam_age) = (frame.heavy.max(STRONG), 0.0);
        } else {
            match told {
                Some(Told::Begins(strength)) => (frame.slam, frame.slam_age) = (strength, 0.0),
                Some(Told::Grows(strength)) => frame.slam = frame.slam.max(strength),
                None => {}
            }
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
        self.impact = Impact::default();
        (self.entry, self.since_entry) = (Entry::default(), 99.0);
        frame.slam = 0.0;
        frame.slam_age = f64::INFINITY;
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
    fn a_rest_that_comes_round_every_two_or_four_bars_is_a_groove() {
        for fps in [15, 60, 240] {
            for bpm in [90.0, 105.0, 140.0] {
                // So many beats with bass, and then so many without. The first rest may surprise, or the first two when
                // it takes four bars until they come round.
                for (on, off, most) in [(6.0, 2.0, 1), (5.0, 3.0, 1), (13.0, 3.0, 2)] {
                    let (mut story, mut drops) = (Story::new(), vec![]);
                    let mut frame = Frame { signal: true, knows_hits: true, bpm, ..Frame::default() };
                    for i in 0..fps * 60 {
                        let at = i as f64 / fps as f64 % ((on + off) * 60.0 / bpm);
                        let gone = at >= on * 60.0 / bpm;
                        frame.spectrum.fill(0.34);
                        frame.level = 0.55;
                        frame.spectrum[..14].fill(if gone { 0.12 } else { 0.56 });
                        frame.hits.bass = if at < 0.1 { 0.85 } else { 0.0 };
                        let before = frame.drop;
                        story.update(&mut frame, 1.0 / fps as f64);
                        if frame.drop > before + 0.25 {
                            drops.push(i as f64 / fps as f64);
                        }
                    }
                    assert!(drops.len() <= most, "{fps} fps, {bpm}, {on} and {off}: {drops:?}");
                }
            }
        }
    }

    #[test]
    fn an_accent_is_no_return_where_half_of_the_bass_stayed() {
        for fps in [24, 60, 144] {
            let drops = changes(fps, |t, frame| {
                let kick = (-(t % 0.5) * 9.0).exp();
                frame.hits.low = kick;
                let strong = if !(5.0..10.0).contains(&t) {
                    0.22
                } else if (8.0..8.5).contains(&t) {
                    0.14
                } else {
                    0.0
                };
                0.50 + strong * kick as f32
            });
            assert!(drops.len() == 1 && (10.0..10.2).contains(&drops[0]), "{fps} fps: {drops:?}");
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
    fn a_long_break_does_not_hide_a_shorter_one() {
        for fps in [15, 24, 60, 120, 180, 240] {
            let mut story = Story::new();
            let mut frame = Frame { signal: true, knows_hits: true, bpm: 120.0, ..Frame::default() };
            let mut drops = vec![];
            for i in 0..fps * 26 {
                let t = i as f64 / fps as f64;
                let gone = (5.0..13.0).contains(&t) || (19.0..20.5).contains(&t);
                frame.spectrum.fill(0.32);
                frame.level = 0.5;
                frame.hits.bass = if gone { 0.0 } else { 0.7 };
                frame.spectrum[..14].fill(if gone { 0.10 } else { 0.55 });
                let before = frame.drop;
                story.update(&mut frame, 1.0 / fps as f64);
                if frame.drop > before + 0.25 {
                    drops.push(t);
                }
            }
            assert!(drops.len() == 2 && (13.0..13.2).contains(&drops[0]) && (20.5..20.7).contains(&drops[1]), "{fps} fps: {drops:?}");
        }
    }

    #[test]
    fn a_soft_pickup_or_a_pad_is_not_the_bass_that_was_missed() {
        for fps in [24, 60, 144] {
            for soft in [0.40, 0.48] {
                // Four soft kicks, one on every beat, or one low note that is held: neither is what the song had before.
                let kicks = changes(fps, |t, frame| {
                    let kick = (-(t % 0.5) * 9.0).exp();
                    let (gone, pickup) = ((5.0..10.0).contains(&t), (8.0..10.0).contains(&t));
                    frame.hits.low = if !gone || pickup { kick } else { 0.0 };
                    if !gone {
                        0.52 + 0.18 * kick as f32
                    } else if pickup {
                        0.12 + (soft - 0.12) * kick as f32
                    } else {
                        0.0
                    }
                });
                let held = changes(fps, |t, frame| {
                    let kick = (-(t % 0.5) * 9.0).exp();
                    let gone = (5.0..10.0).contains(&t);
                    frame.hits.low = if gone { 0.0 } else { kick };
                    if gone {
                        soft
                    } else {
                        0.52 + 0.18 * kick as f32
                    }
                });
                for drops in [kicks, held] {
                    assert!(drops.len() == 1 && (10.0..10.2).contains(&drops[0]), "{fps} fps, {soft}: {drops:?}");
                }
            }
        }
    }

    #[test]
    fn a_pause_is_no_break_and_a_short_silence_ends_none() {
        for fps in [24, 60, 144] {
            for (hush, returns) in [((6.0, 11.0), None), ((6.0, 6.8), None), ((9.5, 10.0), Some(10.0))] {
                let drops = changes(fps, |t, frame| {
                    let still = (hush.0..hush.1).contains(&t);
                    let gone = still || returns.is_some() && (5.0..10.0).contains(&t);
                    if still {
                        frame.spectrum.fill(0.0);
                        frame.level = 0.0;
                    }
                    frame.hits.bass = if gone { 0.0 } else { 0.7 };
                    if gone {
                        0.0
                    } else {
                        0.6
                    }
                });
                let right = match returns {
                    None => drops.is_empty(),
                    Some(at) => drops.len() == 1 && (at..at + 0.2).contains(&drops[0]),
                };
                assert!(right, "{fps} fps, {hush:?}: {drops:?}");
            }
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
