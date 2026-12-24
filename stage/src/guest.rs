//! Somebody else. Now and then, far back in whatever is playing, a figure stands and looks. It comes when nobody would
//! notice it coming, goes on a beat, and is a little closer the next time.

use crate::frame::{ease, Frame};
use crate::gl::{Gl, Program, Texture};
use crate::lights::Stops;
use crate::Chance;
use glow::HasContext;

struct Level {
    /// How tall it stands on the screen, where its feet are, and how blurred it is.
    tall: f64,
    y: f64,
    soft: f64,
}

const LEVELS: [Level; 7] = [
    Level { tall: 0.1, y: 0.39, soft: 0.02 },
    Level { tall: 0.15, y: 0.36, soft: 0.015 },
    Level { tall: 0.23, y: 0.31, soft: 0.012 },
    Level { tall: 0.36, y: 0.22, soft: 0.010 },
    Level { tall: 0.56, y: 0.1, soft: 0.009 },
    Level { tall: 0.92, y: -0.13, soft: 0.009 },
    Level { tall: 2.1, y: -1.1, soft: 0.010 },
];

pub struct Guest {
    gl: Gl,
    pass: Program,
    /// How close it stood last time, so that it is not further away on another evening.
    pub level: usize,
    wait: f64,
    here: bool,
    stayed: f64,
    fade: f64,
    long: f64,
    x: f64,
    turn: f64,
    turned: f64,
    lean: f64,
    on: bool,
}

impl Guest {
    pub fn new(gl: &Gl, near: usize, chance: &mut Chance) -> Self {
        Self {
            gl: gl.clone(),
            pass: Program::new(gl, None, shader!("guest.frag")),
            level: near % LEVELS.len(),
            wait: 50.0 + chance() * 40.0,
            here: false,
            stayed: 0.0,
            fade: 0.0,
            long: 0.0,
            x: 0.5,
            turn: 0.0,
            turned: 0.0,
            lean: 0.0,
            on: false,
        }
    }

    fn come(&mut self, chance: &mut Chance) {
        self.here = true;
        (self.stayed, self.fade, self.turn) = (0.0, 0.0, 0.0);
        self.long = 9.0 + chance() * 9.0;
        // Never in the very middle until it is close.
        let side = if chance() < 0.5 { -1.0 } else { 1.0 };
        self.x = 0.5 + side * if self.level > 4 { 0.06 } else { 0.13 + chance() * 0.23 };
        self.lean = (chance() - 0.5) * 2.0;
        self.turned = if chance() < 0.5 { -1.0 } else { 1.0 } * (0.22 + chance() * 0.3);
    }

    fn go(&mut self, closer: bool, chance: &mut Chance) {
        self.here = false;
        self.fade = 0.0;
        if closer {
            self.level += 1;
        }
        // Right in front of you once, and then not for a long time.
        if self.level >= LEVELS.len() {
            self.level = 0;
            self.wait = 420.0 + chance() * 300.0;
        } else {
            self.wait = 45.0 + chance() * 75.0;
        }
    }

    pub fn set(&mut self, on: bool, chance: &mut Chance) {
        self.on = on;
        if !on && self.here {
            self.go(false, chance);
        }
    }

    /// For looking at one of them; nothing in the app calls it.
    pub fn summon(&mut self, level: usize, chance: &mut Chance) {
        self.on = true;
        self.level = level.min(LEVELS.len() - 1);
        self.come(chance);
    }

    /// A new scene takes it away: it belongs to the place it was seen in.
    pub fn leave(&mut self, chance: &mut Chance) {
        if self.here {
            self.go(self.stayed > 5.0, chance);
        }
    }

    pub fn update(&mut self, frame: &Frame, chance: &mut Chance) {
        if !self.on || !frame.signal {
            if self.here && !frame.signal {
                self.fade *= (-frame.dt * 2.0).exp();
            }
            return;
        }
        if !self.here {
            self.wait -= frame.dt;
            // It waits for a moment when nobody is looking for it: not in a drop, not in the middle of a build-up.
            if self.wait < 0.0 && frame.drop < 0.15 && frame.tension < 0.45 {
                self.come(chance);
            }
            return;
        }
        self.stayed += frame.dt;
        // Slower than anybody notices.
        self.fade = (self.stayed / 4.5).min(1.0);
        if self.stayed > self.long * 0.55 {
            self.turn += (1.0 - self.turn) * ease(frame.dt, 1.0 / 1.1);
        }
        if (self.stayed > 5.0 && frame.drop > 0.9) || (self.stayed > self.long && frame.beat && frame.kick > 0.5) || self.stayed > self.long + 8.0 {
            self.go(true, chance);
        }
    }

    /// Straight onto the picture. `glow` is a small, soft copy of the last one.
    pub fn show(&self, glow: Texture, size: [f64; 2], frame: &Frame, stops: &Stops, draw: &dyn Fn()) {
        if !self.here || self.fade <= 0.0 {
            return;
        }
        let Level { tall, y, soft } = LEVELS[self.level];
        self.pass.select();
        self.pass
            .list3("light", stops)
            .texture("glow", Some(glow), 0)
            .v2("size", size)
            .v2("foot", [self.x, y])
            .f("tall", tall)
            .f("fade", self.fade * self.fade * (3.0 - 2.0 * self.fade))
            .f("time", frame.time)
            .f("tilt", self.turned * self.turn)
            .f("lean", self.lean)
            .f("soft", soft)
            // Not from the start, and only when it is close enough to have a face.
            .f("eyes", if self.level > 1 { self.turn * (0.25 + 0.75 * frame.kick) * (self.level as f64 / 4.0).min(1.0) } else { 0.0 })
            .f("reach", if self.level == 5 { self.turn } else { 0.0 });
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            draw();
            self.gl.disable(glow::BLEND);
        }
    }
}
