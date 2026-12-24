//! Glasshouse: liquid drum and bass in B minor. A two-step break, a long melody over warm ninths, and a sub that leaves
//! room for both.

use super::control::{Bend, Ride, Shape};
use super::desk::{Chorus, Desk, Echo, Pad, Strip, Voice};
use super::kit::{self, Sample};
use super::room::Room;
use super::theory::{chord, midi, Score, Touch};
use super::waves::Wave;
use super::Demo;

const BEAT: f64 = 60.0 / 174.0;
const BARS: usize = 56;

fn bar(count: f64) -> f64 {
    count * BEAT * 4.0
}

/// Eight bars: bar, bars, keys, chord, broken chord.
const CHANGES: [(usize, usize, &str, &str, &str); 5] = [
    (0, 2, "A3 C#4 D4 F#4", "B2 F#3 A3 C#4 D4", "F#4 B4 C#5 F#5"),
    (2, 2, "A3 B3 D4 F#4", "G2 D3 A3 B3 F#4", "F#4 A4 B4 D5"),
    (4, 2, "G3 B3 D4 F#4", "B2 E3 G3 D4 F#4", "G4 B4 D5 F#5"),
    (6, 1, "A3 C#4 E4", "C#3 F#3 A3 E4", "A4 C#5 E5 F#5"),
    (7, 1, "G3 B3 D4 F#4", "D3 G3 B3 F#4", "G4 B4 E5 F#5"),
];

/// The sub breathes out before every beat, which keeps the kick and snare clear of it.
const BASS: [(usize, &str); 4] = [
    (0, "0 B1 3.3 9, 4 B1 3.2 7, 8 B1 3.2 8, 12 B1 1.4 7, 14 A1 1.2 6, 16 B1 3.3 9, 20 B1 3.2 7, 24 F#1 3.2 8, 28 A1 1.4 7, 30 A#1 1.2 7"),
    (2, "0 G1 3.3 9, 4 G1 3.2 7, 8 G1 3.2 8, 12 G1 1.4 7, 14 A1 1.2 6, 16 G1 3.3 9, 20 G1 3.2 7, 24 D2 3.2 8, 28 B1 1.4 7, 30 F#1 1.2 7"),
    (4, "0 E1 3.3 9, 4 E1 3.2 7, 8 E1 3.2 8, 12 E2 1.4 7, 14 D2 1.2 6, 16 E1 3.3 9, 20 E1 3.2 7, 24 B1 3.2 8, 28 G1 1.4 7, 30 E#1 1.2 7"),
    (6, "0 F#1 3.3 9, 4 F#1 3.2 7, 8 F#1 3.2 8, 12 C#2 1.4 7, 14 G#1 1.2 6, 16 A1 3.3 9, 20 A1 3.2 7, 24 A1 3.2 8, 28 A1 1.4 7, 30 A#1 1.2 7"),
];

const MELODY: [&str; 16] = [
    "0 F#5 7.6 8",
    "8 A5 3.8 6",
    "12 B5 3.8 7",
    "16 C#6 9.6 9",
    "26 B5 5.6 7",
    "32 A5 7.6 8",
    "40 F#5 3.8 6",
    "44 E5 3.8 6",
    "48 F#5 13 7",
    "64 G5 7.6 8",
    "72 F#5 3.8 6",
    "76 E5 3.8 7",
    "80 B5 9.6 9",
    "90 A5 5.6 7",
    "96 A5 5.6 8",
    "102 F#5 3.6 6",
];
const MELODY_END: &str = "106 E5 5.6 7, 112 E5 7.6 7, 120 F#5 7 8";

fn strike(s: &mut Score, at: usize, step: f64, names: &str, [length, velocity]: [i32; 2], gain: f64) {
    for (index, name) in names.split(' ').enumerate() {
        let index = index as f64;
        s.hit("keys", ("key", [midi(name), length, velocity, 0]), s.grid.at(at, step) + index * 0.004, gain, index * 0.16 - 0.24);
    }
}

fn compose() -> Score {
    let mut score = Score::new(BEAT, 0.53, 174);
    let s = &mut score;
    let grid = s.grid;
    let touch = |gain| Touch { gain, ..Default::default() };
    let loose = |gain, loose, pan| Touch { gain, loose, pan, shift: 0.0 };
    let drops = [[16, 32], [40, 52]];

    // Drums
    for bars in drops {
        s.drums("kick", "kick", bars, "9...7...7...7... 9...7...6.8.7..4", touch(1.0));
        s.drums("drums", "snare", bars, "....9.......9...", touch(0.85));
        s.drums("drums", "ghost", bars, ".......3.4.....2 ..2....3.4....34", loose(0.5, 0.003, 0.0));
        s.drums("drums", "hat", bars, "7.4.7.45 7.4.7.54 7.4.7.45 7.4574.6", loose(0.34, 0.003, 0.12));
        s.drums("drums", "open", bars, "......5......... ..............6.", loose(0.3, 0.0, -0.15));
        s.drums("perc", "shaker", bars, "3242324232423242", Touch { gain: 0.3, loose: 0.004, pan: -0.4, shift: -0.008 });
    }
    s.drums("drums", "ride", [40, 52], "8.5.7.5.8.5.7.5.", loose(0.24, 0.002, 0.3));
    s.drums("drums", "hat", [2, 16], "5.3.5.3.5.3.5.34", loose(0.24, 0.003, 0.12));
    s.drums("kick", "kick", [8, 15], "7...5...6...5...", touch(1.0));
    s.drums("drums", "rim", [8, 14], "....7.......7...", touch(0.4));
    s.drums("drums", "snare", [14, 15], "4...4...4.4.4.4.", touch(0.5));
    s.drums("drums", "snare", [15, 16], "4444555566678...", touch(0.55));
    for at in [23, 31, 47] {
        s.drums("drums", "snare", [at, at + 1], "..............56", touch(0.6));
    }
    s.drums("drums", "snare", [38, 39], "3...3...4...4...", touch(0.5));
    s.drums("drums", "snare", [39, 40], "4.4.5.5.5566....", touch(0.55));
    s.drums("kick", "kick", [52, 56], "8...6...7...6...", touch(1.0));
    s.drums("drums", "rim", [52, 56], "....6.......6...", touch(0.4));
    s.drums("drums", "hat", [52, 56], "5.3.5.3.5.3.5.34", loose(0.22, 0.003, 0.12));
    s.hit("kick", ("kick", [0; 4]), grid.at(32, 0.0), 1.0, 0.0);
    s.hit("kick", ("boom", [0; 4]), grid.at(32, 0.0), 0.5, 0.0);
    s.hit("kick", ("kick", [0; 4]), grid.at(56, 0.0), 0.9, 0.0);
    for (at, gain) in [(16, 0.42), (24, 0.3), (40, 0.3), (48, 0.42), (56, 0.25)] {
        s.hit("perc", ("crash", [0; 4]), grid.at(at, 0.0), gain, 0.0);
    }
    for at in [16, 40] {
        s.hit("perc", ("swell", [0; 4]), grid.at(at, 0.0) - 1.8, 0.35, 0.0);
    }
    s.hit("perc", ("rise", [0; 4]), grid.at(36, 0.0), 0.4, 0.0);
    s.hit("perc", ("rise", [0; 4]), grid.at(12, 0.0), 0.3, 0.0);

    for from in (0..BARS).step_by(8) {
        let busy = drops.iter().any(|[start, end]| from >= *start && from < *end);
        for (offset, bars, tones, pad, arp) in CHANGES {
            let at = from + offset;
            s.hold("pad", grid.at(at, 0.0), grid.bar() * bars as f64 - 0.05, chord(pad), 1.0);
            let gain = if busy {
                1.0
            } else if from > 0 {
                0.9
            } else {
                1.2
            };
            strike(s, at, 0.0, tones, [6, 7], gain);
            if bars == 2 {
                strike(s, at, 11.0, tones, [3, 5], gain);
                strike(s, at, 22.0, tones, [6, 6], gain);
            } else {
                strike(s, at, 10.0, tones, [4, 5], gain);
            }
            // Broken chords climb and fall between the hits.
            if at < 2 || (32..36).contains(&at) {
                continue;
            }
            let up = chord(arp);
            for step in 0..bars * 16 {
                if s.dice.roll() < if busy { 0.82 } else { 0.62 } {
                    let note = up[[0, 1, 2, 3, 2, 1, 3, 2][step % 8]] + if step % 8 == 6 { 12 } else { 0 };
                    let gain = 0.7 + s.dice.roll() * 0.3;
                    let pan = if step % 2 == 1 { 0.55 } else { -0.55 };
                    s.hit("arp", ("pluck", [note, if step % 4 == 0 { 7 } else { 5 }, 0, 0]), grid.at(at, step as f64), gain, pan);
                }
            }
        }
    }

    // Bass
    for from in [16, 24, 40, 48] {
        for (offset, text) in BASS {
            if from + offset < 52 {
                s.line("bass", from + offset, text, 0);
            }
        }
    }
    // Plain quarters on the way in, held notes while the drums are away.
    for (index, low) in ["B1", "B1", "G1", "G1", "E1", "E1", "F#1", "A1"].into_iter().enumerate() {
        let steps: &[i32] = if index == 7 { &[0, 4, 8] } else { &[0, 4, 8, 12] };
        let text: Vec<String> = steps.iter().map(|step| format!("{step} {low} 2.8 {}", if *step > 0 { 4 } else { 6 })).collect();
        s.line("bass", 8 + index, &text.join(", "), 0);
    }
    s.line("bass", 32, "0 B1 30 5, 32 G1 30 5, 64 E1 30 6, 96 F#1 14 6, 112 A1 11 7", 0);
    s.line("bass", 52, "0 E1 30 6, 32 F#1 14 6, 48 A1 14 6, 64 B1 9 7", 0);

    // Melody: a hint of it first, whole in the drops, alone on the keys in between.
    let melody = format!("{}, {MELODY_END}", MELODY.join(", "));
    s.line("lead", 8, &MELODY[..5].join(", "), 0);
    for from in [16, 24, 40] {
        s.line("lead", from, &melody, 0);
    }
    s.line("lead", 48, &MELODY[..9].join(", "), 0);
    s.line("high", 40, &melody, 12);
    for note in s.notes(32, &melody, 0) {
        s.hit("keys", ("key", [note.midi, if note.length > 0.8 { 12 } else { 6 }, 7, 0]), note.time, 0.95, 0.1);
    }
    strike(s, 56, 0.0, "A3 C#4 D4 F#4", [16, 6], 0.9);
    strike(s, 56, 1.4, "B4 F#5", [16, 5], 0.8);
    s.hold("pad", grid.at(56, 0.0), 1.2, chord("B2 F#3 A3 C#4 D4"), 0.8);
    score.finish()
}

fn draw(rate: f64, name: &str, [a, b, c, _]: [i32; 4]) -> Sample {
    let [first, second, third] = [a, b, c].map(f64::from);
    match name {
        "kick" => {
            kit::kick(rate, kit::Kick { low: 54.0, drop: 230.0, snap: 0.009, sag: 48.0, hold: 0.035, decay: 0.075, drive: 2.0, click: 0.5, seconds: 0.32 })
        }
        "boom" => kit::boom(rate, 44.0, 0.55),
        "snare" => kit::snare(rate, kit::Snare { tone: 198.0, ring: 0.06, crack: 0.1, hiss: 1.05, body: 0.7, ..Default::default() }),
        "ghost" => kit::snare(rate, kit::Snare { tone: 215.0, ring: 0.03, crack: 0.04, hiss: 0.8, body: 0.5, seconds: 0.2, seed: 37 }),
        "rim" => kit::rim(rate, 1650.0, 71),
        "hat" => kit::hat(rate, kit::Hat { decay: 0.016, floor: 5600.0, base: 450.0, ..Default::default() }),
        "open" => kit::hat(rate, kit::Hat { decay: 0.05, hold: 0.05, floor: 5000.0, seed: 46, ..Default::default() }),
        "ride" => kit::cymbal(rate, kit::Cymbal { decay: 0.13, base: 560.0, floor: 5600.0, air: 0.4, strike: 0.8, seconds: None, seed: 88 }),
        "shaker" => kit::shaker(rate, 0.012, 0.022, 6000.0),
        "crash" => kit::cymbal(rate, kit::Cymbal { decay: 0.7, base: 480.0, ..Default::default() }),
        "swell" => kit::cymbal(rate, kit::Cymbal { decay: 0.42, strike: 0.0, seconds: Some(1.8), seed: 89, ..Default::default() }).reversed(),
        "rise" => kit::riser(rate, BEAT * 15.0, [400.0, 9500.0], 2.2, 91),
        "key" => kit::keys(rate, kit::Keys { note: first, length: second * BEAT / 4.0, velocity: third / 9.0, bright: 1.5, decay: 1.3, release: 0.12 }),
        "pluck" => kit::pluck(
            rate,
            kit::Pluck { note: first, velocity: second / 9.0, open: 7500.0, rest: 700.0, shut: 0.06, decay: 0.2, width: 0.3, ..Default::default() },
        ),
        _ => unreachable!("No such sound: {name}"),
    }
}

fn wire(desk: &mut Desk) {
    desk.echo(Echo { time: BEAT * 0.75, feedback: 0.45, low: 400.0, high: 5000.0, level: 0.8, wet: 0.35 });
    desk.strip(Strip { level: 0.56, ..Default::default() }).hits("kick");
    desk.strip(Strip { level: 0.6, room: 0.1, ..Default::default() }).hits("drums");
    desk.strip(Strip { level: 0.8, room: 0.2, ..Default::default() }).hits("perc");
    desk.strip(Strip {
        level: 0.25,
        room: 0.3,
        echo: 0.14,
        duck: 0.2,
        release: Some(0.15),
        highpass: 240.0,
        chorus: Some(Chorus { speed: 0.8, depth: 0.001, mix: 0.5 }),
        ..Default::default()
    })
    .hits("keys");
    desk.strip(Strip { level: 0.16, room: 0.3, echo: 0.35, duck: 0.2, release: Some(0.15), highpass: 350.0, ..Default::default() }).hits("arp");
    desk.strip(Strip {
        level: 0.17,
        room: 0.4,
        duck: 0.3,
        release: Some(0.2),
        highpass: 140.0,
        lowpass: Some(Ride(vec![
            (0.0, 1200.0),
            (bar(8.0), 1800.0),
            (bar(15.0), 3000.0),
            (bar(16.0), 3000.0),
            (bar(32.0), 1900.0),
            (bar(39.0), 7000.0),
            (bar(40.0), 3600.0),
            (bar(52.0), 1800.0),
            (bar(57.0), 500.0),
        ])),
        chorus: Some(Chorus { speed: 0.4, ..Default::default() }),
        ..Default::default()
    })
    .pad("pad", Pad { wave: Wave::Saw, spread: 8.0, amp: Shape { attack: 0.35, decay: 1.0, sustain: 0.9, release: 0.25, ..Default::default() } });
    desk.strip(Strip { level: 0.4, duck: 0.7, release: Some(0.12), ..Default::default() }).line(
        "bass",
        Voice {
            waves: vec![(Wave::Sine, 0.85, 0.0, 0.0), (Wave::Saw, 0.2, 0.0, 11.0), (Wave::Saw, 0.2, 0.0, -11.0), (Wave::Triangle, 0.2, 1.0, 0.0)],
            bend: Bend { glide: 0.02, ..Default::default() },
            drive: 1.5,
            q: 1.0,
            amp: Shape { attack: 0.006, decay: 0.4, sustain: 0.8, release: 0.04, touch: 0.5, ..Default::default() },
            cutoff: Some(Shape { base: 260.0, amount: 700.0, attack: 0.01, decay: 0.25, sustain: 0.4, release: 0.06, touch: 1.0 }),
            ..Default::default()
        },
    );
    desk.strip(Strip { level: 0.22, room: 0.4, echo: 0.3, duck: 0.12, release: Some(0.12), highpass: 300.0, ..Default::default() }).line(
        "lead",
        Voice {
            waves: vec![(Wave::Triangle, 0.6, 0.0, 0.0), (Wave::Saw, 0.3, 0.0, 7.0), (Wave::Saw, 0.3, 0.0, -7.0)],
            bend: Bend { glide: 0.035, vibrato: 0.16, vibrato_delay: 0.22, vibrato_rate: 5.4 },
            amp: Shape { attack: 0.03, decay: 0.4, sustain: 0.75, release: 0.12, ..Default::default() },
            cutoff: Some(Shape { base: 1100.0, amount: 4600.0, attack: 0.04, decay: 0.5, sustain: 0.55, release: 0.15, touch: 1.0 }),
            ..Default::default()
        },
    );
    desk.strip(Strip { level: 0.07, room: 0.6, echo: 0.3, ..Default::default() }).line(
        "high",
        Voice {
            waves: vec![(Wave::Triangle, 0.6, 0.0, 0.0), (Wave::Saw, 0.12, 0.0, 9.0)],
            bend: Bend { glide: 0.035, vibrato: 0.14, vibrato_delay: 0.2, vibrato_rate: 5.2 },
            amp: Shape { attack: 0.05, decay: 0.4, sustain: 0.7, release: 0.15, ..Default::default() },
            ..Default::default()
        },
    );
}

pub const DEMO: Demo = Demo {
    id: "glasshouse",
    title: "Glasshouse",
    blurb: "Fast, soft drum and bass with a long melody on top.",
    bpm: 174.0,
    beat: BEAT,
    bars: BARS as f64,
    ring: 3.8,
    gain: 0.9,
    room: Room { seconds: 2.2, wait: 0.02, bright: 9000.0, dark: 1800.0, low: 240.0, seed: 17, level: 1.0 },
    compose,
    draw,
    wire,
};
