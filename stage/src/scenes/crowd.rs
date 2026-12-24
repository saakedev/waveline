//! Crowd: a packed room, and everybody has their back to you. The room is the spectrum: each of them jumps when their
//! own note is played, and the sound runs through them from you to the stage. In the build-up they stop. On the drop
//! every head comes round to you, all with the same smile, their eyes throw your own light back, and they sing the song
//! at you while the floor rolls up around you, until you fly down the inside of a roll of people.
//! Parts: among them; low over their heads; on the floor under them; on the stage, with all of them facing you.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{blend, cross, mix, normal, sub, toward, V3};
use crate::{Kit, Scene};
use std::f64::consts::{PI, TAU};

/// People round a closed roll, and how far apart they stand in it and on the flat.
const ROUND: f64 = 26.0;
const APART: f64 = 0.86;
const FLAT: f64 = 0.6;
const CLOSED: f64 = TAU / (ROUND * APART);
const BEAMS: usize = 7;

struct Crowd {
    picture: Program,
    part: i64,
    mode: i64,
    was: f64,
    /// They have noticed you.
    turned: bool,
    since: f64,
    waited: f64,
    look: f64,
    roll: f64,
    torch: f64,
    still: f64,
    grin: f64,
    arms: f64,
    z: f64,
    speed: f64,
    height: f64,
    side: f64,
    lean: f64,
    wind: f64,
    bump: f64,
    ahead: V3,
    top: V3,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Crowd {
        picture: Program::new(&kit.gl, None, shader!("crowd.frag")),
        part: -1,
        mode: 0,
        was: 0.0,
        turned: false,
        since: 0.0,
        waited: 0.0,
        look: 0.0,
        roll: 0.0,
        torch: 0.0,
        still: 0.0,
        grin: 0.0,
        arms: 0.4,
        z: 0.0,
        speed: 0.3,
        height: 1.8,
        side: 0.0,
        lean: 0.0,
        wind: 0.0,
        bump: 0.0,
        ahead: [0.0, 0.0, 1.0],
        top: [0.0, 1.0, 0.0],
    })
}

/// Where the lens wants to be.
struct Aim {
    height: f64,
    side: f64,
    ahead: V3,
    top: V3,
    zoom: f64,
}

impl Scene for Crowd {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop, kick, energy) = (frame.dt, frame.travel, frame.tension, frame.drop, frame.kick, frame.energy);
        let ease = |seconds: f64| ease(dt, seconds);
        if drop > self.was + 0.22 {
            (self.part, self.turned, self.since, self.waited) = (frame.chapters, true, 0.0, 0.0);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.turned, self.waited) = (frame.chapters, frame.chapters.rem_euclid(4), false, 0.0);
        }
        self.was = drop;
        self.since += dt;
        let hold = ((tension - 0.04) / 0.3).clamp(0.0, 1.0);
        // A song without a drop does not save you: after a while they notice you by themselves, and later they forget.
        self.waited += dt * if energy > 0.25 { 1.0 } else { 0.5 } * (1.0 - hold * 0.5);
        let seen = if self.mode == 3 { 1.0 } else { 0.0 };
        if !self.turned && self.waited > 11.0 && hold < 0.3 && kick > 0.3 {
            (self.turned, self.since, self.waited) = (true, 0.0, 0.0);
        } else if self.turned && self.waited > 19.0 && drop < 0.1 && kick > 0.3 {
            (self.turned, self.waited, self.mode) = (false, 0.0, (self.mode + 1) % 4);
        }
        let (turned, mode) = (self.turned, self.mode);
        toward(&mut self.still, if turned { 0.0 } else { hold }, ease(if turned { 0.2 } else { 0.5 }));
        let look = if turned { 1.0 } else { seen * 0.6 + if mode == 2 { 0.7 + hold * 0.3 } else { hold * 0.12 } };
        toward(&mut self.look, look, ease(if turned { 0.22 } else { 0.9 }));
        let grin = f64::max(if turned { 1.0 } else { 0.0 }, hold * 0.8).max(seen * 0.3);
        toward(&mut self.grin, grin, ease(if turned { 0.8 } else { 0.6 }));
        let torch = if turned {
            1.0
        } else if mode == 2 {
            0.3 + hold * 0.3
        } else {
            seen * 0.16 + 0.05 + hold * 0.1
        };
        toward(&mut self.torch, torch, ease(if turned { 0.35 } else { 1.0 }));
        let arms = if turned { 0.5 + 0.35 * (travel * 0.3).sin() } else { (0.25 + energy * 0.65) * (1.0 - hold) };
        toward(&mut self.arms, arms, ease(if turned { 0.9 } else { 0.5 }));
        toward(&mut self.bump, kick, ease(0.05));

        // The floor comes up at both sides, and closes over you. In one part it falls away instead, and you go along the
        // ridge. After a while that hill turns inside out. Until then the floor only breathes, up into a bowl and down again.
        let away = mode == 1 && turned && self.since < 8.0;
        let bowl = 0.05 + 0.24 * (0.5 - 0.5 * (travel * 0.2).cos()) * (1.0 - hold);
        let roll = match (turned, away) {
            (true, true) => -1.02,
            (true, false) => 1.02,
            _ => bowl,
        };
        toward(&mut self.roll, roll, ease(if turned { 0.9 } else { 0.7 }));
        let much = self.roll.abs().clamp(0.0, 1.0);
        let curl = much * much * (3.0 - 2.0 * much);
        let hill = self.roll < 0.0;
        let bent = (if hill { 0.24 } else { CLOSED } * curl).max(0.004) * if hill { -1.0 } else { 1.0 };
        let inside = if hill { 0.0 } else { curl };
        let (s, c) = ((travel * 0.17).sin(), (travel * 0.131).cos());

        let speed = if turned {
            (0.55 + energy * 0.55 + kick * 0.5) * if mode == 3 { -1.0 } else { 1.0 }
        } else {
            let usual = [0.42, 1.4, 0.05, 0.42][mode as usize];
            usual * (0.5 + energy) * (1.0 - hold) * (1.0 - frame.rest * 0.6)
        };
        toward(&mut self.speed, speed, ease(0.5));
        self.z += self.speed * dt;
        toward(&mut self.wind, if turned { 0.22 * (travel * 0.19).sin() + 0.05 } else { 0.0 }, ease(1.6));

        let aim = if away {
            Aim { height: 2.35 + 0.35 * c, side: 0.3 * s, ahead: [0.5 * s, -0.34 + 0.1 * c, 1.0], top: [0.35 * (travel * 0.2).sin(), 1.0, 0.0], zoom: 1.05 }
        } else if turned {
            // In the middle of the roll, never quite; and closer to some of them than is right.
            let (near, a) = (0.55 + 0.35 * (travel * 0.23).sin(), travel * 0.21);
            Aim {
                height: 1.0 / CLOSED + a.cos() * near,
                side: a.sin() * near,
                ahead: [a.sin() * 0.55 + 0.2 * s, a.cos() * 0.55 + 0.15 * c, if mode == 3 { -1.0 } else { 1.0 }],
                top: [(travel * 0.11).sin() * 0.9, (travel * 0.11).cos(), 0.0],
                zoom: 0.95 + 0.25 * (travel * 0.16).sin(),
            }
        } else {
            let usual = Aim { height: 0.0, side: 0.25 * s, ahead: [0.0; 3], top: [0.10 * s, 1.0, 0.0], zoom: 1.0 };
            match mode {
                1 => Aim { height: 2.75 + 0.25 * c, ahead: [0.25 * s, -0.42, 1.0], zoom: 1.1, ..usual },
                2 => {
                    let a = travel * 0.16;
                    Aim { height: 0.62 + 0.12 * c, ahead: [a.sin(), 1.05 + 0.2 * s, a.cos()], top: [0.25 * s, 1.0, 0.2 * c], zoom: 0.8, ..usual }
                }
                3 => Aim { height: 2.05 + 0.15 * c, ahead: [0.2 * s, -0.20, 1.0], zoom: 1.2, ..usual },
                _ => {
                    let (u, w) = ((travel * 0.37).sin(), (travel * 0.23 + 1.0).sin());
                    Aim {
                        height: 1.80 + 0.16 * w,
                        side: 0.6 * u,
                        ahead: [0.42 * (travel * 0.29).sin() + 0.2 * s, -0.04 - 0.10 * w, 1.0],
                        top: [0.22 * (travel * 0.31 + 2.0).sin(), 1.0, 0.0],
                        zoom: 1.12 + 0.18 * u,
                    }
                }
            }
        };
        toward(&mut self.height, aim.height, ease(if turned { 0.8 } else { 0.6 }));
        toward(&mut self.side, aim.side, ease(0.8));
        self.ahead = normal(blend(self.ahead, aim.ahead, ease(if turned { 0.8 } else { 0.6 })));
        self.top = blend(self.top, aim.top, ease(0.8));
        toward(&mut self.lean, (travel * 0.9).sin() * 0.03 * energy, ease(0.3));
        let right = normal(cross(self.top, self.ahead));
        let up = cross(self.ahead, right);
        let zoom = aim.zoom * (1.0 + self.bump * 0.04) * if frame.width < frame.height { 1.05 } else { 1.0 };
        let shake = if turned { 0.0 } else { self.bump * 0.045 * (1.0 - hold) };
        let eye = [self.side + self.lean, self.height + shake, self.z];

        let far = if mode == 3 && turned { -17.0 } else { 17.0 };
        let axis = mix(5.4, (1.0 / bent.max(0.02)).min(5.4), inside);
        let (mut from, mut along, mut bands) = ([[0.0; 3]; BEAMS], [[0.0; 3]; BEAMS], [[0.0; 2]; BEAMS]);
        for i in 0..BEAMS {
            let n = i as f64;
            let f = n / (BEAMS - 1) as f64 * 2.0 - 1.0;
            let turn = n / BEAMS as f64 * PI * 2.0 + travel * 0.13;
            let start = [mix(f * 7.5, turn.cos() * 0.5, inside), mix(4.6 - f.abs(), axis + turn.sin() * 0.5, inside), self.z + far];
            let swing = (travel * 0.35 + n * 1.7).sin() * (1.0 - hold * 0.8);
            let end = [
                mix(f * 5.0 + swing * 4.0, turn.cos() * 3.0, inside),
                mix(3.4 + (travel * 0.27 + n * 2.1).cos() * 2.2, axis + turn.sin() * 3.0, inside),
                self.z + far * mix(0.1, 0.35, inside),
            ];
            from[i] = start;
            along[i] = normal(sub(end, start));
            bands[i] = [0.04 + n / BEAMS as f64 * 0.92, 0.34 * (1.0 - hold * 0.45) * (1.0 - inside * 0.45)];
        }

        kit.select(&self.picture)
            .v3("eye", eye)
            .v3("ahead_", self.ahead)
            .v3("right", right)
            .v3("up", up)
            .f("zoom", zoom)
            .f("bent", bent)
            .f("apart", mix(FLAT, APART, inside))
            .f("twist", self.wind)
            .f("look", self.look)
            .f("grin", self.grin)
            .f("torch", self.torch)
            .f("arms", self.arms)
            .f("still", self.still)
            .f("reach", inside)
            .f("low", if mode == 2 { 0.0 } else { 1.0 - inside })
            .f("facing", seen * (1.0 - much))
            .f("early", if mode == 3 || turned { 0.0 } else { (energy * 1.5).clamp(0.0, 1.0) })
            .f("clear_", if mode == 2 { 1.0 - much } else { 0.0 })
            .f("rolled", (much * 1.4 - 0.4).clamp(0.0, 1.0))
            .v3("stage_", [0.0, axis, self.z + far])
            .list3("from", &from)
            .list3("toward", &along)
            .list2("beamBand", &bands);
        kit.solid();
        kit.walk(&self.picture, None, false);
    }
}
