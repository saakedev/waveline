//! How one scene becomes the next. The last picture of the old scene stays, and the movement of the new one drags it
//! about: every shape that moves arrives painted in the old picture's light, and only then turns into itself.

use crate::gl::{Gl, Kind, Pair, Program, Target};
use glow::HasContext;

const W: f64 = 160.0;
const H: f64 = 90.0;

struct Own {
    small: Pair,
    flow: Pair,
    old: Pair,
    mixed: Target,
}

pub struct Melt {
    gl: Gl,
    small: Program,
    flow: Program,
    drag: Program,
    mix: Program,
    own: Option<Own>,
    part: f64,
    fresh: bool,
    seconds: f64,
}

impl Melt {
    pub fn new(gl: &Gl) -> Self {
        Self {
            gl: gl.clone(),
            small: Program::new(gl, None, shader!("melt.small.frag")),
            flow: Program::new(gl, None, shader!("melt.flow.frag")),
            drag: Program::new(gl, None, shader!("melt.drag.frag")),
            mix: Program::new(gl, None, shader!("melt.mix.frag")),
            own: None,
            part: 1.0,
            fresh: false,
            seconds: 2.4,
        }
    }

    pub fn forget(&mut self) {
        self.own = None;
        self.part = 1.0;
    }

    /// `from` is what is on the stage now. Something still melting melts on from where it is.
    pub fn begin(&mut self, from: &Target, seconds: f64) {
        if self.own.as_ref().is_some_and(|own| own.mixed.size() != from.size()) {
            self.forget();
        }
        let melting = self.part < 1.0;
        let own = self.own.get_or_insert_with(|| {
            let [w, h] = from.size();
            Own {
                small: Pair::new(&self.gl, W, H, Kind::Hdr),
                flow: Pair::new(&self.gl, W, H, Kind::Hdr),
                old: Pair::new(&self.gl, w, h, Kind::Hdr),
                mixed: Target::new(&self.gl, w, h, Kind::Hdr),
            }
        });
        if melting { &own.mixed } else { from }.copy_to(own.old.read());
        (self.part, self.fresh, self.seconds) = (0.0, true, seconds);
    }

    /// Draws the mixture and returns it, or None when nothing is melting.
    pub fn step(&mut self, scene: &Target, dt: f64, time: f64, push: f64, draw: &dyn Fn()) -> Option<&Target> {
        if self.part >= 1.0 {
            // What a melt needs is as large as three pictures. It goes when the melt is over.
            self.own = None;
            return None;
        }
        let own = self.own.as_mut()?;
        self.part = (self.part + dt / self.seconds).min(1.0);
        let cell = [1.0 / W, 1.0 / H];
        unsafe { self.gl.disable(glow::BLEND) }
        own.small.write().bind();
        self.small.select();
        self.small.texture("source", Some(scene.texture), 0).v2("cell", cell);
        draw();
        own.small.swap();
        if self.fresh {
            unsafe {
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(own.flow.read().fbo));
                self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
                self.gl.clear(glow::COLOR_BUFFER_BIT);
            }
        } else if dt > 0.0 {
            own.flow.write().bind();
            self.flow.select();
            self.flow
                .texture("now", Some(own.small.read().texture), 0)
                .texture("then", Some(own.small.write().texture), 1)
                .texture("last", Some(own.flow.read().texture), 2)
                .v2("cell", cell)
                .f("dt", dt);
            draw();
            own.flow.swap();
            own.old.write().bind();
            self.drag.select();
            self.drag.texture("old", Some(own.old.read().texture), 0).texture("flow", Some(own.flow.read().texture), 1).f("dt", dt).f("push", push);
            draw();
            own.old.swap();
        }
        self.fresh = false;
        own.mixed.bind();
        self.mix.select();
        self.mix
            .texture("scene", Some(scene.texture), 0)
            .texture("old", Some(own.old.read().texture), 1)
            .texture("flow", Some(own.flow.read().texture), 2)
            .f("part", self.part)
            .f("time", time)
            .v2("size", own.mixed.size());
        draw();
        Some(&own.mixed)
    }
}
