//! Falling into a flower that keeps opening out of its own middle: petals, a core, threads and dust, four of them at a
//! time inside each other. A build-up folds it tight and the drop tears it open.

use crate::frame::ease;
use crate::gl::{Mesh, Program};
use crate::math::{glide, toward};
use crate::{Kit, Scene};
use glow::HasContext;

/// Flowers inside each other, and what each of them is made of.
const FLOWERS: i32 = 4;
const PETALS: i32 = FLOWERS * 48 + 30;
const THREADS: i32 = FLOWERS * 48;
const DUST: i32 = 18_000 + THREADS * 24;

struct Bloom {
    petals: Program,
    cores: Program,
    threads: Program,
    dust: Program,
    petal: Mesh,
    core: Mesh,
    fall: f64,
    breath: f64,
    burst: f64,
    tight: f64,
    tear: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let gl = &kit.gl;
    Box::new(Bloom {
        petals: Program::new(gl, Some(shader!("bloom.0.vert")), shader!("bloom.0.frag")),
        cores: Program::new(gl, Some(shader!("bloom.1.vert")), shader!("bloom.1.frag")),
        threads: Program::new(gl, Some(shader!("bloom.2.vert")), shader!("bloom.2.frag")),
        dust: Program::new(gl, Some(shader!("bloom.3.vert")), shader!("bloom.3.frag")),
        petal: Mesh::sheet(gl, 32, 20),
        core: Mesh::sheet(gl, 20, 36),
        fall: 0.0,
        breath: 0.0,
        burst: 0.0,
        tight: 0.0,
        tear: 0.0,
    })
}

impl Bloom {
    fn select(&self, kit: &Kit, program: &Program) {
        kit.select(program)
            .f("uFallFrac", self.fall - self.fall.floor())
            .f("uGenBase", self.fall.floor() % 4096.0)
            .f("uBreath", self.breath)
            .f("uDropBurst", self.burst)
            .f("uTight", self.tight)
            .f("uTear", self.tear);
    }
}

impl Scene for Bloom {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, drop, kick) = (frame.dt, frame.drop, frame.kick);
        let speed = if frame.signal { (0.16 + frame.energy * 0.34 + kick * 0.2 + drop * 0.8) * (1.0 - frame.tension * 0.72) } else { 0.06 };
        self.fall += speed * dt;
        let breath = (kick * 1.15 + frame.bass * 0.20).min(1.4);
        glide(&mut self.breath, breath, dt, 0.032, 0.17);
        toward(&mut self.tight, frame.tension, ease(dt, 0.28));
        let burst = drop * drop * (3.0 - 2.0 * drop);
        glide(&mut self.burst, burst, dt, 0.24, 0.55);
        let tear = (if drop > 0.05 { (drop * 1.2).min(1.0) } else { 0.0 }).max(self.tear * (-dt / 2.2).exp());
        glide(&mut self.tear, tear, dt, 0.22, 0.9);

        kit.add();
        self.select(kit, &self.petals);
        self.petal.draw(PETALS);
        self.select(kit, &self.cores);
        self.core.draw(FLOWERS);
        self.select(kit, &self.threads);
        kit.strips(60, THREADS);
        // Dust adds its light; an eye covers what is behind it.
        unsafe { kit.gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE) }
        self.select(kit, &self.dust);
        kit.points(DUST);
    }
}
