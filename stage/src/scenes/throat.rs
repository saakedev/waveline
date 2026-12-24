//! Down a throat, ring of teeth after ring of teeth. It swallows on the beat, and after a drop there is an eye down there.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{glide, toward};
use crate::{Kit, Scene};

struct Throat {
    picture: Program,
    open: f64,
    eye: f64,
    owed: f64,
    pulled: f64,
    bared: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let picture = Program::new(&kit.gl, None, shader!("throat.frag"));
    Box::new(Throat { picture, open: 0.0, eye: 0.0, owed: 0.0, pulled: 0.0, bared: 0.4 })
}

impl Scene for Throat {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, drop, tension, energy) = (frame.dt, frame.drop, frame.tension, frame.energy);
        if dt > 0.0 {
            // It swallows on the beat: a gulp drags you past the next ring of teeth, and then it holds you there.
            if frame.beat && tension < 0.7 {
                self.owed += 0.22 + energy * 0.4;
            }
            self.owed += dt * drop * 3.4;
            let gulp = self.owed * ease(dt, 0.22);
            self.owed -= gulp;
            self.pulled += gulp;
            let show = if frame.rest > 0.5 { 0.35 } else { 0.7 + energy * 0.25 + tension * 0.45 };
            toward(&mut self.bared, show, ease(dt, 0.4));
            glide(&mut self.open, drop, dt, 0.52, 1.0);
            if drop > 0.45 {
                self.eye = (self.eye + dt * 0.72).min(1.0);
            } else {
                self.eye *= (-dt / 0.9).exp();
            }
        }
        kit.solid();
        kit.select(&self.picture).f("openEnv", self.open).f("eyePast", self.eye).f("pulled", self.pulled).f("bared", self.bared);
        kit.full();
    }
}
