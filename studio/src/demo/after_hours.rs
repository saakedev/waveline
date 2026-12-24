//! After Hours: slow nu-disco in A dorian. Four chords, a clave-shaped hook on electric piano, and a bass that walks
//! back to the top of every loop.

use super::control::{Bend, Ride, Shape};
use super::desk::{Chorus, Desk, Echo, Pad, Strip, Voice};
use super::kit::{self, Sample};
use super::room::Room;
use super::theory::{chord, Score, Touch};
use super::waves::Wave;
use super::Demo;

const BEAT: f64 = 0.56;
const BARS: usize = 36;

struct Chord {
    stab: &'static str,
    pad: &'static str,
    arp: &'static str,
}

const CHORDS: [Chord; 5] = [
    Chord { stab: "G3 B3 C4 E4", pad: "A2 G3 B3 C4 E4", arp: "E5 G5 B5 C6" },
    Chord { stab: "F#3 B3 C4 E4", pad: "A2 F#3 B3 C4 E4", arp: "E5 F#5 A5 C6" },
    Chord { stab: "E3 A3 C4 G4", pad: "C3 E3 A3 C4 G4", arp: "E5 G5 A5 C6" },
    Chord { stab: "D3 G3 B3 F#4", pad: "B2 D3 G3 B3 F#4", arp: "D5 F#5 G5 B5" },
    Chord { stab: "D3 G#3 B3 G4", pad: "B2 D3 G#3 B3 G4", arp: "D5 E5 G#5 B5" },
];
const LOOP: [usize; 8] = [0, 1, 2, 3, 0, 1, 2, 4];

const BASS: [&str; 4] = [
    "0 A1 2.4 9, 3 A1 .9 5, 6 A2 1.4 7, 8 A1 1.5 7, 10 G1 1.5 6, 12 A1 1.8 8, 14 E2 .8 5, 15 G2 .7 6",
    "0 D2 2.4 9, 3 D2 .9 5, 6 D3 1.4 7, 8 D2 1.5 7, 10 C2 1.5 6, 12 D2 1.8 8, 14 A1 .8 6, 15 G1 .7 6",
    "0 F1 2.4 9, 3 F1 .9 5, 6 F2 1.4 7, 8 F1 1.5 7, 10 E2 1.5 6, 12 F1 1.8 8, 14 C2 .8 5, 15 B1 .7 6",
    "0 E1 2.4 9, 3 E1 .9 5, 6 E2 1.4 7, 8 E1 1.5 7, 10 D2 1.5 6, 12 E1 1.8 8, 14 G1 .8 6, 15 G#1 .7 7",
];

const HOOK: [&str; 8] = [
    "0 E5 2.6 8, 3 G5 2.6 7, 6 A5 3.6 9, 10 G5 1.7 6, 12 E5 3 7",
    "2 D5 1.6 6, 4 E5 1.6 7, 6 D5 1.6 6, 8 B4 6 8",
    "0 C5 2.6 8, 3 E5 2.6 7, 6 G5 3.6 9, 10 E5 1.7 6, 12 D5 3 7",
    "2 B4 1.6 6, 4 D5 1.6 7, 6 B4 1.6 6, 8 G4 6 8",
    "0 E5 2.6 8, 3 G5 2.6 7, 6 A5 3.6 9, 10 G5 1.7 6, 12 E5 3 7",
    "2 D5 1.6 6, 4 E5 1.6 7, 6 G5 1.6 7, 8 F#5 6 8",
    "0 A5 2.6 9, 3 G5 2.6 7, 6 E5 3.6 8, 10 C5 1.7 6, 12 D5 3 7",
    "2 E5 1.6 7, 4 D5 1.6 6, 6 C5 1.6 6, 8 B4 4 8, 14 D5 1.5 6",
];

const STRINGS: [&str; 8] =
    ["0 E5 15.8 7", "0 F#5 15.8 7", "0 G5 15.8 8", "0 B5 15.8 8", "0 E5 15.8 7", "0 F#5 15.8 8", "0 A5 15.8 9", "0 G#5 11.8 9, 12 B5 3.8 8"];

fn play(score: &mut Score, bar: usize, text: &str, gain: f64, bright: i32) {
    for note in score.notes(bar, text, 0) {
        // Three touches and a few lengths are enough, and keep the number of sounds to draw low.
        let touch = if note.velocity > 0.8 {
            9
        } else if note.velocity > 0.6 {
            7
        } else {
            5
        };
        let held = [2, 3, 4, 7, 14].into_iter().find(|size| f64::from(*size) * score.grid.sixteenth() >= note.length * 0.95).unwrap_or(14);
        let gain = gain * note.velocity * 9.0 / f64::from(touch);
        score.hit("keys", ("key", [note.midi, held, touch, bright]), note.time, gain, f64::from(note.midi - 74) * 0.015);
    }
}

fn compose() -> Score {
    let mut score = Score::new(BEAT, 0.56, 107);
    let s = &mut score;
    let grid = s.grid;
    let touch = |gain| Touch { gain, ..Default::default() };
    let hat = |gain| Touch { gain, loose: 0.004, pan: 0.15, shift: 0.0 };

    // Drums
    s.drums("kick", "kick", [0, 16], "9...8...9...8...", touch(1.0));
    s.drums("kick", "kick", [20, 35], "9...8...9...8...", touch(1.0));
    s.drums("kick", "kick", [35, 36], "9...8...9.......", touch(1.0));
    s.hit("kick", ("kick", [0; 4]), grid.at(16, 0.0), 1.0, 0.0);
    s.hit("kick", ("kick", [0; 4]), grid.at(36, 0.0), 0.9, 0.0);
    s.drums("drums", "clap", [4, 16], "....8.......8...", touch(0.56));
    s.drums("drums", "clap", [20, 34], "....8.......8...", touch(0.6));
    s.drums("drums", "hat", [0, 8], "3.5.3.5.3.5.3.52", hat(0.24));
    s.drums("drums", "hat", [8, 16], "5274527453745275", hat(0.24));
    s.drums("drums", "hat", [16, 19], "..3...3...3...3.", hat(0.24));
    s.drums("drums", "hat", [20, 32], "5274527453745275", hat(0.25));
    s.drums("drums", "hat", [32, 36], "3.5.3.5.3.5.3.52", hat(0.22));
    for bars in [[4, 16], [20, 34]] {
        s.drums("drums", "open", bars, "..7...7...7...8.", Touch { gain: 0.22, pan: -0.1, ..Default::default() });
    }
    for bars in [[8, 16], [20, 32]] {
        s.drums("perc", "shaker", bars, "3265326532653264", Touch { gain: 0.22, loose: 0.006, pan: -0.45, shift: -0.012 });
        s.drums("perc", "low", bars, ".......5..7.....", Touch { gain: 0.3, loose: 0.006, pan: 0.35, shift: 0.0 });
        s.drums("perc", "high", bars, "..4..........5.6 ..4...5......5.4", Touch { gain: 0.26, loose: 0.006, pan: 0.5, shift: 0.0 });
        s.drums("perc", "rim", bars, "...5......4..... ...5......4....5", Touch { gain: 0.2, loose: 0.003, pan: -0.3, shift: 0.0 });
    }
    for bar in [7, 15, 27, 31] {
        s.drums("perc", "high", [bar, bar + 1], "........5.6.7.88", Touch { gain: 0.3, pan: 0.4, loose: 0.006, shift: 0.0 });
        s.drums("drums", "clap", [bar, bar + 1], "..............56", touch(0.4));
    }
    s.drums("drums", "clap", [18, 19], "........3...4...", touch(0.4));
    s.drums("drums", "clap", [19, 20], "4.4.5.5.6677....", touch(0.42));
    for (bar, gain) in [(8, 0.3), (20, 0.3), (28, 0.2), (36, 0.16)] {
        s.hit("perc", ("crash", [0; 4]), grid.at(bar, 0.0), gain, 0.0);
    }
    for bar in [8, 20, 28] {
        s.hit("perc", ("swell", [0; 4]), grid.at(bar, 0.0) - 2.2, 0.2, 0.0);
    }
    s.hit("perc", ("rise", [0; 4]), grid.at(18, 0.0), 0.26, 0.0);
    s.hit("kick", ("boom", [0; 4]), grid.at(16, 0.0), 0.5, 0.0);

    // Chords
    for bar in (0..BARS).filter(|bar| !(16..20).contains(bar)) {
        let steps: &[(f64, i32, i32)] =
            if bar % 2 == 1 { &[(3.0, 12, 6), (6.0, 26, 8), (10.0, 12, 6), (14.0, 12, 7)] } else { &[(3.0, 12, 6), (6.0, 26, 8), (11.0, 12, 5)] };
        for (step, length, velocity) in steps {
            s.hit("stabs", ("stab", [LOOP[bar % 8] as i32, *length, *velocity, 0]), grid.at(bar, *step), 1.0, 0.0);
        }
    }
    for bar in 0..BARS {
        let quiet = !(8..32).contains(&bar);
        let notes = chord(CHORDS[LOOP[bar % 8]].pad);
        s.hold("pad", grid.at(bar, 0.0), grid.bar() * 0.97, notes, if quiet { 0.7 } else { 1.0 });
    }
    s.hold("pad", grid.at(36, 0.0), 1.4, chord("A2 G3 B3 C4 E4"), 0.8);
    for bar in 0..4 {
        play(s, bar, &format!("0 {} 11 5", CHORDS[LOOP[bar]].stab.replace(' ', "+")), 0.5, 3);
    }

    // Bass
    for bar in (4..35).filter(|bar| !(16..20).contains(bar)) {
        s.line("bass", bar, BASS[bar % 4], 0);
    }
    s.line("bass", 16, "0 A1 16 6, 16 D2 16 6, 32 F1 16 6, 48 E1 11.5 7", 0);
    s.line("bass", 35, "0 E1 2.4 8, 6 E2 1.4 7, 8 E1 2 7, 16 A1 8 8", 0);

    // Hook
    play(s, 4, HOOK[0], 0.62, 4);
    play(s, 5, HOOK[1], 0.62, 4);
    for (from, bright, up) in [(8, 5, 0), (20, 6, 12)] {
        for (bar, text) in HOOK.iter().enumerate() {
            play(s, from + bar, text, 0.92, bright);
            s.line("lead", from + bar, text, up);
        }
    }
    play(s, 16, "0 E5 6 5, 6 G5 6 5, 12 A5 8 6", 0.8, 4);
    play(s, 17, "8 B4 7 5", 0.8, 4);
    play(s, 18, "0 C5 6 5, 6 E5 6 6, 12 G5 8 7", 0.8, 4);
    play(s, 19, "4 F#5 6 6, 8 B5 4 7", 0.8, 5);
    play(s, 28, HOOK[0], 0.85, 5);
    play(s, 30, HOOK[2], 0.85, 5);
    play(s, 29, "8 E5 1.6 6, 10 D5 1.6 6, 12 B4 3 7", 0.8, 5);
    play(s, 31, "8 D5 1.6 6, 10 B4 1.6 6, 12 G4 3 7", 0.8, 5);
    play(s, 32, "6 A5 3.6 6, 10 G5 1.7 5, 12 E5 3 5", 0.7, 4);
    play(s, 34, "6 G5 3.6 6, 10 E5 1.7 5, 12 D5 3 5", 0.6, 4);
    play(s, 36, "0 G3+B3+C4+E4 14 5, .5 A4 14 4, 1 E5 14 5", 0.75, 3);

    // Second time round: strings on top, a rhythm guitar and running broken chords.
    for (bar, text) in STRINGS.iter().enumerate() {
        s.line("strings", 20 + bar, text, 0);
    }
    for bar in 20..32 {
        for (step, velocity) in [(0, 4), (2, 6), (3, 8), (6, 7), (7, 4), (10, 8), (12, 5), (13, 7), (15, 5)] {
            s.hit("guitar", ("chop", [LOOP[bar % 8] as i32, velocity, 0, 0]), grid.at(bar, f64::from(step)), 1.0, 0.0);
        }
    }
    for bar in 22..28 {
        let tones = chord(CHORDS[LOOP[bar % 8]].arp);
        for (step, tone) in [0, 2, 1, 3, 2, 0, 3, 1, 2, 3, 0, 2, 1, 3, 2, 1].into_iter().enumerate() {
            let velocity = if step % 4 == 2 { 8 } else { 5 };
            let pan = if step % 2 == 1 { 0.6 } else { -0.6 };
            s.hit("arp", ("pluck", [tones[tone], velocity, 0, 0]), grid.at(bar, step as f64), 0.8, pan);
        }
    }
    score.finish()
}

fn draw(rate: f64, name: &str, [a, b, c, d]: [i32; 4]) -> Sample {
    let [first, second, third, fourth] = [a, b, c, d].map(f64::from);
    match name {
        "kick" => kit::kick(
            rate,
            kit::Kick { low: 50.0, drop: 140.0, snap: 0.015, sag: 34.0, hold: 0.05, decay: 0.115, drive: 1.7, click: 0.3, ..Default::default() },
        ),
        "boom" => kit::boom(rate, 42.0, 0.55),
        "clap" => kit::clap(rate, 1250.0, 0.085, 21),
        "hat" => kit::hat(rate, kit::Hat { decay: 0.019, floor: 5400.0, ..Default::default() }),
        "open" => kit::hat(rate, kit::Hat { decay: 0.06, hold: 0.07, floor: 5000.0, air: 0.5, seed: 44, ..Default::default() }),
        "shaker" => kit::shaker(rate, 0.02, 0.03, 5600.0),
        "low" => kit::conga(rate, 53.0, 0.17, 0.25, 61),
        "high" => kit::conga(rate, 60.0, 0.12, 0.25, 63),
        "rim" => kit::rim(rate, 1720.0, 71),
        "crash" => kit::cymbal(rate, kit::Cymbal { decay: 0.75, ..Default::default() }),
        "swell" => kit::cymbal(rate, kit::Cymbal { decay: 0.5, strike: 0.0, seconds: Some(2.2), seed: 85, ..Default::default() }).reversed(),
        "rise" => kit::riser(rate, BEAT * 7.5, [350.0, 9000.0], 2.2, 91),
        "stab" => {
            let notes = chord(CHORDS[a as usize].stab);
            kit::stab(rate, &kit::Stab { notes, length: second / 100.0, velocity: third / 9.0, open: 5200.0, rest: 520.0, ..Default::default() })
        }
        "key" => {
            let length = second * BEAT / 4.0 * 0.92;
            kit::keys(rate, kit::Keys { note: first, length, velocity: third / 9.0, bright: fourth / 5.0, decay: 1.1, release: 0.09 })
        }
        "chop" => {
            let notes: Vec<i32> = chord(CHORDS[a as usize].stab)[1..].iter().map(|note| note + 12).collect();
            kit::chop(rate, &notes, second / 9.0)
        }
        "pluck" => kit::pluck(rate, kit::Pluck { note: first, velocity: second / 9.0, ..Default::default() }),
        _ => unreachable!("No such sound: {name}"),
    }
}

fn wire(desk: &mut Desk) {
    let bar = |count: f64| count * BEAT * 4.0;
    desk.echo(Echo { time: BEAT * 0.75, feedback: 0.42, level: 0.8, ..Default::default() });
    desk.strip(Strip { level: 0.5, ..Default::default() }).hits("kick");
    desk.strip(Strip { level: 1.0, room: 0.16, ..Default::default() }).hits("drums");
    desk.strip(Strip { level: 1.0, room: 0.25, duck: 0.2, ..Default::default() }).hits("perc");
    desk.strip(Strip {
        level: 0.46,
        room: 0.22,
        echo: 0.24,
        duck: 0.25,
        highpass: 180.0,
        chorus: Some(Chorus { speed: 0.7, depth: 0.0011, mix: 0.5 }),
        ..Default::default()
    })
    .hits("keys");
    desk.strip(Strip { level: 0.37, room: 0.12, duck: 0.2, ..Default::default() }).hits("guitar");
    desk.strip(Strip { level: 0.12, room: 0.3, echo: 0.35, duck: 0.3, highpass: 500.0, ..Default::default() }).hits("arp");
    desk.strip(Strip {
        level: 0.42,
        room: 0.22,
        echo: 0.1,
        duck: 0.45,
        highpass: 170.0,
        lowpass: Some(Ride(vec![(0.0, 1300.0), (bar(4.0), 3200.0), (bar(8.0), 11_000.0), (bar(30.0), 11_000.0), (bar(36.0), 900.0)])),
        ..Default::default()
    })
    .hits("stabs");
    desk.strip(Strip {
        level: 0.12,
        room: 0.3,
        duck: 0.6,
        highpass: 150.0,
        lowpass: Some(Ride(vec![
            (0.0, 500.0),
            (bar(8.0), 1300.0),
            (bar(16.0), 1500.0),
            (bar(17.0), 900.0),
            (bar(20.0), 6500.0),
            (bar(20.5), 1900.0),
            (bar(30.0), 1900.0),
            (bar(37.0), 400.0),
        ])),
        chorus: Some(Chorus::default()),
        ..Default::default()
    })
    .pad("pad", Pad { wave: Wave::Saw, spread: 7.0, amp: Shape { attack: 0.12, decay: 0.5, sustain: 0.85, release: 0.12, ..Default::default() } });
    desk.strip(Strip { level: 0.32, duck: 0.55, release: Some(0.2), ..Default::default() }).line(
        "bass",
        Voice {
            waves: vec![(Wave::Triangle, 0.7, 0.0, 0.0), (Wave::Saw, 0.42, 0.0, 0.0), (Wave::Square, 0.1, 0.0, 5.0)],
            bend: Bend { glide: 0.012, ..Default::default() },
            amp: Shape { attack: 0.004, decay: 0.25, sustain: 0.72, release: 0.035, touch: 0.5, ..Default::default() },
            cutoff: Some(Shape { base: 220.0, amount: 1500.0, attack: 0.003, decay: 0.1, sustain: 0.2, release: 0.05, touch: 1.0 }),
            q: 4.5,
            drive: 1.6,
            ..Default::default()
        },
    );
    desk.strip(Strip { level: 0.14, room: 0.3, echo: 0.35, duck: 0.25, highpass: 250.0, ..Default::default() }).line(
        "lead",
        Voice {
            waves: vec![(Wave::Square, 0.4, 0.0, 0.0), (Wave::Saw, 0.3, 0.0, 6.0)],
            bend: Bend { glide: 0.018, vibrato: 0.14, vibrato_delay: 0.2, vibrato_rate: 5.2 },
            amp: Shape { attack: 0.012, decay: 0.3, sustain: 0.6, release: 0.07, ..Default::default() },
            cutoff: Some(Shape { base: 500.0, amount: 2600.0, attack: 0.01, decay: 0.25, sustain: 0.4, release: 0.1, touch: 1.0 }),
            q: 3.0,
            ..Default::default()
        },
    );
    desk.strip(Strip {
        level: 0.12,
        room: 0.45,
        duck: 0.35,
        highpass: 400.0,
        lowpass: Some(Ride(vec![(0.0, 5200.0)])),
        chorus: Some(Chorus::default()),
        ..Default::default()
    })
    .line(
        "strings",
        Voice {
            waves: vec![(Wave::Saw, 0.4, 0.0, -8.0), (Wave::Saw, 0.4, 0.0, 7.0), (Wave::Saw, 0.3, -1.0, 0.0)],
            bend: Bend { glide: 0.05, vibrato: 0.18, vibrato_delay: 0.1, vibrato_rate: 5.6 },
            amp: Shape { attack: 0.16, decay: 0.4, sustain: 0.85, release: 0.16, ..Default::default() },
            ..Default::default()
        },
    );
}

pub const DEMO: Demo = Demo {
    id: "after-hours",
    title: "After Hours",
    blurb: "Slow disco with a round bass and an electric piano hook.",
    bpm: 107.14,
    beat: BEAT,
    bars: BARS as f64,
    ring: 3.8,
    gain: 0.94,
    room: Room { seconds: 1.9, wait: 0.018, bright: 7000.0, dark: 1400.0, low: 220.0, seed: 7, level: 0.9 },
    compose,
    draw,
    wire,
};
