//! What was struck, and when: kicks, snares and claps, hats, bass notes, and notes of the tune. A drum begins everywhere
//! at once and a note only at its own pitches, but a snare has a body like a bass note and hisses like a hat. So nobody
//! decides alone: a small table of weights sees all of it at once and says what it was. The table is worked out from a
//! thousand pieces with known answers, made in `bench/src/hear/teach.rs`.

use super::within;
use std::ops::Range;

/// What can be told apart, lowest first.
pub const KICK: usize = 0;
pub const SNARE: usize = 1;
pub const HAT: usize = 2;
pub const BASS: usize = 3;
pub const TUNE: usize = 4;
pub const KINDS: usize = 5;

/// Pieces of the sound between two pitches, three to an octave, in the short look.
const MOST: usize = 28;
/// Where the pieces of the shortest look end, in bins.
const SNAPS: [usize; 13] = [1, 2, 3, 5, 7, 10, 14, 19, 26, 35, 47, 63, 86];
/// How many hertz lay between two bins of the short look and of the shortest when all of this was learnt.
const LEARNT: [f64; 2] = [46.875, 187.5];
const SNAP: usize = SNAPS.len() - 1;
/// How many steps are remembered.
const PAST: usize = 16;
/// Half tones that are listened to for notes, and how many looks back they are compared with.
const TONES: usize = 48;
const EARLIER: usize = 5;
/// What is known of the notes of one kind at one moment.
const NOTED: usize = 8;
/// Everything that is weighed.
pub const FELT: usize = MOST * 4 + SNAP * 3 + 2 * NOTED * 3;

/// Listens for one kind: how strong it usually is, and whether it is just beginning.
#[derive(Clone, Copy, Default)]
struct Kind {
    /// The strongest of the last few seconds.
    best: f64,
    since: f64,
    held: bool,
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

    /// What the notes do: the pitches that rise most, how the rest moves, how loud the loudest is, and how far they stand
    /// out from each other.
    fn push(&mut self, strong: &[f32], gain: f64) -> [f32; NOTED] {
        let count = self.edges.len() - 1;
        let mut now = [0.0f32; TONES];
        for (to, pair) in now.iter_mut().zip(self.edges.windows(2)) {
            let (from, until) = (pair[0].floor() as usize, (pair[1].ceil() as usize).max(pair[0].floor() as usize + 1));
            let most = within(strong, from..until).iter().copied().fold(0.0f32, f32::max);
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
        let (rise, now) = (&mut rise[..count], &mut now[..count]);
        // Which pitch it is says nothing, only how they stand to each other.
        rise.sort_unstable_by(f32::total_cmp);
        now.sort_unstable_by(f32::total_cmp);
        [rise[count - 1], rise[count - 2], rise[count - 4], rise[count - 8], rise[count / 2], rise[count / 8], now[count - 1], now[count - 1] - now[count / 2]]
    }
}

pub struct Strikes {
    /// The bins of every piece of the short look, and of the shortest.
    quick: Vec<Range<usize>>,
    snaps: Vec<Range<usize>>,
    hertz: Vec<f64>,
    /// The strongest every piece was lately.
    peaks: [f32; MOST],
    /// The last steps: every piece next to its strongest, every piece as it is, and those of the shortest look.
    past: [([f32; MOST], [f32; MOST], [f32; SNAP]); PAST],
    at: usize,
    bass: Notes,
    tune: Notes,
    /// What the notes did in the last looks, the newest first.
    noted: [[[f32; NOTED]; 2]; 5],
    kinds: [Kind; KINDS],
    known: Known,
    /// Everything that is weighed, as it is now.
    pub felt: [f32; FELT],
    /// How much of everything is beginning.
    pub begins: f64,
}

impl Strikes {
    /// How many hertz lie between two bins of the short look, the shortest, the long one and the deep one.
    pub fn new([quick, snap, long, deep]: [f64; 4]) -> Self {
        let mut edges: Vec<usize> = vec![];
        for third in 0.. {
            let hertz = 40.0 * (f64::from(third) / 3.0).exp2();
            let at = (hertz / LEARNT[0]).round().max(1.0) as usize;
            if hertz > 16_500.0 || edges.len() > MOST {
                break;
            }
            if edges.last().is_none_or(|last| at > *last) {
                edges.push(at);
            }
        }
        // Songs come with all kinds of rates, and a piece has to be the same pitches in every one of them.
        let same = |edges: &[usize], learnt: f64, each: f64| {
            let bin = |edge: usize| (edge as f64 * learnt / each).round() as usize;
            edges.windows(2).map(|pair| bin(pair[0])..bin(pair[1]).max(bin(pair[0]) + 1)).collect()
        };
        Self {
            hertz: edges.windows(2).map(|pair| (pair[0] + pair[1]) as f64 / 2.0 * LEARNT[0]).collect(),
            quick: same(&edges, LEARNT[0], quick),
            snaps: same(&SNAPS, LEARNT[1], snap),
            peaks: [0.0; MOST],
            past: [([0.0; MOST], [0.0; MOST], [0.0; SNAP]); PAST],
            at: 0,
            bass: Notes::new(60.0, 350.0, deep),
            tune: Notes::new(450.0, 5500.0, long),
            noted: [[[0.0; NOTED]; 2]; 5],
            kinds: [Kind::default(); KINDS],
            known: Known::read(),
            felt: [0.0; FELT],
            begins: 0.0,
        }
    }

    pub fn forget(&mut self) {
        (self.past, self.peaks) = ([([0.0; MOST], [0.0; MOST], [0.0; SNAP]); PAST], [0.0; MOST]);
        (self.noted, self.kinds) = ([[[0.0; NOTED]; 2]; 5], [Kind::default(); KINDS]);
    }

    /// Notes are heard in the looks that know their pitch.
    pub fn notes(&mut self, long: &[f32], deep: &[f32], gain: f64) {
        self.noted.rotate_right(1);
        self.noted[0] = [self.bass.push(deep, gain * 1500.0), self.tune.push(long, gain * 60.0)];
    }

    /// One step of the short look and the shortest, made as loud as music usually is by `gain`.
    pub fn feel(&mut self, strong: &[f32], snap: &[f32], gain: f64, step: f64) {
        let count = self.hertz.len();
        // What is above the highest pitch a song has room for is silent.
        let power = |look: &[f32], bins: &Range<usize>| {
            let sum = within(look, bins.clone()).iter().map(|value| value * value).sum::<f32>();
            (sum / bins.len() as f32).sqrt() * gain as f32
        };
        let (mut near, mut plain, mut snaps) = ([0.0f32; MOST], [0.0f32; MOST], [0.0f32; SNAP]);
        let fade = (-step / 8.0).exp() as f32;
        for i in 0..count {
            let power = power(strong, &self.quick[i]);
            self.peaks[i] = power.max(self.peaks[i] * fade);
            // Next to the strongest it was lately, so that a soft hat counts as much as a loud bass.
            near[i] = (power / self.peaks[i].max(0.0006) * 14.0).ln_1p();
            plain[i] = (power * 300.0).ln_1p();
        }
        for (to, bins) in snaps.iter_mut().zip(&self.snaps) {
            *to = (power(snap, bins) * 300.0).ln_1p();
        }
        self.at = (self.at + 1) % PAST;
        self.past[self.at] = (near, plain, snaps);
        let past = |back: usize| &self.past[(self.at + PAST - back) % PAST];
        let mut rise = [0.0f64; MOST];
        for i in 0..count {
            // What only moves into the piece beside it does not begin.
            let beside = if self.hertz[i] < 200.0 { i..i + 1 } else { i.saturating_sub(1)..(i + 2).min(count) };
            let before = past(3).0[beside].iter().copied().fold(0.0f32, f32::max);
            rise[i] = f64::from((near[i] - before).max(0.0));
        }
        // How much rises between two pitches.
        let part = |from: f64, to: f64| {
            let (mut sum, mut all) = (0.0, 0.0f64);
            for (_, rise) in self.hertz.iter().zip(&rise).filter(|(hertz, _)| (from..to).contains(*hertz)) {
                (sum, all) = (sum + rise, all + 1.0);
            }
            sum / all.max(1.0)
        };
        self.begins = part(35.0, 125.0) + (part(125.0, 420.0) + part(420.0, 1600.0) + part(1600.0, 6500.0)) * 0.6 + part(6500.0, 16_500.0) * 0.4;
        let felt = near.iter().copied().chain(plain);
        let felt = felt.chain((0..MOST).map(|i| plain[i] - past(3).1[i])).chain((0..MOST).map(|i| plain[i] - past(9).1[i]));
        let felt = felt.chain(snaps).chain((0..SNAP).map(|i| snaps[i] - past(2).2[i])).chain((0..SNAP).map(|i| snaps[i] - past(6).2[i]));
        let felt = felt.chain([0, 2, 4].into_iter().flat_map(|back| self.noted[back].as_flattened().iter().copied()));
        self.felt.iter_mut().zip(felt).for_each(|(to, from)| *to = from);
    }

    /// What was struck just now, and how hard.
    pub fn struck(&mut self, step: f64) -> [Option<f64>; KINDS] {
        let sure = self.known.weigh(&self.felt);
        // How strong each is where it sounds: the lowest, where a snare is, the highest, and what the notes do.
        let plain = |from: usize, to: usize| self.felt[MOST + from..MOST + to].iter().map(|value| value.exp_m1().powi(2)).sum::<f32>().sqrt();
        let [bass, tune] = self.noted[0].map(|noted| noted[0]);
        let hard: [f32; KINDS] = [plain(0, 5), plain(14, 21), plain(21, 26), bass, tune];
        std::array::from_fn(|i| {
            let (kind, hard) = (&mut self.kinds[i], f64::from(hard[i]).max(0.0));
            kind.since += step;
            kind.best = hard.max(kind.best * (-step / 6.0).exp());
            let struck = sure[i] > 1.0 && !kind.held && kind.since > [0.1, 0.08, 0.055, 0.1, 0.1][i];
            // Once it has begun it has to let go before it can begin again.
            kind.held = struck || kind.held && sure[i] > 0.6;
            if struck {
                kind.since = 0.0;
            }
            struck.then(|| (hard / kind.best.max(0.01)).sqrt().clamp(0.3, 1.0))
        })
    }
}

/// What was learnt of made-up music. Kept small: a number for every weight takes one byte.
struct Known {
    /// What is usual for everything that is felt, and one over how far it goes from there.
    usual: Vec<[f32; 2]>,
    /// For every one in the middle and every kind: where it begins, and a weight for each that it hears.
    middle: Vec<(f32, Vec<f32>)>,
    kinds: Vec<(f32, Vec<f32>)>,
}

/// How many stand between what is felt and what it was.
pub const MIDDLE: usize = 40;
static KNOWN: &[u8] = include_bytes!("known.bin");

impl Known {
    fn read() -> Self {
        let mut at = 0;
        let mut take = |count: usize| {
            at += count;
            &KNOWN[at - count..at]
        };
        let number = |bytes: &[u8]| f32::from_le_bytes(bytes.try_into().expect("four bytes"));
        let usual = (0..FELT).map(|_| [number(take(4)), number(take(4))]).collect();
        let mut row = |count: usize| {
            let (begin, scale) = (number(take(4)), number(take(4)));
            (begin, take(count).iter().map(|weight| f32::from(weight.cast_signed()) * scale).collect())
        };
        Self { usual, middle: (0..MIDDLE).map(|_| row(FELT)).collect(), kinds: (0..KINDS).map(|_| row(MIDDLE)).collect() }
    }

    /// How sure it is of each kind. From 1 on it is.
    fn weigh(&self, felt: &[f32; FELT]) -> [f32; KINDS] {
        let mut near = [0.0f32; FELT];
        for ((to, felt), [usual, part]) in near.iter_mut().zip(felt).zip(&self.usual) {
            *to = (felt - usual) * part;
        }
        // Eight sums side by side are what a processor does in one go.
        let sum = |begin: f32, weights: &[f32], from: &[f32]| {
            let (mut sums, (weights, rest), (from, left)) = ([0.0f32; 8], weights.as_chunks::<8>(), from.as_chunks::<8>());
            for (weights, from) in weights.iter().zip(from) {
                (0..8).for_each(|i| sums[i] += weights[i] * from[i]);
            }
            begin + sums.iter().sum::<f32>() + rest.iter().zip(left).map(|(weight, from)| weight * from).sum::<f32>()
        };
        let mut middle = [0.0f32; MIDDLE];
        for (to, (begin, weights)) in middle.iter_mut().zip(&self.middle) {
            *to = sum(*begin, weights, &near).max(0.0);
        }
        std::array::from_fn(|kind| {
            let (begin, weights) = &self.kinds[kind];
            sum(*begin, weights, &middle).exp()
        })
    }
}
