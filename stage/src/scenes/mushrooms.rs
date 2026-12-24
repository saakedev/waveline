//! Under mushrooms that breathe with the bass. A build-up closes them in over you, a drop turns their caps inside out
//! and lets the spores go, and what grew then stays until the next part.

use crate::gl::Program;
use crate::math::glide;
use crate::{Kit, Scene};

const SPORES: i32 = 76;

struct Mushrooms {
    picture: Program,
    spores: Program,
    place: i64,
    part: i64,
    was: f64,
    inside_out: f64,
    mutated: f64,
    closing: f64,
    burst: f64,
    breath: f64,
    drift: f64,
    cloud: f64,
    sway: f64,
    /// Seconds in which the place may not change, so that the caps can finish turning.
    held: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Mushrooms {
        picture: Program::new(&kit.gl, None, shader!("mushrooms.0.frag")),
        spores: Program::new(&kit.gl, Some(shader!("mushrooms.1.vert")), shader!("mushrooms.1.frag")),
        place: 0,
        part: -1,
        was: 0.0,
        inside_out: 0.0,
        mutated: 0.0,
        closing: 0.0,
        burst: 0.0,
        breath: 0.0,
        drift: 0.0,
        cloud: 0.0,
        sway: 0.0,
        held: 0.0,
    })
}

impl Scene for Mushrooms {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, drop, kick) = (frame.dt, frame.drop, frame.kick);
        // The drop comes first: it holds the caps there are now, while they turn inside out.
        if drop > self.was + 0.25 {
            (self.burst, self.cloud, self.mutated, self.held) = (0.72, 0.82, 1.0, 4.2);
        }
        self.was = drop;
        self.held = (self.held - dt).max(0.0);
        if self.part < 0 {
            self.part = frame.chapters;
            self.place = frame.chapters.rem_euclid(4);
        } else if frame.chapters != self.part && self.held <= 0.05 {
            self.part = frame.chapters;
            self.place = frame.chapters.rem_euclid(4);
            if drop < 0.25 {
                self.mutated *= 0.18;
                self.inside_out *= 0.12;
            }
        }
        let close = if drop < 0.2 && frame.rest < 0.5 { ((frame.tension - 0.08) / 0.75).max(0.0) } else { 0.0 };
        glide(&mut self.closing, close, dt, 0.45, 0.35);
        let turned = (drop * 0.95).max(self.mutated * 0.64);
        glide(&mut self.inside_out, turned, dt, 0.16, 1.15);
        self.burst *= (-dt / 0.82).exp();
        self.cloud *= (-dt / 1.35).exp();
        let breath = frame.bass * 0.68 + kick * 0.46 + (frame.travel * 0.55).sin() * 0.12;
        glide(&mut self.breath, breath, dt, 0.09, 0.40);
        self.sway += dt * (0.42 + frame.energy * 0.65) * (1.0 - self.closing * 0.68);
        self.drift += dt * (1.0 + self.cloud * 3.5);

        kit.solid();
        kit.select(&self.picture)
            .f("chapId", self.place as f64)
            .f("invert", self.inside_out)
            .f("mutated", self.mutated)
            .f("closeIn", self.closing)
            .f("breath", self.breath)
            .f("burst", self.burst)
            .f("swayPhase", self.sway)
            .f("dropLock", self.held);
        kit.walk(&self.picture, None, false);
        kit.add();
        kit.select(&self.spores).f("sporeTime", self.drift).f("burst", self.cloud).f("mutated", self.mutated).f("chapId", self.place as f64);
        kit.strips(4, SPORES);
        kit.solid();
    }
}
