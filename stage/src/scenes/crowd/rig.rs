//! The seven lamps over the room, and one behind you. They do what the song does: one of them for a voice, all of them for a chorus. The
//! bass opens them, the snare hands the light from some to the others, they go somewhere new on the bar, and when the
//! floor rolls up they stand in the middle of the ring and light it all the way round.

use super::ring::{Ring, APART, PEOPLE};
use crate::frame::{ease, Frame};
use crate::math::{blend, glide, length, mix, normal, smoothstep, sub, toward, V3, V4};
use std::f64::consts::TAU;

pub const LAMPS: usize = 8;
/// The one behind you, that passes over the backs in front of you every few bars.
const BEHIND: usize = 7;
const OVER: f64 = 7.0;
/// Where they hang: across the room, how high, and how far ahead of the lens. The one in the middle is the one that
/// stays when all others go.
const HANG: [V3; LAMPS] =
    [[-8.5, 6.0, 5.0], [-6.0, 6.6, 11.0], [-3.2, 4.8, 17.0], [0.0, 7.4, 8.0], [3.2, 4.8, 17.0], [6.0, 6.6, 11.0], [8.5, 6.0, 5.0], [0.0, 5.0, -4.5]];
/// How far ahead of the lens the one lamp falls on the floor that they leave free.
pub const AWAY: f64 = 2.5;
/// Which of them comes on when.
const ORDER: [f64; LAMPS] = [5.0, 3.0, 1.0, 0.0, 2.0, 4.0, 6.0, 9.0];
/// Where they can all point: across the floor and ahead for the outermost, how far ahead for the middle, and how high.
/// Together on one place, crossing, spread out flat, close by, and over everybody's heads.
const LOOKS: [V4; 5] = [[3.4, 3.2, 5.5, 1.3], [-5.0, 3.6, 7.0, 1.3], [7.0, 4.6, 4.0, 1.3], [4.2, 2.6, 3.2, 1.3], [9.0, 2.0, 2.0, 6.5]];

/// In the ring: how far ahead each of them hangs and points. All different, or they would be the spokes of a wheel.
const DEEP: [[f64; 2]; LAMPS] = [[8.0, 2.6], [14.0, 8.5], [10.0, 4.4], [15.0, 9.5], [7.0, 3.4], [12.0, 6.5], [9.0, 5.2], [0.0, 0.0]];

#[derive(Clone, Copy, Default)]
struct Lamp {
    /// What it points at: along the row, ahead of the lens and above the floor. And how fast that moves.
    aim: V3,
    speed: V3,
    light: f64,
    /// How loud the notes are that are its own.
    sings: f64,
}

pub struct Rig {
    lamps: [Lamp; LAMPS],
    look: usize,
    bars: f64,
    /// On the beat they go a little further one way, and on the next one back.
    beats: i64,
    /// The snare has handed the light to the others.
    others: bool,
    was: f64,
    /// How wide the bass has opened them, and how many are on.
    open: f64,
    on: f64,
    burst: f64,
    /// How far round the ring they have gone.
    round: f64,
    rounds: f64,
    chapter: i64,
    /// The one in the middle is the cold one. It changes at once: halfway between them lies a brown.
    cold: bool,
    colours: [V3; LAMPS],
    /// Goes to how hard the floor was hit, and is gone in half a second: they are wide open, and white.
    flare: f64,
    /// How far the one behind you has passed, 0 to 1, and which way it goes.
    passes: f64,
    way: f64,
}

/// How the lamps stand, as the shaders want it.
#[derive(Default)]
pub struct Told {
    pub from: [V3; LAMPS],
    pub along: [V3; LAMPS],
    /// How much wider for every step, and how far until it has arrived.
    pub beam: [[f64; 2]; LAMPS],
    /// Its colour, as bright as it is.
    pub tint: [V3; LAMPS],
}

/// What the room knows that they need.
pub struct Cue {
    pub hold: f64,
    /// How long they have waited, 0 to 1: the one lamp draws in.
    pub waits: f64,
    pub drive: f64,
    pub full: f64,
    pub tender: f64,
    /// A tender song: the one lamp is the cold one, against all the warm lights in their hands.
    pub ballad: f64,
    pub slam: Option<f64>,
    /// The last beat before it has to come: no light at all.
    pub dark: f64,
    pub pit: f64,
    pub calm: bool,
}

/// A colour at full strength: what is dim in it is dimmer, so that an orange is an amber and never a brown.
fn clear(colour: V3) -> V3 {
    let most = colour.iter().copied().fold(1e-3, f64::max);
    colour.map(|part| (part / most).powf(1.7))
}

/// Three colours that belong to this light: one for most of the lamps, the one that is least like it, and a cold one
/// against them.
fn chosen(stops: &[V3; 5], part: i64) -> [V3; 3] {
    let all = stops.map(clear);
    let first = all[(part * 2).rem_euclid(5) as usize];
    let apart = |a: &V3| length(sub(*a, first));
    let second = *all.iter().max_by(|a, b| apart(a).total_cmp(&apart(b))).unwrap_or(&first);
    let cold = |a: &V3| a[2] + 0.4 * a[1] - a[0];
    let mut third = *all.iter().max_by(|a, b| cold(a).total_cmp(&cold(b))).unwrap_or(&first);
    if cold(&third) > 0.0 {
        third = blend(third, [0.16, 0.55, 1.0], 0.6);
    }
    [first, second, third]
}

impl Rig {
    pub fn new() -> Self {
        let mut lamps = [Lamp::default(); LAMPS];
        lamps.iter_mut().enumerate().for_each(|(i, lamp)| lamp.aim = [HANG[i][0] * 0.6, 1.2, 7.0]);
        Self {
            lamps,
            look: 0,
            bars: 0.0,
            beats: 0,
            others: false,
            was: 0.0,
            open: 0.0,
            on: 1.0,
            burst: 0.0,
            round: 0.0,
            rounds: 0.0,
            chapter: 0,
            cold: false,
            colours: [[1.0, 0.4, 0.1]; LAMPS],
            flare: 0.0,
            passes: 1.0,
            way: 1.0,
        }
    }

    pub fn step(&mut self, frame: &Frame, stops: &[V3; 5], cue: &Cue, ring: &Ring) -> Told {
        let dt = frame.dt;
        let snare = frame.hits.mid > self.was + 0.3;
        self.was = frame.hits.mid;
        if snare && cue.drive > 0.4 {
            self.others = !self.others;
        }
        if frame.beat {
            self.beats += 1;
            self.rounds += 0.5;
        }
        // Somewhere new with every new part, every few bars while it drives, and when the floor goes.
        if frame.beat && self.beats % 4 == 0 {
            self.bars += 0.4 + cue.drive;
        }
        if cue.slam.is_some() || frame.chapters != self.chapter || self.bars >= 5.0 {
            // When the floor goes they are on the people.
            self.look = if cue.slam.is_some() { 2 } else { (self.look + 1) % LOOKS.len() };
            (self.bars, self.chapter) = (0.0, frame.chapters);
        }
        self.burst = cue.slam.unwrap_or(0.0).max(self.burst * (-dt / 2.4).exp());
        glide(&mut self.open, (0.9 * frame.hits.low).max(0.7 * frame.hits.bass), dt, 0.05, 0.28);
        let loud = (cue.drive * (0.35 + 0.65 * cue.full)).max(smoothstep(0.05, 0.25, self.burst));
        let on = 1.0 + 6.0 * loud * (1.0 - cue.hold) * (1.0 - frame.rest);
        glide(&mut self.on, on, dt, if cue.slam.is_some() || self.burst > 0.1 { 0.06 } else { 0.5 }, 0.5);
        let roll = ring.roll();
        self.flare = cue.slam.unwrap_or(0.0).max(self.flare * (-dt / 0.32).exp());
        // Every four bars, as long as it drives.
        if frame.beat && self.beats % 16 == 8 && cue.drive > 0.5 && roll < 0.05 && cue.hold < 0.2 {
            (self.passes, self.way) = (0.0, -self.way);
        }
        self.passes = (self.passes + dt * if frame.bpm > 30.0 { frame.bpm / 60.0 } else { 2.0 } / 6.0).min(1.0);
        let three = chosen(stops, self.chapter);
        self.cold = cue.ballad > if self.cold { 0.3 } else { 0.7 };
        toward(&mut self.round, self.rounds, ease(dt, 0.18));

        let mut told = Told::default();
        for i in 0..LAMPS {
            let f = i as f64 / (OVER - 1.0) * 2.0 - 1.0;
            let (middle, behind) = (i == 3, i == BEHIND);
            // Each has its own pitches, and answers to them.
            let band = ((i as f64 + 0.5) / LAMPS as f64 * 52.0) as usize + 4;
            let heard = frame.lift[band - 2..band + 3].iter().copied().fold(0.0, f32::max);
            let lamp = &mut self.lamps[i];
            glide(&mut lamp.sings, f64::from(heard), dt, 0.06, 0.45);

            let [side, far, near, high] = LOOKS[self.look];
            let back = if self.beats % 2 == 0 { 1.0 } else { -1.0 };
            let goes = back * 0.9 * cue.drive * (1.0 - cue.hold);
            // Over everybody's heads only some of them go: the outermost stay with the people.
            let [side, far, near, high] = if high > 3.0 && (f.abs() > 0.9 || middle) { LOOKS[2] } else { [side, far, near, high] };
            let mut aim = [f * side + goes * (1.0 + f.abs()), high + 0.8 * lamp.sings * f64::from(u8::from(high > 3.0)), mix(near, far, f.abs())];
            if middle {
                // By itself it follows the tune, and while they wait it stands on the floor they have left free.
                let side = mix((frame.centre - 0.42) * 16.0, (frame.quiet.line - 0.5) * 6.0, frame.quiet.amount);
                let tune = [side, 1.2, 5.0 + 0.12 * side];
                aim = blend(aim, tune, (1.0 - cue.drive).max(cue.tender));
                aim = blend(aim, [0.0, 0.0, AWAY], smoothstep(0.0, 0.5, cue.pit));
            }
            // Round the ring: every lamp has its own part of it, and on every beat they all go on a little.
            let whole = PEOPLE as f64 * APART;
            let round = [(f * 0.5 * (OVER - 1.0) + self.round) * whole / OVER, 1.2, DEEP[i][1]];
            // The nearest way there, which may be across the top.
            let nearest = lamp.aim[0] + (round[0] - lamp.aim[0] + whole / 2.0).rem_euclid(whole) - whole / 2.0;
            let rolled = smoothstep(0.25, 0.8, roll);
            aim = blend(aim, [nearest, round[1], round[2]], rolled);
            if rolled == 0.0 && lamp.aim[0].abs() > whole / 2.0 {
                lamp.aim[0] -= whole * (lamp.aim[0] / whole).round();
            }
            if behind {
                aim = [self.way * mix(-4.5, 4.5, self.passes), 1.3, 2.6];
                (lamp.aim, lamp.speed) = (aim, [0.0; 3]);
            }
            let quick = if cue.calm { 1.6 } else { mix(mix(1.8, 7.5, cue.drive), 11.0, smoothstep(0.1, 0.5, self.burst)) };
            let steps = (dt * 120.0).ceil().max(1.0);
            for _ in 0..steps as usize {
                for axis in 0..3 {
                    lamp.speed[axis] += ((aim[axis] - lamp.aim[axis]) * quick * quick - lamp.speed[axis] * 1.7 * quick) * dt / steps;
                    lamp.aim[axis] += lamp.speed[axis] * dt / steps;
                }
            }

            // While some are cut the others take over, so the room as a whole stays as bright as it was.
            let cut = if (i % 2 == 0) == self.others || roll > 0.5 { 1.0 } else { 1.0 - 0.85 * cue.drive * smoothstep(2.0, 4.0, self.on) };
            let lit = (self.on - ORDER[i]).clamp(0.0, 1.0) * cut * (0.55 + 0.6 * lamp.sings.max(if middle { frame.quiet.voice } else { 0.0 }));
            // While they wait the one that is left shakes with the snare, and on the last beat it is gone.
            let lit = if behind {
                0.9 * (std::f64::consts::PI * self.passes).sin().max(0.0) * (1.0 - roll) * (1.0 - cue.hold)
            } else {
                lit * (1.0 - 0.45 * cue.waits * frame.hits.mid) * (1.0 - cue.dark)
            };
            glide(&mut lamp.light, lit, dt, 0.04, if cue.hold > 0.3 && cue.dark == 0.0 && !middle { 0.35 } else { 0.07 });

            let colour = three[[2, 1, 0, 0, 1, 0, 1, 2][i]];
            let colour = if middle && self.cold { three[2] } else { colour };
            self.colours[i] = blend(self.colours[i], colour, ease(dt, 0.15));
            let alone = if middle { (1.0 - (self.on - 1.0)).clamp(0.0, 1.0) } else { 0.0 };
            let wide = mix(0.085 + 0.06 * self.open + 0.09 * rolled + 0.22 * self.flare * roll, mix(0.13, mix(0.23, 0.075, cue.waits), cue.pit), alone);
            let turn = TAU * i as f64 / OVER;
            let round = ring.bent(HANG[i][2])[1].min(9.0);
            let from = if behind { HANG[i] } else { blend(HANG[i], [2.3 * turn.cos(), round + 2.3 * turn.sin(), DEEP[i][0]], rolled) };
            let to = ring.place(lamp.aim[0], lamp.aim[1], lamp.aim[2]);
            told.from[i] = from;
            told.along[i] = normal(sub(to, from));
            let bright = lamp.light * mix(1.0, 1.5, alone);
            told.beam[i] = [wide, length(sub(to, from))];
            // White is only for the hit.
            told.tint[i] = blend(self.colours[i], [1.0, 0.92, 0.84], 0.38 * self.flare).map(|part| part * bright);
        }
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(cue: &Cue, seconds: f64, hit: bool) -> (Told, f64) {
        let (mut rig, mut ring) = (Rig::new(), Ring::default());
        let mut frame = Frame { dt: 1.0 / 60.0, rest: 0.0, bpm: 120.0, ..Frame::default() };
        let mut told = Told::default();
        for i in 0..(seconds * 60.0) as usize {
            frame.beat = i % 30 == 0;
            frame.hits.mid = if hit && i % 60 < 4 { 1.0 } else { 0.0 };
            ring.step(frame.dt, cue.slam.filter(|_| i == 0), 0.02, 0.0, false);
            told = rig.step(&frame, &STOPS, cue, &ring);
        }
        let all = light(&told).iter().sum();
        (told, all)
    }

    const STOPS: [V3; 5] = [[1.0, 0.035, 0.004], [1.0, 0.17, 0.008], [1.0, 0.56, 0.09], [0.95, 0.12, 0.42], [0.24, 0.08, 1.0]];

    /// How bright each of the seven is.
    fn light(told: &Told) -> Vec<f64> {
        told.tint[..BEHIND].iter().map(|tint| tint.iter().copied().fold(0.0, f64::max)).collect()
    }

    const QUIET: Cue = Cue { hold: 0.0, waits: 0.0, drive: 0.0, full: 0.0, tender: 1.0, ballad: 0.0, slam: None, dark: 0.0, pit: 0.0, calm: false };

    #[test]
    fn a_voice_alone_has_one_light_and_a_chorus_all_of_them() {
        let (told, _) = lit(&QUIET, 6.0, false);
        assert!(light(&told)[3] > 0.4 && light(&told).iter().filter(|light| **light > 0.02).count() == 1);
        let (told, _) = lit(&Cue { drive: 1.0, full: 1.0, tender: 0.0, ..QUIET }, 6.0, false);
        assert!(light(&told).iter().all(|light| *light > 0.05), "{:?}", light(&told));
    }

    #[test]
    fn two_colours_that_are_not_alike_and_a_cold_one_and_no_mud() {
        for light in crate::lights::lights() {
            for part in 0..5 {
                let [first, second, third] = chosen(&light.stops, part);
                // Silver is silver, and has no second colour.
                assert!(length(sub(first, second)) > 0.3 || light.id == "silver", "{}", light.id);
                assert!([first, second, third].iter().all(|colour| colour.iter().copied().fold(0.0, f64::max) > 0.9), "{}", light.id);
            }
        }
    }

    #[test]
    fn they_wait_with_one_light_on_the_empty_floor() {
        let (told, _) = lit(&Cue { hold: 1.0, drive: 0.8, tender: 0.0, pit: 1.0, ..QUIET }, 8.0, true);
        assert!(light(&told).iter().filter(|light| **light > 0.02).count() == 1);
        let lands: V3 = std::array::from_fn(|i| told.from[3][i] + told.along[3][i] * told.beam[3][1]);
        assert!(lands[0].abs() < 0.3 && lands[1].abs() < 0.3 && (lands[2] - AWAY).abs() < 0.3, "{lands:?}");
    }

    #[test]
    fn the_snare_moves_the_light_and_does_not_take_it() {
        let cue = Cue { drive: 1.0, full: 1.0, tender: 0.0, ..QUIET };
        let all: Vec<f64> = (0..30).map(|i| lit(&cue, 6.0 + i as f64 / 15.0, true).1).collect();
        let (least, most) = all.iter().fold((9.0f64, 0.0f64), |(a, b), now| (a.min(*now), b.max(*now)));
        assert!(least > 0.55 * most, "{least} {most}");
    }
}
