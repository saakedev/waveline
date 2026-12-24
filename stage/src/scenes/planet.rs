//! Seventy thousand grains hold the shape of a sphere. Each circle of latitude is a pitch, so the sound pushes the
//! surface out in rings, and a beat sends a shell of dust off into the dark.

use crate::gl::Program;
use crate::{Kit, Scene};

const GRAINS: i32 = 70_000;

struct Planet {
    grains: Program,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Planet { grains: Program::new(&kit.gl, Some(shader!("planet.vert")), shader!("planet.frag")) })
}

impl Scene for Planet {
    fn draw(&mut self, kit: &Kit) {
        kit.select(&self.grains);
        kit.add();
        kit.points(GRAINS);
    }
}
