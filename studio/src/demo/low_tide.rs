//! Low Tide: slow ambient in D flat. Two-bar chords drift past while a felt piano and glass bells answer each other,
//! with a heartbeat that only arrives once the water is up.

use super::control::{Ride, Shape};
use super::desk::{Chorus, Desk, Echo, Pad, Strip, Voice};
use super::kit::{self, Sample};
use super::room::Room;
use super::theory::{chord, midi, Score, Touch};
use super::waves::Wave;
use super::Demo;
use std::f64::consts::PI;

const BEAT: f64 = 60.0 / 72.0;
const BARS: usize = 24;

fn bar(count: f64) -> f64 {
    count * BEAT * 4.0
}

/// Each chord lasts two bars: its low note, the chord above it and the notes the ripples use.
const CHORDS: [[&str; 3]; 12] = [
    ["Db2", "Ab2 F3 C4 Eb4 Ab4", "F4 Ab4 C5 Eb5"],
    ["Bb1", "F2 Ab3 C4 Eb4 F4", "F4 Ab4 C5 Eb5"],
    ["Gb1", "Db3 F3 Bb3 C4 Ab4", "F4 Ab4 Bb4 C5"],
    ["Ab1", "Eb3 Gb3 Bb3 Db4 F4", "F4 Bb4 Db5 Eb5"],
    ["F1", "Ab2 Db3 C4 Eb4 Ab4", "Eb4 Ab4 C5 F5"],
    ["Bb1", "F2 Db3 Ab3 C4 F4", "F4 Ab4 C5 Db5"],
    ["Eb2", "Bb2 Gb3 Db4 F4 Ab4", "F4 Ab4 Bb4 Db5"],
    ["Ab1", "Eb3 Gb3 Bb3 F4 Bb4", "Eb4 F4 Bb4 Db5"],
    ["Gb1", "Db3 F3 Bb3 C4 Ab4", "F4 Ab4 C5 F5"],
    ["F1", "Ab2 Db3 C4 Eb4 Ab4", "Eb4 Ab4 C5 Eb5"],
    ["Eb1", "Bb2 Gb3 Db4 F4 Bb4", "F4 Bb4 Db5 F5"],
    ["Ab1", "Eb3 Gb3 Bb3 Db4 F4", "F4 Ab4 Bb4 Eb5"],
];

const PIANO: [(usize, &str); 10] = [
    (4, "0 Ab4 6 6, 6 C5 4 5, 10 Eb5 10 7"),
    (6, "0 F4 6 5, 6 C5 4 5, 10 Bb4 10 6"),
    (8, "0 Ab4 6 6, 6 C5 4 6, 10 F5 8 8, 18 Eb5 6 6, 26 C5 6 5"),
    (10, "0 Bb4 6 6, 6 C5 4 5, 10 Ab4 12 7"),
    (12, "0 Ab5 6 8, 6 F5 4 6, 10 Eb5 10 7, 22 Db5 4 5, 26 Eb5 6 6"),
    (14, "0 F5 8 8, 10 Db5 4 5, 14 Bb4 12 6"),
    (16, "0 C5 6 7, 6 F5 4 7, 10 Ab5 10 9, 22 Bb5 4 6, 26 Ab5 6 7"),
    (18, "0 Eb5 6 7, 6 C5 4 6, 10 Ab4 10 6"),
    (20, "0 Bb4 6 6, 6 Db5 4 5, 10 F5 12 7"),
    (22, "0 Eb5 8 6, 10 Bb4 4 4, 14 Db5 12 5"),
];

fn compose() -> Score {
    let mut score = Score::new(BEAT, 0.5, 72);
    let s = &mut score;
    let grid = s.grid;

    for (index, [low, pad, _]) in CHORDS.into_iter().enumerate() {
        let at = index * 2;
        s.hold("pad", grid.at(at, 0.0), grid.bar() * 2.0 - 0.1, chord(pad), 1.0);
        if index > 0 {
            s.line("low", at, &format!("0 {low} 31 7"), 0);
        }
        let above = chord(pad)[2..].iter().map(|note| note + 12).collect();
        s.hold("air", grid.at(at, 0.0), grid.bar() * 2.0 - 0.1, above, 1.0);
        // A soft low piano note marks each change.
        if index > 1 {
            s.hit("piano", ("felt", [midi(low) + 12, 5, 0, 0]), grid.at(at, 0.0), 0.8, 0.0);
        }
    }
    s.hold("pad", grid.at(24, 0.0), 3.2, chord("Ab2 F3 C4 Eb4 Ab4"), 0.9);
    s.line("low", 24, "0 Db2 14 6", 0);
    for (step, note, pan) in [(0.0, 49, 0.0), (0.4, 68, -0.1), (0.9, 77, 0.1)] {
        s.hit("piano", ("felt", [note, 5, 0, 0]), grid.at(24, step), 0.8, pan);
    }
    s.hit("bells", ("glass", [92, 6, 0, 0]), grid.at(24, 4.0), 0.5, 0.4);

    for (at, text) in PIANO {
        for note in s.notes(at, text, 0) {
            let touch = if note.velocity > 0.7 {
                8
            } else if note.velocity > 0.6 {
                6
            } else {
                5
            };
            let slack = (s.dice.roll() - 0.5) * 0.02;
            let pan = f64::from(note.midi - 74) * 0.02;
            s.hit("piano", ("felt", [note.midi, touch, 0, 0]), note.time + slack, 0.7 + note.velocity * 0.4, pan);
        }
    }

    // Glass bells answer the piano an octave up, always between its notes.
    for at in (2..BARS).step_by(2) {
        let tones = chord(CHORDS[at / 2][2]);
        for (index, (step, tone)) in [(if at < 4 { 8.0 } else { 15.0 }, 3), (20.0, 1), (23.0, 2), (29.0, 0)].into_iter().enumerate() {
            if at < 6 && index > 1 {
                continue;
            }
            let (velocity, pan) = if index % 2 == 1 { (5, 0.55) } else { (7, -0.55) };
            s.hit("bells", ("glass", [tones[tone] + 12, velocity, 0, 0]), grid.at(at, step), 0.75, pan);
        }
    }

    // Ripples: quiet broken chords that swell and fall with the tide.
    for at in 8..22 {
        let tones = chord(CHORDS[at / 2][2]);
        let swell = (PI * (at as f64 - 7.0) / 15.5).sin();
        for (index, tone) in [0, 2, 1, 3, 2, 1, 3, 2].into_iter().enumerate() {
            let note = tones[tone] + if index == 3 { 12 } else { 0 };
            let time = grid.at(at, index as f64 * 2.0) + (s.dice.roll() - 0.5) * 0.012;
            let gain = swell * (0.75 + s.dice.roll() * 0.25);
            let pan = (at as f64 * 1.7 + index as f64).sin() * 0.7;
            s.hit("ripples", ("drop", [note, if index % 4 == 0 { 7 } else { 5 }, 0, 0]), time, gain, pan);
        }
    }

    for (at, step, note) in [(0, 5, 80), (0, 11, 84), (1, 4, 87), (1, 13, 84)] {
        let pan = if step % 2 == 1 { 0.4 } else { -0.4 };
        s.hit("bells", ("glass", [note, 5, 0, 0]), grid.at(at, f64::from(step)), 0.8, pan);
    }

    // Heartbeat, and a brush of noise on the off-beat.
    s.drums("kick", "heart", [6, 12], "7...5...6...5...", Touch::default());
    s.drums("kick", "heart", [12, 20], "9...7...8...7...", Touch::default());
    s.drums("kick", "heart", [20, 23], "7...5...6...5...", Touch::default());
    s.drums("brush", "brush", [10, 21], "....4.....2.5..2", Touch { loose: 0.01, pan: 0.2, ..Default::default() });
    s.drums("brush", "tick", [12, 20], "..3...4...3...45", Touch { gain: 0.5, loose: 0.01, pan: -0.35, shift: 0.0 });

    // Waves break at each change of chord.
    for at in (0..BARS).step_by(4) {
        s.hit("sea", ("wave", [0; 4]), grid.at(at, 0.0), if at == 12 || at == 16 { 1.0 } else { 0.7 }, 0.0);
    }
    // Spray: tiny high grains, more of them as the tide rises.
    for step in 0..BARS * 16 {
        let place = step as f64 / (BARS * 16) as f64;
        if s.dice.roll() < 0.06 + 0.3 * (PI * place).sin().powi(2) {
            let note = [92, 94, 97, 99, 101, 104][(s.dice.roll() * 6.0) as usize];
            let time = grid.at(step / 16, (step % 16) as f64) + s.dice.roll() * 0.1;
            let gain = 0.3 + s.dice.roll() * 0.7;
            let pan = s.dice.roll() * 1.6 - 0.8;
            s.hit("spray", ("glass", [note, 3, 0, 0]), time, gain, pan);
        }
    }
    score.finish()
}

fn draw(rate: f64, name: &str, [a, b, ..]: [i32; 4]) -> Sample {
    let (note, velocity) = (f64::from(a), f64::from(b) / 9.0);
    match name {
        "heart" => kit::kick(rate, kit::Kick { low: 49.0, drop: 45.0, snap: 0.02, sag: 14.0, hold: 0.03, decay: 0.16, drive: 1.1, click: 0.04, seconds: 0.8 }),
        "brush" => kit::shaker(rate, 0.035, 0.07, 3800.0),
        "tick" => kit::hat(rate, kit::Hat { decay: 0.03, floor: 6500.0, seed: 47, ..Default::default() }),
        "wave" => kit::surf(rate, bar(4.0)),
        "felt" => kit::felt(rate, note, velocity, 4.5),
        "glass" => kit::glass(rate, note, velocity, if a > 90 { 1.2 } else { 2.8 }),
        "drop" => {
            kit::pluck(rate, kit::Pluck { note, velocity, open: 4200.0, rest: 480.0, shut: 0.16, q: 0.8, decay: 0.4, length: 0.5, release: 0.12, width: 0.5 })
        }
        _ => unreachable!("No such sound: {name}"),
    }
}

fn wire(desk: &mut Desk) {
    desk.echo(Echo { time: BEAT * 0.75, feedback: 0.5, low: 350.0, high: 3600.0, level: 0.8, wet: 0.5 });
    desk.strip(Strip { level: 0.46, room: 0.05, ..Default::default() }).hits("kick");
    desk.strip(Strip { level: 0.5, room: 0.3, ..Default::default() }).hits("brush");
    desk.strip(Strip { level: 0.15, room: 0.12, ..Default::default() }).hits("sea");
    desk.strip(Strip { level: 0.42, room: 0.4, echo: 0.3, ..Default::default() }).hits("spray");
    desk.strip(Strip { level: 0.38, room: 0.4, echo: 0.16, duck: 0.1, ..Default::default() }).hits("piano");
    desk.strip(Strip { level: 0.32, room: 0.6, echo: 0.4, ..Default::default() }).hits("bells");
    desk.strip(Strip { level: 0.26, room: 0.45, echo: 0.3, duck: 0.2, highpass: 250.0, chorus: Some(Chorus::default()), ..Default::default() }).hits("ripples");
    desk.strip(Strip {
        level: 0.19,
        room: 0.5,
        duck: 0.4,
        release: Some(0.5),
        highpass: 110.0,
        fade: Some(Ride(vec![(0.0, 0.55), (bar(6.0), 0.7), (bar(12.0), 1.0), (bar(20.0), 0.9), (bar(24.0), 0.6)])),
        lowpass: Some(Ride(vec![
            (0.0, 420.0),
            (bar(4.0), 800.0),
            (bar(8.0), 1100.0),
            (bar(12.0), 3200.0),
            (bar(16.0), 5200.0),
            (bar(20.0), 1200.0),
            (bar(24.0), 600.0),
            (bar(26.0), 300.0),
        ])),
        chorus: Some(Chorus { speed: 0.23, depth: 0.003, ..Default::default() }),
        ..Default::default()
    })
    .pad("pad", Pad { wave: Wave::Saw, spread: 8.0, amp: Shape { attack: 1.5, decay: 2.0, sustain: 0.9, release: 0.7, ..Default::default() } });
    desk.strip(Strip {
        level: 0.06,
        room: 0.9,
        echo: 0.2,
        fade: Some(Ride(vec![(0.0, 0.15), (bar(8.0), 0.5), (bar(14.0), 1.0), (bar(20.0), 0.6), (bar(24.0), 0.2)])),
        chorus: Some(Chorus { speed: 0.31, depth: 0.0035, ..Default::default() }),
        ..Default::default()
    })
    .pad("air", Pad { wave: Wave::Triangle, spread: 10.0, amp: Shape { attack: 2.4, decay: 2.0, sustain: 0.9, release: 0.9, ..Default::default() } });
    desk.strip(Strip { level: 0.25, duck: 0.6, release: Some(0.45), fade: Some(Ride(vec![(bar(2.0), 0.35), (bar(8.0), 1.0)])), ..Default::default() }).line(
        "low",
        Voice {
            waves: vec![(Wave::Sine, 0.8, 0.0, 0.0), (Wave::Triangle, 0.25, 1.0, 3.0)],
            amp: Shape { attack: 0.5, decay: 1.0, sustain: 0.9, release: 0.5, touch: 0.5, ..Default::default() },
            ..Default::default()
        },
    );
}

pub const DEMO: Demo = Demo {
    id: "low-tide",
    title: "Low Tide",
    blurb: "Slow ambient with felt piano, glass bells and the sea.",
    bpm: 72.0,
    beat: BEAT,
    bars: BARS as f64,
    ring: 7.0,
    gain: 1.35,
    room: Room { seconds: 3.8, wait: 0.03, bright: 8000.0, dark: 1600.0, low: 180.0, seed: 9, level: 1.0 },
    compose,
    draw,
    wire,
};
