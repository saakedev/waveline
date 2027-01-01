//! How well Waveline hears, measured without a window or a sound:
//!   cargo run --release -p bench -- hear --against bench/hearing.json
//! It plays music with known answers into the hearing the app and the page use, takes what a scene would read, and
//! counts what was found, what was missed, what was made up and how late it came. `--keep file.json` writes the numbers
//! down, `--against file.json` shows them beside older ones. `--songs folder` adds songs nobody wrote the answers down
//! for, where only the drops can be compared, with those found by reading the whole file. `--quick` stops after the music.
//! `--marks file.tsv` runs only the live impact check. Each line is a song path relative to the list, a tab and
//! space-separated impact times in seconds. Leave the times empty for a song with no impacts. `--at 30` sets the fps.
//! `--dice 120` adds so many pieces on instruments set by dice, for choosing between two ways.
//! `--held` also plays pieces nobody may tune it on, and shows only the sums: once, when a change is done.

mod held;
pub mod returns;
mod sounds;
pub mod teach;

use sounds::{alone, hertz, music, nothing, piece, tones, Clip, RATE};
use stage::sense::Sense;
use stage::Frame;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use studio::feel::Feeler as Hearing;
use studio::tail::Tail;

/// Counts what is asked of the computer's memory.
pub struct Counting;
static ASKED: AtomicU64 = AtomicU64::new(0);
// SAFETY: everything is handed on as it came.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        unsafe { System.dealloc(at, layout) }
    }
}

const KINDS: [&str; 5] = ["kicks", "snares", "hats", "bass", "tune"];
/// Pictures a second, as most screens have it.
const USUAL: f64 = 60.0;
/// A beat counts as found from this much before it to this much after it.
const EARLY: f64 = 0.03;
const LATE: f64 = 0.10;

/// What one picture knew.
struct Seen {
    at: f64,
    /// What moves for a kick, a snare, a hat, a bass note and a note of the tune.
    moves: [f64; 5],
    beat: bool,
    bpm: f64,
    drop: f64,
    level: f64,
    spectrum: f64,
    fields: [f64; 9],
}

const FIELDS: [&str; 9] = ["bass", "mid", "treble", "level", "energy", "kick", "lift", "spectrum", "calm"];

fn mean(values: &[f32]) -> f64 {
    values.iter().map(|value| f64::from(*value)).sum::<f64>() / values.len() as f64
}

fn moves(frame: &Frame) -> [f64; 5] {
    [frame.hits.low, frame.hits.mid, frame.hits.high, frame.hits.bass, frame.hits.tune]
}

/// Plays a clip at so many pictures a second and hands over every one.
fn listen(clip: &Clip, pictures: f64, mut look: impl FnMut(&Frame, f64)) {
    let mut hearing = Hearing::new(clip.rate);
    let mut tail = Tail::new(hearing.needs() * 4);
    let (mut sense, mut frame, mut fed) = (Sense::new(), Frame::default(), 0);
    for picture in 1..=(clip.seconds() * pictures) as usize {
        let now = picture as f64 / pictures;
        let until = ((now * clip.rate) as usize).min(clip.sound.len());
        clip.sound[fed..until].iter().for_each(|[left, right]| tail.push(*left, *right));
        fed = until;
        (frame.dt, frame.time) = (1.0 / pictures, now);
        hearing.read(&tail, &mut frame, now * 1000.0);
        frame.signal = true;
        sense.read(&mut frame, 1.0 / pictures);
        look(&frame, now);
    }
}

fn watch(clip: &Clip, pictures: f64) -> Vec<Seen> {
    let mut seen = vec![];
    listen(clip, pictures, |frame, at| {
        seen.push(Seen {
            at,
            moves: moves(frame),
            beat: frame.beat,
            bpm: frame.bpm,
            drop: frame.drop,
            level: frame.level,
            spectrum: mean(&frame.spectrum),
            fields: [frame.bass, frame.mid, frame.treble, frame.level, frame.energy, frame.kick, mean(&frame.lift), mean(&frame.spectrum), frame.calm],
        });
    });
    seen
}

/// When something visibly jumps: up by a quarter of its usual height within a twentieth of a second.
fn jumps(seen: &[Seen], kind: usize, height: f64) -> Vec<f64> {
    let (mut found, mut armed) = (vec![], true);
    for (i, now) in seen.iter().enumerate() {
        let value = now.moves[kind] / height;
        let low = seen[..=i].iter().rev().take_while(|then| now.at - then.at < 0.055).map(|then| then.moves[kind] / height).fold(value, f64::min);
        let rises = value > 0.35 && value - low > 0.25;
        if rises && armed && found.last().is_none_or(|last| now.at - last > 0.07) {
            found.push(now.at);
        }
        armed = !rises;
    }
    found
}

#[derive(Default, Clone)]
struct Score {
    right: usize,
    wrong: usize,
    missed: usize,
    late: Vec<f64>,
}

impl Score {
    /// Compares what was found with what was played. What sounds like it too is no mistake, and nothing is gained by it.
    fn of(found: &[f64], played: &[f64], alike: &[f64]) -> Self {
        Self::within(LATE, found, played, alike)
    }

    fn within(late: f64, found: &[f64], played: &[f64], alike: &[f64]) -> Self {
        let mut score = Self::default();
        let mut free = vec![true; played.len()];
        let near = |list: &[f64], at: f64| list.iter().any(|other| (-EARLY..=late).contains(&(at - other)));
        for at in found {
            let fits = (0..played.len()).filter(|i| free[*i] && (-EARLY..=late).contains(&(at - played[*i])));
            if let Some(i) = fits.min_by(|a, b| (at - played[*a]).abs().total_cmp(&(at - played[*b]).abs())) {
                free[i] = false;
                score.right += 1;
                score.late.push(at - played[i]);
            } else if !near(alike, *at) {
                score.wrong += 1;
            }
        }
        score.missed = free.iter().filter(|free| **free).count();
        score
    }

    fn add(&mut self, other: Self) {
        self.right += other.right;
        self.wrong += other.wrong;
        self.missed += other.missed;
        self.late.extend(other.late);
    }

    /// 100 when everything was found and nothing made up.
    fn all(&self) -> f64 {
        200.0 * self.right as f64 / (2 * self.right + self.wrong + self.missed).max(1) as f64
    }
}

fn part(mut list: Vec<f64>, at: f64) -> f64 {
    list.sort_by(f64::total_cmp);
    list.get(((list.len() as f64 - 1.0) * at).round().max(0.0) as usize).copied().unwrap_or(f64::NAN)
}

/// The numbers, by name. A name that ends in `-` is better when it is lower, one that ends in `=` only ought to stay.
type Numbers = BTreeMap<String, f64>;

/// Does the same with everything in a list, a few at a time so that the computer stays usable.
fn each<T: Sync, R: Send>(list: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicU64::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..3)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = vec![];
                    while let Some(item) = list.get(next.fetch_add(1, Ordering::Relaxed) as usize) {
                        let at = (std::ptr::from_ref(item).addr() - list.as_ptr().addr()) / size_of::<T>();
                        mine.push((at, work(item)));
                    }
                    mine
                })
            })
            .collect();
        hands.into_iter().flat_map(|hand| hand.join().expect("a clip")).collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

/// A snare hisses like a hat, so a hat that is heard there is no mistake.
fn alike(clip: &Clip, kind: usize) -> &[f64] {
    if kind == 2 {
        &clip.truth.played[1]
    } else {
        &[]
    }
}

struct Heard {
    kinds: [Score; 5],
    beats: Score,
    /// How much of the time the tempo was right, and right or a half or a double of it.
    tempo: [f64; 2],
    /// Seconds until it was right for the first time and stayed so for two seconds.
    found: f64,
    drops: Score,
}

fn judge(clip: &Clip, seen: &[Seen], heights: &[f64; 5]) -> Heard {
    let played = &clip.truth.played;
    let kinds = std::array::from_fn(|kind| Score::of(&jumps(seen, kind, heights[kind]), &played[kind], alike(clip, kind)));
    // The first seconds of a song are for finding its tempo.
    let from = 6.0;
    let beats: Vec<f64> = seen.iter().filter(|seen| seen.beat && seen.at > from).map(|seen| seen.at).collect();
    let truly: Vec<f64> = clip.truth.beats.iter().copied().filter(|at| *at > from).collect();
    let right = |seen: &Seen, times: &[f64]| {
        let truth = clip.truth.tempo.iter().rfind(|(from, _)| seen.at >= *from).map_or(0.0, |(_, bpm)| *bpm);
        times.iter().any(|times| (seen.bpm / (truth * times) - 1.0).abs() < 0.04)
    };
    let judged: Vec<&Seen> = seen.iter().filter(|seen| seen.at > from).collect();
    let share = |times: &[f64]| 100.0 * judged.iter().filter(|seen| right(seen, times)).count() as f64 / judged.len().max(1) as f64;
    let near = [0.5, 1.0, 2.0];
    let mut since = None;
    let found = seen.iter().find_map(|now| {
        since = if right(now, &near) { since.or(Some(now.at)) } else { None };
        since.filter(|since| now.at - since > 2.0)
    });
    let mut fell: Vec<f64> = vec![];
    for pair in seen.windows(2) {
        if pair[1].drop > pair[0].drop + 0.3 {
            fell.push(pair[1].at);
        }
    }
    Heard {
        kinds,
        beats: Score::of(&beats, &truly, &[]),
        tempo: [share(&[1.0]), share(&near)],
        found: found.unwrap_or(clip.seconds()),
        // Everything has to land before it is one, so it may take half a second.
        drops: Score::within(0.5, &fell, &clip.truth.drops, &[]),
    }
}

/// Everything about how well it hears, at so many pictures a second.
fn hearing(clips: &[Clip], pictures: f64, heights: &[f64; 5], show: bool) -> (Vec<Score>, Score, Vec<Heard>) {
    let all = each(clips, |clip| judge(clip, &watch(clip, pictures), heights));
    let (mut kinds, mut beats) = (vec![Score::default(); 5], Score::default());
    if show {
        println!(
            "\n{:20} {:>6} {:>6} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>7} {:>6}",
            "", "kicks", "snares", "hats", "bass", "tune", "beats", "tempo", "or half", "after"
        );
    }
    for (clip, heard) in clips.iter().zip(&all) {
        if show {
            let shown =
                heard.kinds.iter().zip(&clip.truth.played).map(
                    |(score, played)| {
                        if played.is_empty() && score.wrong == 0 {
                            "-".into()
                        } else {
                            format!("{:.0}", score.all())
                        }
                    },
                );
            let shown: Vec<String> = shown.map(|text: String| format!("{text:>6}")).collect();
            let [tempo, near] = heard.tempo;
            println!("{:20} {} | {:6.0} {tempo:6.0} {near:7.0} {:5.1}s", clip.name, shown.join(" "), heard.beats.all(), heard.found);
        }
        for (sum, score) in kinds.iter_mut().zip(&heard.kinds) {
            sum.add(score.clone());
        }
        beats.add(heard.beats.clone());
    }
    (kinds, beats, all)
}

/// How much moves when one of them plays alone: for each that plays, a share for each that moves.
fn lonely(clips: &[Clip; 5], heights: &[f64; 5]) -> [[f64; 5]; 5] {
    std::array::from_fn(|i| {
        let seen = watch(&clips[i], USUAL);
        let played = &clips[i].truth.played[i];
        std::array::from_fn(|kind| 100.0 * Score::of(&jumps(&seen, kind, heights[kind]), played, &[]).right as f64 / played.len() as f64)
    })
}

/// How much of that is right, and how much is not.
fn apart_from(shares: &[[f64; 5]; 5]) -> [f64; 2] {
    let own = (0..5).map(|i| shares[i][i]).sum::<f64>();
    [own / 5.0, (shares.iter().flatten().sum::<f64>() - own) / 20.0]
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let flag = |name: &str| args.iter().position(|arg| arg == name).and_then(|i| args.get(i + 1));
    if let Some(file) = flag("--marks") {
        let fps = flag("--at").map(|v| v.parse::<u32>()).transpose()?.unwrap_or(USUAL as u32);
        return marked(Path::new(file), fps);
    }
    let mut numbers = Numbers::new();
    let mut note = |name: &str, value: f64| {
        numbers.insert(name.into(), (value * 100.0).round() / 100.0);
    };
    let clips = music();

    // How far everything moves in usual music, so that a jump means the same for each of them.
    let usual = each(&clips, |clip| watch(clip, USUAL));
    let every = |of: &dyn Fn(&Seen) -> f64| usual.iter().flatten().map(of).collect::<Vec<f64>>();
    let heights: [f64; 5] = std::array::from_fn(|kind| {
        let height = part(every(&|seen| seen.moves[kind]), 0.97);
        // How large a jump has to be is chosen once, the way that is best for what is measured, and holds for all that
        // follows. Otherwise whoever moves softly would seem deaf.
        let found = |height: f64| {
            let mut all = Score::default();
            for (clip, seen) in clips.iter().zip(&usual) {
                all.add(Score::of(&jumps(seen, kind, height), &clip.truth.played[kind], alike(clip, kind)));
            }
            all.all()
        };
        [0.35, 0.5, 0.7, 1.0, 1.4].map(|part| height * part).into_iter().max_by(|a, b| found(*a).total_cmp(&found(*b))).unwrap_or(height)
    });
    for (i, name) in FIELDS.iter().enumerate() {
        note(&format!("field {name} usual ="), part(every(&|seen| seen.fields[i]), 0.5));
        note(&format!("field {name} strong ="), part(every(&|seen| seen.fields[i]), 0.95));
    }

    let (kinds, beats, all) = hearing(&clips, USUAL, &heights, true);
    for (kind, score) in KINDS.iter().zip(&kinds) {
        note(&format!("found {kind}"), score.all());
        note(&format!("delay {kind} ms -"), part(score.late.clone(), 0.5) * 1000.0);
    }
    note("found beats", beats.all());
    note("delay beats ms -", part(beats.late.iter().map(|late| late.abs()).collect(), 0.5) * 1000.0);
    let average = |of: &dyn Fn(&Heard) -> f64| all.iter().map(of).sum::<f64>() / all.len() as f64;
    note("tempo right", average(&|heard| heard.tempo[0]));
    note("tempo right or half or double", average(&|heard| heard.tempo[1]));
    note("tempo found after s -", average(&|heard| heard.found));
    let (last, landed) = clips.iter().zip(&all).find(|(clip, _)| !clip.truth.drops.is_empty()).ok_or("no drop")?;
    note("drops found", landed.drops.right as f64 / last.truth.drops.len() as f64 * 100.0);
    note("drops made up -", all.iter().map(|heard| heard.drops.wrong as f64).sum());

    if let Some(count) = flag("--dice") {
        // Pieces set by dice, and none that was learnt: for choosing between two ways without looking at what is held back.
        let numbers: Vec<u64> = (50_000..50_000 + count.parse::<u64>()?).collect();
        let (kinds, beats, all) = hearing(&each(&numbers, |number| teach::piece(*number, 30.0).0), USUAL, &heights, false);
        for (kind, score) in KINDS.iter().zip(&kinds) {
            note(&format!("by dice: found {kind}"), score.all());
        }
        note("by dice: found beats", beats.all());
        for (i, name) in ["tempo right", "tempo right or half or double"].iter().enumerate() {
            note(&format!("by dice: {name}"), all.iter().map(|heard| heard.tempo[i]).sum::<f64>() / all.len() as f64);
        }
    }
    if args.iter().any(|arg| arg == "--held") {
        // Not shown piece by piece, and how large a jump has to be was chosen above, without these.
        let (kinds, beats, all) = hearing(&held::music(), USUAL, &heights, false);
        for (kind, score) in KINDS.iter().zip(&kinds) {
            note(&format!("held back: found {kind}"), score.all());
            note(&format!("held back: delay {kind} ms -"), part(score.late.clone(), 0.5) * 1000.0);
        }
        note("held back: found beats", beats.all());
        for (i, name) in ["tempo right", "tempo right or half or double"].iter().enumerate() {
            note(&format!("held back: {name}"), all.iter().map(|heard| heard.tempo[i]).sum::<f64>() / all.len() as f64);
        }
        let [wood, metal] = held::alone().map(|clips| apart_from(&lonely(&clips, &heights)));
        note("held back, alone: moves its own %", (wood[0] + metal[0]) / 2.0);
        note("held back, alone: moves others % -", (wood[1] + metal[1]) / 2.0);
    }
    if args.iter().any(|arg| arg == "--quick") {
        report(&numbers, flag("--against"))?;
        return keep(&numbers, flag("--keep"));
    }
    // The same song on another screen, turned down, and across the room.
    let mut again = |name: &str, clips: &[Clip], pictures: f64| {
        let (kinds, beats, all) = hearing(clips, pictures, &heights, false);
        for (kind, score) in KINDS.iter().zip(&kinds).take(3) {
            note(&format!("{name}: found {kind}"), score.all());
        }
        note(&format!("{name}: found beats"), beats.all());
        note(&format!("{name}: tempo right or half or double"), all.iter().map(|heard| heard.tempo[1]).sum::<f64>() / all.len() as f64);
    };
    for pictures in [30.0, 180.0] {
        again(&format!("{pictures} pictures a second"), &clips, pictures);
    }
    let few: Vec<Clip> =
        clips.iter().filter(|clip| ["house", "rock", "hip hop", "piano and voice", "After Hours"].contains(&clip.name)).map(|clip| clip.louder(0.0)).collect();
    again("few songs", &few, USUAL);
    for down in [-12.0, -24.0, -40.0] {
        again(&format!("few songs {down} dB"), &few.iter().map(|clip| clip.louder(down)).collect::<Vec<_>>(), USUAL);
    }
    for rate in [22_050.0, 44_100.0, 96_000.0] {
        again(&format!("few songs in a file of {rate} Hz"), &each(&few, |clip| clip.at(rate)), USUAL);
    }
    again("few songs across a room", &few.iter().map(Clip::in_a_room).collect::<Vec<_>>(), USUAL);
    let loud = |clips: &[Clip]| {
        let seen = each(clips, |clip| watch(clip, USUAL));
        let all: Vec<&Seen> = seen.iter().flatten().filter(|seen| seen.at > 3.0).collect();
        let count = all.len() as f64;
        [all.iter().map(|seen| seen.level).sum::<f64>() / count, all.iter().map(|seen| seen.spectrum).sum::<f64>() / count]
    };
    let full = loud(&few);
    for down in [-12.0, -24.0, -40.0] {
        let quiet = loud(&few.iter().map(|clip| clip.louder(down)).collect::<Vec<_>>());
        note(&format!("picture left at {down} dB, level %"), quiet[0] / full[0] * 100.0);
        note(&format!("picture left at {down} dB, pitches %"), quiet[1] / full[1] * 100.0);
    }

    for clip in &nothing() {
        let seen = watch(clip, USUAL);
        let seen: Vec<Seen> = seen.into_iter().filter(|seen| seen.at > 3.0).collect();
        let minutes = (clip.seconds() - 3.0) / 60.0;
        let made_up: usize = (0..5).map(|kind| jumps(&seen, kind, heights[kind]).len()).sum();
        note(&format!("{}: hits made up a minute -", clip.name), made_up as f64 / minutes);
        note(&format!("{}: beats made up a minute -", clip.name), seen.iter().filter(|seen| seen.beat).count() as f64 / minutes);
        note(&format!("{}: light % -", clip.name), seen.iter().map(|seen| seen.spectrum).sum::<f64>() / seen.len() as f64 * 100.0);
    }

    println!("\nWhat moves when one of them plays alone, for every hundred notes:\n{:12} {}", "", KINDS.map(|kind| format!("{kind:>7}")).join(""));
    let shares = lonely(&alone(None), &heights);
    for (clip, share) in alone(None).iter().zip(&shares) {
        println!("{:12} {}", clip.name, share.map(|share| format!("{share:7.0}")).join(""));
    }
    let [own, others] = apart_from(&shares);
    note("alone: moves its own %", own);
    note("alone: moves others % -", others);

    // Notes from the lowest string of a bass up, and what is read of them.
    let spectrum = |notes: &[f64]| {
        let mut last = [0.0; 64];
        listen(&tones(notes), USUAL, |frame, _| last = frame.spectrum);
        last
    };
    let band = |note: f64| (hertz(note) / 40.0).log2() / 350f64.log2() * 64.0 - 0.5;
    let (mut off, mut wide, mut apart, mut count) = (0.0, 0.0, 0.0, 0.0);
    for low in (28..100).step_by(3).map(f64::from) {
        let heard = spectrum(&[low]);
        let top = (0..64).max_by(|a, b| heard[*a].total_cmp(&heard[*b])).unwrap_or(0);
        off += (top as f64 - band(low)).abs();
        wide += heard.iter().filter(|value| **value > heard[top] * 0.5).count() as f64;
        count += 1.0;
    }
    for low in (28..64).step_by(3).map(f64::from) {
        // A third apart: is there a gap between the two?
        let heard = spectrum(&[low, low + 4.0]);
        let (a, b) = (band(low).round() as usize, band(low + 4.0).round() as usize);
        let gap = heard[a..=b].iter().copied().fold(f32::MAX, f32::min);
        apart += f64::from(1.0 - gap / heard[a].min(heard[b]).max(0.01)) * 100.0 / 12.0;
    }
    note("a note is off by bands -", off / count);
    note("a note is wide bands -", wide / count);
    note("two low notes stand apart %", apart);

    // What it costs, on one core.
    let clip = &clips[0];
    let mut costs = vec![];
    let mut hearing = Hearing::new(RATE as f64);
    let mut tail = Tail::new(hearing.needs() * 4);
    let mut frame = Frame { dt: 1.0 / USUAL, ..Frame::default() };
    let mut mine = Tail::new(hearing.needs() * 4);
    let mut asked = 0;
    for (picture, piece) in clip.sound.chunks_exact(RATE / 60).enumerate() {
        piece.iter().for_each(|[left, right]| tail.push(*left, *right));
        let (from, before) = (Instant::now(), ASKED.load(Ordering::Relaxed));
        // As the app does it: the sound is not held on to while it is looked at.
        mine.catch_up(&tail);
        hearing.read(&mine, &mut frame, picture as f64 * 1000.0 / USUAL);
        costs.push(from.elapsed().as_secs_f64() * 1e6);
        asked += ASKED.load(Ordering::Relaxed) - before;
    }
    note("cost a picture us -", part(costs.clone(), 0.5));
    note("cost a picture us, worst of 100 -", part(costs.clone(), 0.99));
    note("memory asked for a picture -", asked as f64 / costs.len() as f64);

    if let Some(folder) = flag("--songs") {
        songs(folder)?;
    }
    report(&numbers, flag("--against"))?;
    keep(&numbers, flag("--keep"))
}

fn keep(numbers: &Numbers, file: Option<&String>) -> Result<(), Box<dyn Error>> {
    if let Some(file) = file {
        std::fs::write(file, serde_json::to_string_pretty(numbers)? + "\n")?;
    }
    Ok(())
}

/// For a scene: plays the piece of music with this name, a demo or a file, through the hearing. The song begins at
/// `from`, in milliseconds, and begins anew whenever that is moved.
pub fn play(name: &str, from: Rc<Cell<f64>>) -> Result<impl FnMut(&mut Frame, f64) -> bool, Box<dyn Error>> {
    let clip = match piece(name) {
        Some(clip) => clip,
        None => open(Path::new(name)).map_err(|why| format!("{name} is neither a file nor one of the pieces in hear/sounds.rs: {why}"))?,
    };
    let mut hearing = Hearing::new(RATE as f64);
    let mut tail = Tail::new(hearing.needs() * 4);
    let mut fed = 0;
    Ok(move |frame: &mut Frame, now: f64| {
        let until = ((now - from.get()) / 1000.0 * RATE as f64).max(0.0) as usize;
        if until < fed {
            (hearing, fed) = (Hearing::new(RATE as f64), 0);
            tail.forget();
        }
        // It goes round and round. A picture may stand for longer than a tail is long, so it is heard in pieces.
        let mut beat = false;
        while fed < until {
            let piece = fed..until.min(fed + hearing.needs());
            fed = piece.end;
            piece.for_each(|i| tail.push(clip.sound[i % clip.sound.len()][0], clip.sound[i % clip.sound.len()][1]));
            hearing.read(&tail, frame, now);
            beat |= frame.beat;
        }
        frame.beat = beat;
        true
    })
}

/// Give each mark one match, measuring when a scene first sees the event.
/// Allow for one short bass analysis window and a few pictures to confirm it.
fn marked(list: &Path, fps: u32) -> Result<(), Box<dyn Error>> {
    if !(10..=240).contains(&fps) {
        return Err("expected 10 to 240 pictures a second".into());
    }
    let mut total = Score::default();
    let show = |name: &str, score: &Score| {
        let delay = |fraction| (part(score.late.clone(), fraction) * 1000.0).round();
        println!("{name:32} {:6} {:6} {:6} {:6} {:7} {:7}", score.right + score.missed, score.right, score.missed, score.wrong, delay(0.5), delay(0.9));
    };
    println!("{:32}  marks  found missed  false  p50 ms  p90 ms", "Live impacts");
    for line in std::fs::read_to_string(list)?.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let (name, times) = line.split_once('\t').ok_or("expected a song path and a tab before its marks")?;
        let marks = times.split_whitespace().map(str::parse::<f64>).collect::<Result<Vec<_>, _>>()?;
        let clip = open(&list.parent().unwrap_or(Path::new(".")).join(name))?;
        if marks.iter().any(|t| !(0.0..clip.seconds()).contains(t)) || marks.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(format!("check the order and range of the marks for {name}").into());
        }
        // A note may grow into one a few pictures after it began. Weaker ones only make somebody hop.
        let (mut events, mut hops, mut strong) = (vec![], 0, false);
        listen(&clip, f64::from(fps), |frame, at| {
            if frame.slam_age == 0.0 && frame.slam > 0.0 {
                (strong, hops) = (false, hops + 1);
            }
            if frame.slam >= 0.6 && !strong {
                (strong, hops) = (true, hops - 1);
                events.push(at);
            }
        });
        let score = Score::within(0.25, &events, &marks, &[]);
        show(name, &score);
        println!("  {hops} hops, heard at {}", events.iter().map(|t| format!("{t:.3}")).collect::<Vec<_>>().join(" "));
        total.add(score);
    }
    show("All", &total);
    Ok(())
}

/// Songs without answers: what the live hearing says beside what reading the file to its end says.
fn songs(folder: &str) -> Result<(), Box<dyn Error>> {
    let mut files: Vec<_> =
        std::fs::read_dir(folder)?.filter_map(|entry| Some(entry.ok()?.path())).filter(|path| studio::reel::is_song(&path.to_string_lossy())).collect();
    files.sort();
    println!("\n{:28} {:>9} {:>16}  drops: file | live", "", "tempo", "that much of it");
    let lines = each(&files, |path| -> Result<String, String> {
        let clip = open(path)?;
        let mut survey = studio::survey::Survey::new(RATE as f64);
        survey.take(clip.sound.iter().copied());
        let shape = survey.finish(|| false);
        let seen = watch(&clip, USUAL);
        let bpm = part(seen.iter().filter(|seen| seen.at > 6.0 && seen.bpm > 0.0).map(|seen| seen.bpm).collect(), 0.5);
        let same = |seen: &&Seen| [0.5, 1.0, 2.0].iter().any(|times| (seen.bpm / bpm / times - 1.0).abs() < 0.04);
        let share = 100.0 * seen.iter().filter(same).count() as f64 / seen.len().max(1) as f64;
        let fell: Vec<String> = seen.windows(2).filter(|pair| pair[1].drop > pair[0].drop + 0.3).map(|pair| format!("{:.1}", pair[1].at)).collect();
        let drops: Vec<String> = shape.drops.iter().map(|at| format!("{at:.1}")).collect();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Ok(format!("{name:28} {bpm:>9.1} {share:>14.0} %  {} | {}", drops.join(" "), fell.join(" ")))
    });
    for line in lines {
        println!("{}", line?);
    }
    Ok(())
}

/// A song from a file, at the rate everything here is played at.
fn open(path: &Path) -> Result<Clip, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut reel = studio::reel::Reel::open(std::io::BufReader::new(file), &path.to_string_lossy())?;
    let rate = f64::from(reel.rate());
    let mut from: Vec<[f32; 2]> = vec![];
    while let Some((_, piece)) = reel.next() {
        from.extend_from_slice(piece);
    }
    let count = (from.len() as f64 * RATE as f64 / rate) as usize;
    let sound = (0..count.saturating_sub(2))
        .map(|i| {
            let at = i as f64 * rate / RATE as f64;
            let (low, part) = (at as usize, (at % 1.0) as f32);
            let next = from[(low + 1).min(from.len() - 1)];
            [0, 1].map(|side| from[low][side] + (next[side] - from[low][side]) * part)
        })
        .collect();
    Ok(Clip { name: "a song", sound, rate: RATE as f64, truth: sounds::Truth::default() })
}

fn report(numbers: &Numbers, against: Option<&String>) -> Result<(), Box<dyn Error>> {
    let before: Numbers = against.map(|file| Ok::<_, Box<dyn Error>>(serde_json::from_str(&std::fs::read_to_string(file)?)?)).transpose()?.unwrap_or_default();
    println!();
    for (name, now) in numbers {
        let short = name.trim_end_matches([' ', '-', '=']);
        let Some(then) = before.get(name) else {
            println!("{short:58} {now:9.2}");
            continue;
        };
        let better = if name.ends_with('=') || (now - then).abs() < 0.005 {
            ""
        } else if (now > then) != name.ends_with('-') {
            "better"
        } else {
            "worse"
        };
        println!("{short:58} {then:9.2} -> {now:9.2}  {better}");
    }
    Ok(())
}
