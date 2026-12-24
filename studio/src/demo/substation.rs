//! Substation: driving techno in F minor. One acid line runs from the first bar to the last while its filter tells the
//! story; chords move in parallel, the way old samplers did.

use super::control::{Bend, Ride, Shape};
use super::desk::{Chorus, Desk, Echo, Pad, Strip, Voice};
use super::kit::{self, Sample};
use super::room::Room;
use super::theory::{chord, Score, Touch};
use super::waves::Wave;
use super::Demo;

const BEAT: f64 = 60.0 / 128.0;
const BARS: usize = 44;

fn bar(count: f64) -> f64 {
    count * BEAT * 4.0
}

const ACID: [&str; 2] = [
    "0 F2 .7 8, 1 F2 .5 4, 3 F3 .7 9, 4 F2 .7 5, 6 Ab2 1.05 7, 7 F2 .6 5, 9 C3 .7 8, 10 F2 .6 5, 11 Eb3 1.05 9, 12 F3 .7 7, 14 F2 .6 6, 15 Gb2 .7 7",
    "0 F2 .7 8, 1 F2 .5 4, 3 F3 .7 9, 4 F2 .7 5, 6 Ab2 1.05 7, 7 Bb2 .6 6, 9 C3 .7 8, 10 F2 .6 5, 11 Eb3 .7 9, 13 C3 1.05 7, 14 Ab2 .7 7, 15 F2 .5 5",
];

/// Where the bass sits in every eight bars.
const ROOTS: [&str; 8] = ["F1", "F1", "F1", "F1", "Db2", "Db2", "Eb2", "Eb2"];

/// Chord hits: step, semitones away from the chord, tenths of a sixteenth, velocity.
const HITS: [&[(f64, i32, i32, i32)]; 2] = [
    &[(0.0, 0, 14, 8), (3.0, 0, 12, 6), (6.0, 5, 24, 9), (11.0, 0, 12, 6)],
    &[(0.0, 0, 14, 8), (3.0, 0, 12, 6), (6.0, -2, 24, 9), (10.0, -2, 12, 5), (14.0, 0, 14, 7)],
];

const RIFF: [&str; 2] = [
    "0 C5 1.3 8, 3 C5 1.3 7, 6 F5 2.4 9, 9 Eb5 1.3 7, 12 C5 1.3 8, 14 Bb4 1.3 7",
    "0 C5 1.3 8, 3 C5 1.3 7, 6 Db5 2.4 9, 9 C5 1.3 7, 12 Ab4 1.3 8, 14 Bb4 1.3 7",
];

const SWELLS: [(usize, f64, &str); 5] = [
    (24, 2.0, "Db3 F3 Ab3 C4 Eb4"),
    (26, 2.0, "Eb3 G3 Bb3 C4 F4"),
    (28, 2.0, "C3 F3 Ab3 Eb4 G4"),
    (30, 1.0, "Db3 F3 Ab3 Eb4 Ab4"),
    (31, 1.0, "E3 G3 Bb3 Db4 Bb4"),
];

const STAB: &str = "F3 Ab3 C4 Eb4 G4";

fn compose() -> Score {
    let mut score = Score::new(BEAT, 0.5, 128);
    let s = &mut score;
    let grid = s.grid;
    let touch = |gain| Touch { gain, ..Default::default() };

    // Drums
    for bars in [[0, 24], [32, 44]] {
        s.drums("kick", "kick", bars, "9...9...9...9...", touch(1.0));
    }
    for (at, gain) in [(24, 0.6), (44, 0.45)] {
        s.hit("kick", ("kick", [0; 4]), grid.at(at, 0.0), 1.0, 0.0);
        s.hit("kick", ("boom", [0; 4]), grid.at(at, 0.0), gain, 0.0);
    }
    s.drums("drums", "hat", [0, 24], "6254625462546255", Touch { gain: 0.3, loose: 0.002, pan: 0.1, shift: 0.0 });
    s.drums("drums", "hat", [32, 44], "6254625462546255", Touch { gain: 0.32, loose: 0.002, pan: 0.1, shift: 0.0 });
    for bars in [[4, 24], [32, 42]] {
        s.drums("drums", "open", bars, "..8...8...8...8.", touch(0.36));
    }
    for bars in [[8, 24], [32, 40]] {
        s.drums("drums", "clap", bars, "....8.......8...", touch(0.62));
    }
    for bars in [[16, 24], [32, 40]] {
        s.drums("drums", "ride", bars, "7...6...7...6...", Touch { gain: 0.26, pan: -0.2, ..Default::default() });
        s.drums("perc", "tom", bars, "...5..4....5..64 ...5..4..5....4.", Touch { gain: 0.5, pan: -0.35, loose: 0.003, shift: 0.0 });
    }
    // A rim shot every three sixteenths rubs against the four of the kick.
    for [from, to] in [[8, 24], [32, 42]] {
        for step in (from * 16..to * 16).step_by(3) {
            let gain = if step % 2 == 1 { 0.16 } else { 0.26 };
            s.hit("perc", ("rim", [0; 4]), grid.at(step / 16, (step % 16) as f64), gain, 0.45);
        }
    }
    for at in [7, 15, 23, 39] {
        s.drums("drums", "clap", [at, at + 1], "..........4..567", touch(0.5));
    }
    // Snare roll into the drop: quarters, eighths, sixteenths, then nothing.
    s.drums("drums", "snare", [28, 30], "3...3...4...4...", touch(0.5));
    s.drums("drums", "snare", [30, 31], "4.4.5.5.5.5.6.6.", touch(0.5));
    s.drums("drums", "snare", [31, 32], "5566666777778...", touch(0.5));
    for (at, gain) in [(8, 0.3), (16, 0.3), (32, 0.5), (44, 0.3)] {
        s.hit("perc", ("crash", [0; 4]), grid.at(at, 0.0), gain, 0.0);
    }
    for at in [8, 16, 32] {
        s.hit("perc", ("swell", [0; 4]), grid.at(at, 0.0) - 1.8, 0.3, 0.0);
    }
    s.hit("perc", ("rise", [0; 4]), grid.at(28, 0.0), 0.5, 0.0);
    s.hit("perc", ("fall", [0; 4]), grid.at(24, 0.0), 0.3, 0.0);
    s.hit("perc", ("fall", [0; 4]), grid.at(32, 0.0), 0.25, 0.0);

    // Acid line
    for at in 0..44 {
        s.line("acid", at, ACID[at % 2], 0);
    }
    s.line("acid", 44, "0 F2 .8 8", 0);

    // Bass fills the gaps the kick leaves.
    for at in (4..42).filter(|at| !(24..32).contains(at)) {
        let low = ROOTS[at % 8];
        let steps: Vec<String> = [(1, 5), (2, 8), (3, 7)]
            .into_iter()
            .flat_map(|(offset, velocity)| [0, 4, 8, 12].map(|beat| format!("{} {low} .82 {velocity}", beat + offset)))
            .collect();
        s.line("bass", at, &steps.join(", "), 0);
    }
    s.line("sub", 24, "0 Db2 31 7, 32 Eb2 31 7, 64 F1 31 7, 96 Db2 15 7, 112 C2 12 7", 0);

    // Chords
    for at in (8..42).filter(|at| !(30..32).contains(at)) {
        let quiet = (24..32).contains(&at);
        for (step, shift, length, velocity) in HITS[at % 2] {
            // Over the moving bass and under the swells the chord stays put, or their notes clash.
            let settled = if quiet || at % 8 >= 4 { 0 } else { *shift };
            s.hit("stabs", ("stab", [settled, *length, *velocity, 0]), grid.at(at, *step), if quiet { 0.7 } else { 1.0 }, 0.0);
        }
    }
    for (at, bars, names) in SWELLS {
        let gap = if at == 31 { BEAT * 0.9 } else { 0.06 };
        s.hold("pad", grid.at(at, 0.0), grid.bar() * bars - gap, chord(names), 1.0);
    }
    for at in 32..40 {
        s.line("riff", at, RIFF[at % 2], 0);
    }
    for at in 36..40 {
        s.line("riff2", at, RIFF[at % 2], 12);
    }
    score.finish()
}

fn draw(rate: f64, name: &str, [a, b, c, _]: [i32; 4]) -> Sample {
    match name {
        "kick" => {
            kit::kick(rate, kit::Kick { low: 49.0, drop: 210.0, snap: 0.011, sag: 44.0, hold: 0.055, decay: 0.1, drive: 2.3, click: 0.45, seconds: 0.42 })
        }
        "boom" => kit::boom(rate, 43.0, 0.6),
        "hat" => kit::hat(rate, kit::Hat { decay: 0.017, floor: 5800.0, base: 440.0, air: 0.45, ..Default::default() }),
        "open" => kit::hat(rate, kit::Hat { decay: 0.045, hold: 0.075, floor: 4800.0, base: 430.0, air: 0.42, seed: 48 }),
        "clap" => kit::clap(rate, 1450.0, 0.075, 25),
        "snare" => kit::snare(rate, kit::Snare { tone: 205.0, ring: 0.05, crack: 0.08, ..Default::default() }),
        "ride" => kit::cymbal(rate, kit::Cymbal { decay: 0.16, base: 620.0, floor: 5200.0, air: 0.35, strike: 0.7, seconds: None, seed: 87 }),
        "tom" => kit::conga(rate, 46.0, 0.11, 0.12, 67),
        "rim" => kit::rim(rate, 1950.0, 73),
        "crash" => kit::cymbal(rate, kit::Cymbal { decay: 0.7, base: 500.0, ..Default::default() }),
        "swell" => kit::cymbal(rate, kit::Cymbal { decay: 0.42, strike: 0.0, seconds: Some(1.8), seed: 86, ..Default::default() }).reversed(),
        "rise" => kit::riser(rate, BEAT * 15.0, [300.0, 11_000.0], 2.2, 91),
        "fall" => kit::riser(rate, BEAT * 8.0, [9000.0, 250.0], 1.8, 95),
        "stab" => kit::stab(
            rate,
            &kit::Stab {
                notes: chord(STAB).into_iter().map(|note| note + a).collect(),
                length: f64::from(b) / 10.0 * BEAT / 4.0,
                velocity: f64::from(c) / 9.0,
                open: 5600.0,
                rest: 600.0,
                shut: 0.09,
                q: 1.3,
                decay: 0.28,
                release: 0.05,
                spread: 11.0,
            },
        ),
        _ => unreachable!("No such sound: {name}"),
    }
}

fn wire(desk: &mut Desk) {
    desk.echo(Echo { time: BEAT * 0.75, feedback: 0.48, low: 400.0, high: 5000.0, level: 0.8, wet: 0.3 });
    desk.strip(Strip { level: 0.56, ..Default::default() }).hits("kick");
    desk.strip(Strip { level: 0.8, room: 0.1, ..Default::default() }).hits("drums");
    desk.strip(Strip { level: 0.6, room: 0.3, echo: 0.08, duck: 0.25, ..Default::default() }).hits("perc");
    desk.strip(Strip {
        level: 0.55,
        room: 0.24,
        echo: 0.3,
        duck: 0.35,
        release: Some(0.2),
        highpass: 180.0,
        lowpass: Some(Ride(vec![
            (0.0, 900.0),
            (bar(8.0), 1100.0),
            (bar(16.0), 9000.0),
            (bar(24.0), 5000.0),
            (bar(30.0), 1200.0),
            (bar(31.9), 1200.0),
            (bar(32.0), 12_000.0),
            (bar(40.0), 9000.0),
            (bar(42.0), 900.0),
        ])),
        ..Default::default()
    })
    .hits("stabs");
    desk.strip(Strip {
        level: 0.26,
        room: 0.4,
        highpass: 160.0,
        lowpass: Some(Ride(vec![(bar(24.0), 500.0), (bar(28.0), 1800.0), (bar(32.0), 9000.0)])),
        chorus: Some(Chorus::default()),
        ..Default::default()
    })
    .pad("pad", Pad { wave: Wave::Saw, spread: 11.0, amp: Shape { attack: 0.5, decay: 1.0, sustain: 0.9, release: 0.12, ..Default::default() } });
    desk.strip(Strip { level: 0.26, room: 0.1, echo: 0.14, duck: 0.3, release: Some(0.18), highpass: 200.0, ..Default::default() }).line(
        "acid",
        Voice {
            waves: vec![(Wave::Saw, 0.8, 0.0, 0.0)],
            bend: Bend { glide: 0.022, ..Default::default() },
            steep: true,
            q: 14.0,
            drive: 1.8,
            amp: Shape { attack: 0.003, decay: 0.16, sustain: 0.5, release: 0.02, touch: 0.6, ..Default::default() },
            cutoff: Some(Shape { base: 300.0, amount: 2400.0, attack: 0.002, decay: 0.085, sustain: 0.12, release: 0.04, touch: 0.8 }),
            ride: Some(Ride(vec![
                (0.0, 0.55),
                (bar(8.0), 0.8),
                (bar(16.0), 1.35),
                (bar(23.0), 1.7),
                (bar(24.0), 0.6),
                (bar(31.5), 2.6),
                (bar(32.0), 1.4),
                (bar(39.0), 2.2),
                (bar(42.0), 0.7),
                (bar(44.0), 0.45),
            ])),
        },
    );
    desk.strip(Strip { level: 0.34, duck: 0.5, release: Some(0.12), ..Default::default() }).line(
        "bass",
        Voice {
            waves: vec![(Wave::Triangle, 0.7, 0.0, 0.0), (Wave::Saw, 0.4, 0.0, 0.0), (Wave::Saw, 0.2, 1.0, 6.0)],
            drive: 1.8,
            q: 4.0,
            amp: Shape { attack: 0.004, decay: 0.09, sustain: 0.6, release: 0.018, touch: 0.6, ..Default::default() },
            cutoff: Some(Shape { base: 190.0, amount: 1000.0, attack: 0.002, decay: 0.06, sustain: 0.25, release: 0.03, touch: 1.0 }),
            ..Default::default()
        },
    );
    desk.strip(Strip { level: 0.26, ..Default::default() }).line(
        "sub",
        Voice {
            waves: vec![(Wave::Sine, 0.8, 0.0, 0.0), (Wave::Triangle, 0.3, 1.0, 0.0)],
            amp: Shape { attack: 0.05, decay: 0.5, sustain: 0.9, release: 0.06, ..Default::default() },
            ..Default::default()
        },
    );
    let riff = Voice {
        waves: vec![(Wave::Square, 0.4, 0.0, 0.0), (Wave::Saw, 0.4, 0.0, 9.0), (Wave::Saw, 0.4, 0.0, -9.0)],
        bend: Bend { glide: 0.01, ..Default::default() },
        amp: Shape { attack: 0.003, decay: 0.14, sustain: 0.35, release: 0.06, ..Default::default() },
        cutoff: Some(Shape { base: 700.0, amount: 5200.0, attack: 0.002, decay: 0.12, sustain: 0.25, release: 0.08, touch: 1.0 }),
        q: 1.2,
        ..Default::default()
    };
    desk.strip(Strip { level: 0.15, room: 0.28, echo: 0.3, duck: 0.25, release: Some(0.18), highpass: 300.0, ..Default::default() })
        .line("riff", riff.clone())
        .quieter("riff2", riff, 0.45);
}

pub const DEMO: Demo = Demo {
    id: "substation",
    title: "Substation",
    blurb: "Driving techno built around one acid line.",
    bpm: 128.0,
    beat: BEAT,
    bars: BARS as f64,
    ring: 3.6,
    gain: 0.86,
    room: Room { seconds: 1.5, wait: 0.012, bright: 8000.0, dark: 1800.0, low: 260.0, seed: 13, level: 1.0 },
    compose,
    draw,
    wire,
};
