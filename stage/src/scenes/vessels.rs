//! Heart: a real, enormous, wet human heart hanging in the dark, and the vessels that grow out of it, along which the
//! song runs like blood. A build-up makes it flutter; on the drop it stops, everything is black for half a second, and
//! then one beat tears it open. It stays open until the next part.
//! Parts: the hanging giant; inside it, among the strings of its valves; a dozen small ones in one web; overgrown, with
//! vessels that grip the edges of the screen.

mod grow;

use crate::frame::ease;
use crate::gl::{Mesh, Program, Target};
use crate::math::{blend, mix, normal, V3, V4};
use crate::{Kit, Scene};
use glow::HasContext;
use grow::{small_hearts, Small, SMALL};
use std::f64::consts::{FRAC_PI_2, TAU};

/// How long it stands still in the dark before it tears.
const STOP: f64 = 0.50;

struct Vessels {
    heart: Program,
    copy: Program,
    tubes: Program,
    vessels: Mesh,
    /// The heart alone, and how far off each dot of it is, so that vessels can go behind it.
    drawn: Option<Target>,
    small: [Small; SMALL],
    beats: [f64; SMALL],
    beating: [f64; SMALL],
    since_beat: f64,
    beat: i64,
    was: f64,
    since_drop: f64,
    mode: Option<i64>,
    part: i64,
    tear: f64,
    idle: f64,
    flutter: f64,
    eye: V3,
    aim: V3,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let gl = &kit.gl;
    let small = small_hearts();
    Box::new(Vessels {
        heart: Program::new(gl, None, shader!("vessels.0.frag")),
        copy: Program::new(gl, None, shader!("vessels.1.frag")),
        tubes: Program::new(gl, Some(shader!("vessels.2.vert")), shader!("vessels.2.frag")),
        vessels: grow::vessels(gl, &small),
        drawn: None,
        small,
        beats: [0.0; SMALL],
        beating: [0.0; SMALL],
        since_beat: 99.0,
        beat: -1,
        was: 0.0,
        since_drop: 99.0,
        mode: None,
        part: -1,
        tear: 0.0,
        idle: 0.0,
        flutter: 0.0,
        eye: [0.22, 0.14, 2.52],
        aim: [0.0, 0.02, -0.06],
    })
}

/// How a muscle twitches: a sharp squeeze, then it lets go slowly and trembles a little.
fn twitch(age: f64, much: f64) -> f64 {
    if !(0.0..=1.4).contains(&age) {
        0.0
    } else if age < 0.12 {
        much * (age / 0.12 * FRAC_PI_2).sin()
    } else {
        let after = age - 0.12;
        much * (-after * 4.4).exp() * (0.86 + 0.14 * (after * 22.0).cos())
    }
}

/// Where it is watched from.
struct View {
    eye: V3,
    aim: V3,
    lens: f64,
    size: f64,
}

impl Vessels {
    fn view(&self, kit: &Kit, mode: i64) -> View {
        let frame = &kit.frame;
        let (travel, tension, rest) = (frame.travel, frame.tension, frame.rest);
        let (a, b, c) = (travel * 0.16, travel * 0.097 + 1.4, travel * 0.061 + 3.1);
        match mode {
            0 => {
                // Close enough at times that the heart is a dark, wet landscape. The open wound draws the eye in: the
                // lens sinks into it and comes back out, as far as the song travels.
                let open = self.tear * 0.88;
                let yaw = mix(a.sin() * 1.08 + c.sin() * 0.36, (a * 0.9).sin() * 0.5, open);
                let sink = 0.5 - 0.5 * (a * 2.6).cos();
                let climb = mix(b.sin() * 0.76 + 0.08, 0.02 + (b * 0.6).sin() * 0.10, open);
                let far = mix(1.78 + (c * 0.9).cos() * 0.34 - tension * 0.18, 2.0 - sink * 0.95, open) + rest * 0.34;
                View {
                    eye: [yaw.sin() * far, climb, yaw.cos() * far],
                    aim: [0.0, mix(0.06 + b.sin() * 0.16, 0.0, open), -0.04],
                    lens: 1.60,
                    size: 1.18 + if (STOP..1.2).contains(&self.since_drop) { 0.10 } else { 0.0 },
                }
            }
            1 => View {
                eye: [(a * 0.65).sin() * 0.28, -0.14 + (b * 0.8).sin() * 0.14, 1.38 + c.cos() * 0.16],
                aim: [(c * 0.5).sin() * 0.10, -0.04, -0.96],
                lens: 1.48,
                size: 1.08,
            },
            2 => {
                let (yaw, far) = ((a * 0.55).sin() * 0.48, 3.15 - tension * 0.28 + rest * 0.35);
                View { eye: [yaw.sin() * far, 0.06 + (b * 0.7).sin() * 0.32, yaw.cos() * far - 0.10], aim: [0.0, -0.06, -0.25], lens: 1.56, size: 1.08 }
            }
            _ => {
                let (yaw, far) = ((a * 0.65).sin() * 0.44, 1.96 - tension * 0.16);
                View { eye: [yaw.sin() * far, 0.02 + (b * 0.8).sin() * 0.20, yaw.cos() * far], aim: [0.0, 0.02, -0.04], lens: 1.48, size: 1.32 }
            }
        }
    }
}

impl Scene for Vessels {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, time, kick, tension, drop, rest) = (frame.dt, frame.time, frame.kick, frame.tension, frame.drop, frame.rest);
        let mut mode = *self.mode.get_or_insert_with(|| {
            self.part = frame.chapters;
            frame.chapters.rem_euclid(4)
        });
        if self.drawn.as_ref().is_none_or(|drawn| drawn.size() != [frame.width, frame.height]) {
            let made = kit.target(frame.width, frame.height);
            // How far off a dot is must not be mixed with its neighbours.
            unsafe { kit.gl.bind_texture(glow::TEXTURE_2D, Some(made.texture)) }
            crate::gl::smooth(&kit.gl, glow::NEAREST);
            self.drawn = Some(made);
        }

        let hit = drop > self.was + 0.25;
        self.was = drop;
        if hit {
            // Whatever part it was: the giant is what tears.
            (self.since_drop, self.part, mode) = (0.0, frame.chapters, 0);
        } else if frame.chapters != self.part {
            (self.part, mode, self.tear) = (frame.chapters, frame.chapters.rem_euclid(4), 0.0);
        }
        self.mode = Some(mode);
        self.since_drop += dt;
        let stopped = self.since_drop < STOP;
        let come = ((self.since_drop - STOP) / 0.24).clamp(0.0, 1.0);
        if !stopped && self.since_drop - dt < STOP {
            self.since_beat = 0.0;
            self.tear = 1.0;
        }

        if dt > 0.0 {
            self.since_beat += dt;
            if (frame.beat && frame.beats != self.beat && kick > 0.22) || (kick > 0.72 && self.since_beat > 0.26) {
                (self.beat, self.since_beat) = (frame.beats, 0.0);
            }
            if tension > 0.25 {
                self.flutter += dt * (2.1 + tension * 3.4);
                if self.flutter >= 1.0 {
                    self.flutter -= 1.0;
                    self.since_beat = 0.0;
                }
            } else {
                self.flutter = 0.0;
            }
            self.idle += dt * 0.82;
        }

        let shallow = if tension > 0.25 { mix(1.0, 0.52, tension) } else { 1.0 };
        let beat = if stopped {
            0.0
        } else if rest > 0.5 {
            twitch(self.idle % 1.0, 0.72).max(0.0)
        } else {
            twitch(self.since_beat, (1.0 + if self.since_drop < 1.2 { 0.55 } else { 0.0 }) * shallow).max(kick * 0.85 * shallow)
        };
        // The upper half goes a moment before the lower one.
        let period = if frame.bpm > 30.0 { 60.0 / frame.bpm } else { 0.484 };
        let early = if rest > 0.5 { (self.idle + 0.14) % 1.0 } else { (self.since_beat + 0.12) % period.max(0.26) };
        let before = if stopped { 0.0 } else { twitch(early, 0.88 * shallow) };
        let trembling = tension * tension * (0.55 + 0.45 * (time * 28.0).sin());

        let pace = if frame.bpm > 30.0 { frame.bpm / 60.0 } else { 1.8 };
        for (i, small) in self.small.iter().enumerate() {
            let aim = twitch((time * pace * 0.5 + small.phase) % 1.0 * 0.9, 0.92 + frame.energy * 0.35);
            if dt > 0.0 {
                self.beating[i] += ((aim - self.beats[i]) * 52.0 - self.beating[i] * 8.5) * dt;
                self.beats[i] = (self.beats[i] + self.beating[i] * dt).max(-0.15);
            } else {
                self.beats[i] = aim;
            }
        }

        let view = self.view(kit, mode);
        let part = if hit || dt <= 0.0 { 1.0 } else { ease(dt, 1.4) };
        self.eye = blend(self.eye, view.eye, part);
        self.aim = blend(self.aim, view.aim, part);

        // One lamp far to the side, so it is half dark.
        let a = 0.88 + (time * 0.13).sin() * 0.38;
        let lamp = normal([a.sin() * 0.95, 0.42 + (time * 0.09).sin() * 0.22, a.cos() * 0.68]);
        let behind = normal([-lamp[0] * 0.90, 0.30, -0.78]);
        let black = if stopped { 1.0 } else { 1.0 - come };
        let Some(drawn) = &self.drawn else { return };
        let select = |program| {
            kit.select(program)
                .v3("camPos", self.eye)
                .v3("camTarget", self.aim)
                .f("camFov", view.lens)
                .f("beatV", beat)
                .f("flutter", trembling)
                .f("heartScale", view.size)
                .f("blackout", black)
                .f("mode", mode as f64)
        };

        kit.solid();
        drawn.bind();
        unsafe {
            kit.gl.clear_color(0.0, 0.0, 0.0, 99.0);
            kit.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        let places = self.small.each_ref().map(|one| [one.at[0], one.at[1], one.at[2], one.size]);
        let states: [V4; SMALL] = std::array::from_fn(|i| {
            let one = &self.small[i];
            [one.yaw, if stopped { 0.0 } else { self.beats[i] }, one.band, one.phase]
        });
        select(&self.heart)
            .f("beatA", before)
            .f("beatWave", (self.since_beat / 0.12).min(1.15))
            .f("tear", if mode == 0 { self.tear } else { 0.0 })
            .f("valveOpen", (1.0 - beat * 1.15).clamp(0.0, 1.0))
            .v3("keyDir", lamp)
            .v3("rimDir", behind)
            .list4("miniPos", &places)
            .list4("miniInfo", &states);
        kit.walk(&self.heart, Some(drawn), false);

        kit.canvas();
        kit.select(&self.copy).texture("src", Some(drawn.texture), 0);
        kit.full();

        kit.over();
        select(&self.tubes).texture("heartTex", Some(drawn.texture), 0).f("edgeGrip", if mode == 3 { 1.0 } else { 0.0 });
        self.vessels.draw(1);
        kit.solid();
    }
}

/// So many radians for a part of a full turn.
fn turn(part: f64) -> f64 {
    part * TAU
}
