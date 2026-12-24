//! What happens to the whole picture, whatever is in it. Before a drop that was seen coming the room draws breath: the
//! picture is pulled in on itself. On the drop a wave runs out through it. And on a trip it slowly stops being solid.

use crate::frame::ease;
use crate::gl::{Gl, Kind, Pair, Program, Target};
use crate::Chance;
use glow::HasContext;

pub struct Moment {
    /// 1 at the very end of a build-up.
    pub breath: f64,
    /// How hard something has just broken loose, 0 to 1.
    pub fell: f64,
    /// How far from solid it may get.
    pub aim: f64,
    pub dt: f64,
    pub time: f64,
    pub pulse: f64,
}

pub struct Bend {
    gl: Gl,
    pass: Program,
    own: Option<Pair>,
    inhale: f64,
    since: f64,
    deep: f64,
    before: f64,
    /// No two evenings wander off in the same direction.
    start: f64,
}

impl Bend {
    pub fn new(gl: &Gl, chance: &mut Chance) -> Self {
        Self {
            gl: gl.clone(),
            pass: Program::new(gl, None, shader!("bend.frag")),
            own: None,
            inhale: 0.0,
            since: 99.0,
            deep: 0.0,
            before: 0.0,
            start: chance() * 400.0,
        }
    }

    pub fn forget(&mut self) {
        self.own = None;
    }

    /// Draws the bent picture and returns it, or None when it stays as it is.
    pub fn show(&mut self, picture: &Target, moment: &Moment, draw: &dyn Fn()) -> Option<&Target> {
        let Moment { breath, fell, aim, dt, time, pulse } = *moment;
        // Let go at once, drawn in slowly.
        self.inhale = if breath > self.inhale { self.inhale + (breath - self.inhale) * ease(dt, 0.12) } else { self.inhale * (-dt / 0.07).exp() };
        if self.inhale < 0.002 {
            self.inhale = 0.0;
        }
        self.since = if fell > 0.97 && self.before <= 0.97 { 0.0 } else { self.since + dt };
        self.before = fell;
        self.deep += (aim - self.deep) * ease(dt, 2.0);
        if aim == 0.0 && self.deep < 0.003 {
            self.deep = 0.0;
        }
        if self.inhale == 0.0 && self.since > 1.6 && self.deep == 0.0 {
            return None;
        }
        if self.own.as_ref().is_some_and(|own| own.read().size() != picture.size()) {
            self.own = None;
        }
        let [w, h] = picture.size();
        let own = self.own.get_or_insert_with(|| Pair::new(&self.gl, w, h, Kind::Hdr));
        unsafe { self.gl.disable(glow::BLEND) }
        own.write().bind();
        self.pass.select();
        self.pass
            .texture("source", Some(picture.texture), 0)
            .texture("last", Some(own.read().texture), 1)
            .v2("size", [w, h])
            .f("inhale", self.inhale)
            .f("since", self.since)
            .f("deep", self.deep)
            .f("time", time + self.start)
            .f("pulse", pulse)
            .f("dt", dt);
        draw();
        own.swap();
        Some(own.read())
    }
}
