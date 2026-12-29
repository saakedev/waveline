//! Decides when the scene and its skin change by listening to how the song is built. It changes on musical moments,
//! keeps a distance between changes, waits out a build-up, and walks through a shuffled bag so that nothing comes back
//! too soon.

use stage::frame::ease;
use stage::Frame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Slow,
    Steady,
    Quick,
}

impl Pace {
    pub const ALL: [(Self, &'static str); 3] = [(Self::Slow, "Slow"), (Self::Steady, "Steady"), (Self::Quick, "Quick")];

    /// The shortest and the longest a scene stays, in seconds.
    pub fn bounds(self) -> (f64, f64) {
        match self {
            Self::Slow => (70.0, 240.0),
            Self::Steady => (40.0, 150.0),
            Self::Quick => (20.0, 75.0),
        }
    }
}

#[derive(Clone)]
pub struct Spec {
    pub id: &'static str,
    pub energy: [f64; 2],
    pub mood: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Scene(&'static str),
    /// The scene stays and is dressed anew.
    Look,
}

/// How often the next scene ignores the energy of the song.
const SURPRISE: f64 = 0.2;
const NO_BEAT: f64 = 8.0;
const SILENCE: f64 = 6.0;
/// How long a new song counts as a moment to change.
const NEW_SONG: f64 = 25.0;

/// Hands the scenes out in a shuffled order. What was seen lately stays out of it.
struct Bag {
    all: Vec<&'static str>,
    left: Vec<&'static str>,
    recent: Vec<&'static str>,
}

impl Bag {
    fn seen(&mut self, id: &'static str) {
        let keep = match self.all.len() {
            0 | 1 => 0,
            3 => 2,
            many => (many * 3 / 5).clamp(1, many - 1),
        };
        self.recent.retain(|other| *other != id);
        self.recent.push(id);
        let over = self.recent.len().saturating_sub(keep);
        self.recent.drain(..over);
        self.left.retain(|other| *other != id);
    }

    fn choices(&mut self, now: &str, chance: &mut dyn FnMut() -> f64) -> Vec<&'static str> {
        if self.left.is_empty() {
            let others = || self.all.iter().copied().filter(|id| *id != now);
            self.left = others().filter(|id| !self.recent.contains(id)).collect();
            if self.left.is_empty() {
                self.left = others().collect();
            }
            for i in (1..self.left.len()).rev() {
                self.left.swap(i, pick(chance, i + 1));
            }
        }
        self.left.iter().copied().filter(|id| *id != now || self.left.len() == 1).collect()
    }
}

/// One of `count`, by chance.
pub(crate) fn pick(chance: &mut dyn FnMut() -> f64, count: usize) -> usize {
    ((chance() * count as f64) as usize).min(count.saturating_sub(1))
}

pub struct Director {
    scenes: Vec<Spec>,
    bag: Bag,
    now: &'static str,
    pace: Pace,
    pub held: bool,
    /// Drop, chapters and beats of the picture before. Nothing before the first one.
    before: Option<(f64, i64, i64)>,
    tension: f64,
    energy: f64,
    short: f64,
    long: f64,
    since_beat: f64,
    silent: f64,
    quiet: f64,
    since_scene: f64,
    since_look: f64,
    scenes_since_look: u32,
    /// Seconds since another song began, until that no longer counts.
    new_song: Option<f64>,
}

impl Director {
    pub fn new(scenes: Vec<Spec>, now: &'static str, pace: Pace) -> Self {
        let all = scenes.iter().map(|scene| scene.id).collect();
        let mut bag = Bag { all, left: vec![], recent: vec![] };
        bag.seen(now);
        Self {
            scenes,
            bag,
            now,
            pace,
            held: false,
            before: None,
            tension: 0.0,
            energy: 0.45,
            short: 0.0,
            long: 0.0,
            since_beat: 0.0,
            silent: 0.0,
            quiet: 0.0,
            since_scene: 0.0,
            since_look: 0.0,
            scenes_since_look: 0,
            new_song: None,
        }
    }

    pub fn set_pace(&mut self, pace: Pace) {
        self.pace = pace;
    }

    pub fn song_changed(&mut self) {
        self.new_song = Some(0.0);
    }

    /// Another scene, right now.
    pub fn skip(&mut self, chance: &mut dyn FnMut() -> f64) -> &'static str {
        let choices = self.bag.choices(self.now, chance);
        let next = if choices.is_empty() {
            self.now
        } else if chance() < SURPRISE {
            choices[pick(chance, choices.len())]
        } else {
            let mood = self.scenes.iter().find(|scene| scene.id == self.now).map_or(&[][..], |scene| scene.mood);
            let weigh = |id: &&'static str| {
                let Some(scene) = self.scenes.iter().find(|scene| scene.id == *id) else { return 0.0 };
                let [low, high] = scene.energy;
                let off = (low - self.energy).max(self.energy - high).max(0.0);
                // Another mood makes the cut feel fresh when both fit the music equally well.
                let alike = scene.mood.iter().any(|tag| mood.contains(tag));
                (1.0 - off * 2.4).max(0.08).powi(3) * if alike { 0.8 } else { 1.0 }
            };
            let weights: Vec<f64> = choices.iter().map(weigh).collect();
            let mut aim = chance() * weights.iter().sum::<f64>();
            let at = weights.iter().position(|weight| {
                aim -= weight;
                aim <= 0.0
            });
            choices[at.unwrap_or(choices.len() - 1)]
        };
        self.now = next;
        self.bag.seen(next);
        self.since_scene = 0.0;
        self.scenes_since_look += 1;
        self.new_song = None;
        next
    }

    pub fn update(&mut self, frame: &Frame, dt: f64, chance: &mut dyn FnMut() -> f64) -> Option<Change> {
        if dt.is_nan() || dt <= 0.0 {
            return None;
        }
        let dt = dt.min(10.0);
        let Some((drop, chapters, beats)) = self.before.replace((frame.drop, frame.chapters, frame.beats)) else {
            self.tension = frame.tension;
            self.energy = frame.energy.clamp(0.0, 1.0);
            self.short = frame.level;
            self.long = frame.level.max(0.05);
            return None;
        };
        // The story is followed in silence too, so that nothing old fires when the music comes back.
        let dropped = frame.drop >= 0.5 && frame.drop - drop >= 0.35;
        let chapter = frame.chapters > chapters;
        let beat = frame.beats > beats;
        let phrase = beat && frame.beats > 0 && frame.beats.div_euclid(16) > beats.div_euclid(16);
        self.tension += (frame.tension - self.tension) * ease(dt, 1.2);

        // An empty room keeps the scene it has.
        let sounds = frame.signal && frame.rest < 0.85;
        self.silent = if sounds && frame.level < 0.004 { self.silent + dt } else { 0.0 };
        if !sounds || self.silent >= SILENCE {
            return None;
        }
        self.since_scene += dt;
        self.since_look += dt;
        self.since_beat = if frame.beats == beats { self.since_beat + dt } else { 0.0 };
        self.new_song = self.new_song.map(|age| age + dt).filter(|age| *age <= NEW_SONG);
        self.energy += (frame.energy.clamp(0.0, 1.0) - self.energy) * ease(dt, 8.0);
        self.short += (frame.level - self.short) * ease(dt, 0.6);
        self.long += (frame.level - self.long) * ease(dt, 10.0);
        self.quiet = if frame.level < 0.04 { self.quiet + dt } else { 0.0 };

        // Tension that has not fallen back yet means that the drop is still to come.
        let building = frame.tension > 0.35 && frame.tension >= self.tension - 0.02;
        let hush = self.since_beat >= NO_BEAT && (self.quiet >= 0.35 || (self.short <= 0.28 && self.long > 0.08 && self.short < self.long * 0.65));
        let moment = chapter || phrase || hush || self.new_song.is_some();
        if self.held {
            return None;
        }
        let (shortest, longest) = self.pace.bounds();
        if self.scenes.len() > 1 && self.since_scene >= shortest && (dropped || self.since_scene >= longest || (!building && moment)) {
            return Some(Change::Scene(self.skip(chance)));
        }

        // A skin stays longer than a scene, and never changes in the same moment.
        let least = (shortest * 2.2).max(95.0);
        let most = (longest * 2.2).max(least + 60.0);
        let gap = (shortest * 0.3).clamp(8.0, 20.0);
        if self.since_look < least || self.since_scene < gap || (self.scenes_since_look < 2 && self.since_look < most) {
            return None;
        }
        if dropped || self.since_look >= most || (!building && moment) {
            self.since_look = 0.0;
            self.scenes_since_look = 0;
            return Some(Change::Look);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENES: [Spec; 8] = [
        Spec { id: "ember", energy: [0.0, 0.35], mood: &["warm", "calm"] },
        Spec { id: "mist", energy: [0.0, 0.4], mood: &["cool", "calm"] },
        Spec { id: "silk", energy: [0.2, 0.55], mood: &["warm", "flow"] },
        Spec { id: "horizon", energy: [0.3, 0.65], mood: &["wide", "flow"] },
        Spec { id: "pulse", energy: [0.5, 0.85], mood: &["sharp", "drive"] },
        Spec { id: "storm", energy: [0.6, 1.0], mood: &["heavy", "drive"] },
        Spec { id: "glass", energy: [0.35, 0.75], mood: &["bright", "crisp"] },
        Spec { id: "flare", energy: [0.65, 1.0], mood: &["hot", "peak"] },
    ];

    fn chance(seed: u32) -> impl FnMut() -> f64 {
        let mut state = seed;
        move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(state) / 4_294_967_296.0
        }
    }

    fn playing() -> Frame {
        Frame { signal: true, level: 0.45, energy: 0.45, rest: 0.0, bpm: 120.0, ..Frame::default() }
    }

    fn director(pace: Pace) -> Director {
        Director::new(SCENES.to_vec(), "ember", pace)
    }

    #[test]
    fn two_hours_of_music() {
        const DT: f64 = 0.25;
        let (mut director, mut chance) = (director(Pace::Steady), chance(42));
        let mut frame = playing();
        let (mut scenes, mut looks): (Vec<(f64, &str)>, Vec<f64>) = (vec![], vec![]);
        for step in 0..=(7200.0 / DT) as i64 {
            let now = step as f64 * DT;
            let arc = 0.5 + 0.45 * (now / 900.0 * std::f64::consts::TAU).sin();
            let cycle = now % 95.0;
            frame.beats = (now * 2.0) as i64;
            frame.tension = if (78.0..90.0).contains(&cycle) { ((cycle - 78.0) / 10.0).min(0.95) } else { frame.tension * (-DT / 0.8).exp() };
            frame.drop *= (-DT / 2.6).exp();
            if (cycle - 90.0).abs() < DT / 2.0 {
                frame.drop = 1.0;
                frame.chapters += 1;
            }
            (frame.energy, frame.level) = (arc, (0.2 + arc * 0.65).min(1.0));
            match director.update(&frame, DT, &mut chance) {
                Some(Change::Scene(id)) => scenes.push((now, id)),
                Some(Change::Look) => looks.push(now),
                None => {}
            }
        }
        assert!(scenes.len() >= 45, "{} scenes", scenes.len());
        assert!(!looks.is_empty());
        for pair in scenes.windows(2) {
            let gap = pair[1].0 - pair[0].0;
            assert!((40.0..=150.5).contains(&gap), "a scene stayed {gap} s");
        }
        for run in scenes.windows(5) {
            assert!(run[1..].iter().all(|(_, id)| *id != run[0].1), "{} came back too soon", run[0].1);
        }
        assert!(looks.iter().all(|look| scenes.iter().all(|(scene, _)| (look - scene).abs() >= 0.25)));
    }

    #[test]
    fn waits_for_the_drop() {
        let (mut director, mut chance) = (director(Pace::Quick), chance(7));
        let mut frame = playing();
        for i in 0..200 {
            // The build-up goes on long after the scene may change, and phrases end in the middle of it.
            frame.tension = (f64::from(i) / 200.0).min(0.95) + 0.4;
            frame.beats += 1;
            assert_eq!(director.update(&frame, 0.3, &mut chance), None);
        }
        (frame.drop, frame.tension) = (1.0, 0.3);
        assert!(matches!(director.update(&frame, 0.1, &mut chance), Some(Change::Scene(_))));
    }

    #[test]
    fn silence_and_a_held_picture_change_nothing() {
        let (mut quiet, mut held, mut chance) = (director(Pace::Quick), director(Pace::Quick), chance(3));
        held.held = true;
        let mut frame = playing();
        for i in 0..4000 {
            frame.beats = i;
            assert_eq!(held.update(&frame, 0.25, &mut chance), None);
            assert_eq!(quiet.update(&Frame { level: 0.0, ..frame.clone() }, 0.25, &mut chance), None);
        }
    }

    #[test]
    fn a_new_song_is_a_moment() {
        let (mut director, mut chance) = (director(Pace::Slow), chance(5));
        let frame = playing();
        for _ in 0..80 {
            assert_eq!(director.update(&frame, 1.0, &mut chance), None);
        }
        director.song_changed();
        assert!(matches!(director.update(&frame, 1.0, &mut chance), Some(Change::Scene(_))));
    }

    #[test]
    fn energy_leads_the_choice() {
        let mut chance = chance(11);
        let mut fits = 0;
        for _ in 0..200 {
            let mut director = director(Pace::Steady);
            director.energy = 0.95;
            fits += i32::from(["storm", "flare", "pulse"].contains(&director.skip(&mut chance)));
        }
        assert!(fits > 130, "{fits} of 200");
    }
}
