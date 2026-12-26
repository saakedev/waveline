//! What was struck, and when: kicks, snares and claps, hats, bass notes, and notes of the tune. Each is heard by where in
//! the sound it begins, and by how: a drum begins everywhere at once, a note only at its own pitches.

/// What can be told apart, lowest first.
pub const KICK: usize = 0;
pub const SNARE: usize = 1;
pub const HAT: usize = 2;
pub const BASS: usize = 3;
pub const TUNE: usize = 4;
pub const KINDS: usize = 5;

/// Pieces of the sound between two pitches, three to an octave.
const MOST: usize = 28;
/// How many steps back it is compared with: long enough for the start of a sound to show, short enough to be exact.
const BACK: usize = 3;
const LATELY: usize = 10;
const CROWD: usize = 7;
/// Half tones that are listened to for notes, and how many looks back they are compared with.
const TONES: usize = 48;
const EARLIER: usize = 5;

/// Listens for one kind: how strong it usually is, and whether it is just beginning.
#[derive(Clone, Copy, Default)]
struct Kind {
    /// The strongest of the last few seconds.
    best: f64,
    usual: f64,
    since: f64,
    held: bool,
}

/// What a kind needs to count as struck.
struct Need {
    /// Never less than this.
    least: f64,
    /// A part of the strongest lately.
    part: f64,
    /// So many times what is usual.
    over: f64,
    /// Seconds from one to the next.
    apart: f64,
}

impl Kind {
    /// How hard it was struck just now, 0 to 1, if it was.
    fn push(&mut self, value: f64, need: &Need, step: f64) -> Option<f64> {
        self.since += step;
        self.best = value.max(self.best * (-step / 6.0).exp());
        let enough = need.least.max(self.best * need.part).max(self.usual * need.over);
        self.usual += (value - self.usual) * (1.0 - (-step / 0.6).exp());
        let struck = value > enough && !self.held && self.since > need.apart;
        // Once it has begun it has to let go before it can begin again.
        self.held = struck || self.held && value > enough * 0.6;
        if struck {
            self.since = 0.0;
        }
        struck.then(|| (value / self.best.max(need.least)).sqrt().clamp(0.0, 1.0))
    }
}

/// Notes, by the half tones that rise while the rest stays.
struct Notes {
    /// The bins of the look where every half tone begins.
    edges: Vec<f64>,
    past: [[f32; TONES]; EARLIER + 1],
    at: usize,
}

impl Notes {
    fn new(lowest: f64, highest: f64, each: f64) -> Self {
        let count = (((highest / lowest).log2() * 12.0) as usize).min(TONES);
        let edges = (0..=count).map(|tone| lowest * ((tone as f64 - 0.5) / 12.0).exp2() / each).collect();
        Self { edges, past: [[0.0; TONES]; EARLIER + 1], at: 0 }
    }

    /// How much two or three pitches rise over what everything does.
    fn push(&mut self, strong: &[f32], gain: f64) -> f64 {
        let count = self.edges.len() - 1;
        let mut now = [0.0f32; TONES];
        for (to, pair) in now.iter_mut().zip(self.edges.windows(2)) {
            let (from, until) = (pair[0].floor() as usize, (pair[1].ceil() as usize).max(pair[0].floor() as usize + 1));
            let most = strong[from..until].iter().copied().fold(0.0f32, f32::max);
            *to = (most * gain as f32).ln_1p();
        }
        let then = &self.past[(self.at + 1) % (EARLIER + 1)];
        let mut rise = [0.0f32; TONES];
        for i in 0..count {
            // A voice that wavers moves to the half tone beside it, and that is no new note.
            let before = then[i.saturating_sub(1)..(i + 2).min(count)].iter().copied().fold(0.0f32, f32::max);
            rise[i] = now[i] - before;
        }
        self.past[self.at] = now;
        self.at = (self.at + 1) % (EARLIER + 1);
        let rise = &mut rise[..count];
        rise.sort_unstable_by(f32::total_cmp);
        let top = rise[count - 3..].iter().sum::<f32>() / 3.0;
        f64::from((top - rise[count / 2].max(0.0)).max(0.0))
    }
}

pub struct Strikes {
    /// The bins of the short look where every piece begins.
    edges: Vec<usize>,
    hertz: Vec<f64>,
    /// Hertz between two bins of the short look, and of the shortest.
    each: f64,
    snap: f64,
    /// The strongest every piece was lately.
    peaks: [f32; MOST],
    past: [[f32; MOST]; BACK + 1],
    at: usize,
    /// How strong the lowest, the upper and the highest part were in the last few steps.
    sums: [[f64; LATELY]; 4],
    /// What sounded where a snare does, a few steps back.
    crowd: [Vec<f32>; CROWD],
    kinds: [Kind; KINDS],
    bass: Notes,
    tune: Notes,
    /// How much of everything is beginning.
    pub begins: f64,
    values: [f64; KINDS],
}

impl Strikes {
    /// How many hertz lie between two bins of the short look, the long one and the deep one.
    pub fn new([each, long, deep, snap]: [f64; 4], bins: usize) -> Self {
        let mut edges: Vec<usize> = vec![];
        for third in 0.. {
            let hertz = 40.0 * (f64::from(third) / 3.0).exp2();
            let at = (hertz / each).round().max(1.0) as usize;
            if at >= bins || hertz > 16_500.0 || edges.len() > MOST {
                break;
            }
            if edges.last().is_none_or(|last| at > *last) {
                edges.push(at);
            }
        }
        Self {
            hertz: edges.windows(2).map(|pair| (pair[0] + pair[1]) as f64 / 2.0 * each).collect(),
            each,
            snap,
            edges,
            peaks: [0.0; MOST],
            past: [[0.0; MOST]; BACK + 1],
            at: 0,
            sums: [[0.0; LATELY]; 4],
            crowd: std::array::from_fn(|_| vec![0.0; (5500.0 / each) as usize - (1500.0 / each) as usize]),
            kinds: [Kind::default(); KINDS],
            bass: Notes::new(80.0, 350.0, deep),
            tune: Notes::new(550.0, 5500.0, long),
            begins: 0.0,
            values: [0.0; KINDS],
        }
    }

    pub fn forget(&mut self) {
        (self.past, self.peaks, self.sums) = ([[0.0; MOST]; BACK + 1], [0.0; MOST], [[0.0; LATELY]; 4]);
        self.kinds = [Kind::default(); KINDS];
    }

    /// One step of the short look, made as loud as music usually is by `gain`. What was struck, and how hard.
    pub fn push(&mut self, strong: &[f32], snap: &[f32], gain: f64, step: f64) -> [Option<f64>; KINDS] {
        let count = self.hertz.len();
        let then = self.past[(self.at + 1) % (BACK + 1)];
        let mut now = [0.0f32; MOST];
        let fade = (-step / 8.0).exp() as f32;
        for i in 0..count {
            let bins = &strong[self.edges[i]..self.edges[i + 1]];
            let power = (bins.iter().map(|value| value * value).sum::<f32>() / bins.len() as f32).sqrt() * gain as f32;
            self.peaks[i] = power.max(self.peaks[i] * fade);
            // Next to the strongest it was lately, so that a soft hat counts as much as a loud bass.
            now[i] = (power / self.peaks[i].max(0.0006) * 14.0).ln_1p();
        }
        self.past[self.at] = now;
        self.at = (self.at + 1) % (BACK + 1);
        let mut rise = [0.0f64; MOST];
        for i in 0..count {
            // What only moves into the piece beside it does not begin.
            let near = if self.hertz[i] < 200.0 { i..i + 1 } else { i.saturating_sub(1)..(i + 2).min(count) };
            let before = then[near].iter().copied().fold(0.0f32, f32::max);
            rise[i] = f64::from((now[i] - before).max(0.0));
        }
        // How much rises between two pitches, and in how many of the pieces there.
        let part = |from: f64, to: f64| {
            let (mut sum, mut wide, mut all) = (0.0, 0.0, 0.0f64);
            for (hertz, rise) in self.hertz.iter().zip(&rise) {
                if (from..to).contains(hertz) {
                    sum += rise;
                    wide += (rise / 0.3).min(1.0);
                    all += 1.0;
                }
            }
            (sum / all.max(1.0), wide / all.max(1.0))
        };
        let (body, _) = part(125.0, 420.0);
        let (middle, _) = part(420.0, 1600.0);
        let (upper, _) = part(1600.0, 6500.0);
        let (air, _) = part(6500.0, 16_500.0);
        // Drums are the strongest thing where they are, so there it counts how much is added and not how many times more.
        let sum = |look: &[f32], each: f64, from: f64, to: f64| {
            let bins = &look[((from / each).round() as usize).max(1)..((to / each).round() as usize).min(look.len())];
            bins.iter().map(|value| f64::from(value * value)).sum::<f64>().sqrt() * gain
        };
        let hiss = sum(snap, self.snap, 7000.0, 16_000.0);
        let sums = [sum(strong, self.each, 35.0, 125.0), sum(snap, self.snap, 1500.0, 5500.0), hiss, hiss];
        // How many steps it has to stay to count: a kick clicks where a snare sounds, but only for a moment.
        let stays = [1, 3, 3, 1];
        let added: [f64; 4] = std::array::from_fn(|i| {
            let past = &mut self.sums[i];
            past.rotate_left(1);
            past[LATELY - 1] = sums[i];
            let least = |part: &[f64]| part.iter().copied().fold(f64::INFINITY, f64::min);
            let (before, since) = past.split_at(LATELY - stays[i]);
            (least(since) - least(&before[before.len() - 6..])).max(0.0)
        });
        self.begins = part(35.0, 125.0).0 + body * 0.6 + middle * 0.6 + upper * 0.6 + air * 0.4;
        // A snare is noise, all pitches alike. A voice has its own pitches and little between them.
        let from = (1500.0 / self.each) as usize;
        let width = self.crowd[0].len();
        self.crowd.rotate_left(1);
        for (to, value) in self.crowd[CROWD - 1].iter_mut().zip(&strong[from..from + width]) {
            *to = value * value;
        }
        let (then, now) = (&self.crowd[0], &self.crowd[CROWD - 1]);
        let mean = now.iter().zip(then).map(|(now, then)| (now - then).max(0.0)).sum::<f32>() / width as f32;
        let logs = now.iter().zip(then).map(|(now, then)| ((now - then).max(0.0) / mean.max(1e-20)).max(0.02).ln()).sum::<f32>() / width as f32;
        let even = ((f64::from(logs.exp()) - 0.12) / 0.2).clamp(0.0, 1.0);
        let bass = self.values[BASS];
        let tune = self.values[TUNE];
        let kick = added[0] * 4.0;
        // A hat reaches down to where a snare is, and a kick clicks there.
        let snare = (added[1] - added[2] * 0.28).max(0.0) * 4.0 * even;
        self.values = [kick, snare, added[3] * 4.0, bass, tune];
        let needs = [
            Need { least: 0.12, part: 0.3, over: 4.0, apart: 0.1 },
            Need { least: 0.018, part: 0.16, over: 1.6, apart: 0.08 },
            Need { least: 0.04, part: 0.08, over: 1.3, apart: 0.055 },
        ];
        let mut struck = [None; KINDS];
        for (kind, need) in needs.iter().enumerate() {
            struck[kind] = self.kinds[kind].push(self.values[kind], need, step);
        }
        struck
    }

    /// Notes are heard in the looks that know their pitch: a bass note, and one of the tune.
    pub fn notes(&mut self, long: &[f32], deep: &[f32], gain: f64, step: f64) -> [Option<f64>; 2] {
        self.values[BASS] = self.bass.push(deep, gain * 1500.0);
        self.values[TUNE] = self.tune.push(long, gain * 60.0);
        let needs = [Need { least: 0.3, part: 0.4, over: 1.4, apart: 0.1 }, Need { least: 0.3, part: 0.5, over: 1.8, apart: 0.1 }];
        [BASS, TUNE].map(|kind| self.kinds[kind].push(self.values[kind], &needs[kind - BASS], step))
    }
}
