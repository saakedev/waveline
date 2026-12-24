//! One hundred and thirty thousand lights that flock like starlings in the dark. The graphics card moves them itself:
//! where each is and how it flies are two pictures, and a rough map of the flock lets every bird see its neighbours, so
//! waves of turning roll through a single body with a sharp skin. Now and then the flock almost becomes a shape (an eye,
//! a hand, a spider that walks at you) and then lets go. A build-up winds it into a trembling ball; the drop bursts it
//! past the lens and it comes together again as the next shape.

use crate::gl::{Pair, Program, Target};
use crate::math::glide;
use crate::{Kit, Scene};
use glow::HasContext;

const WIDE: i32 = 512;
const HIGH: i32 = 256;
const BIRDS: i32 = WIDE * HIGH;
/// Side of the picture that holds the map, slice beside slice.
const MAP: f64 = 128.0;
/// So many birds draw themselves into the map each time.
const MAPPED: i32 = BIRDS / 4;

struct Swarm {
    /// Used once, for where they all begin.
    begin: Option<[Program; 2]>,
    place: Pair,
    flight: Pair,
    map: Target,
    splat: Program,
    steer: Program,
    fly: Program,
    birds: Program,
    form: f64,
    shape: i64,
    changed: f64,
    was: f64,
    jaw: f64,
    burst: f64,
    kick: f64,
    way: [f64; 2],
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let gl = &kit.gl;
    let (width, height) = (f64::from(WIDE), f64::from(HIGH));
    Box::new(Swarm {
        begin: Some([shader!("swarm.0.frag"), shader!("swarm.1.frag")].map(|source| Program::new(gl, None, source))),
        place: kit.pair(width, height),
        flight: kit.pair(width, height),
        map: kit.target(MAP, MAP),
        splat: Program::new(gl, Some(shader!("swarm.2.vert")), shader!("swarm.2.frag")),
        steer: Program::new(gl, None, shader!("swarm.3.frag")),
        fly: Program::new(gl, None, shader!("swarm.4.frag")),
        birds: Program::new(gl, Some(shader!("swarm.5.vert")), shader!("swarm.5.frag")),
        form: 0.0,
        shape: 0,
        changed: -10.0,
        was: 0.0,
        jaw: 0.0,
        burst: 0.0,
        kick: 0.0,
        way: [0.4, 0.3],
    })
}

impl Scene for Swarm {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let dt = frame.dt.min(0.05);
        // Where they all begin.
        for (program, pair) in self.begin.take().iter().flatten().zip([&mut self.place, &mut self.flight]) {
            kit.solid();
            pair.write().bind();
            kit.select(program);
            kit.full();
            pair.swap();
        }
        let (travel, tension, drop) = (frame.travel, frame.tension, frame.drop);
        if dt > 0.0 {
            let mut burst_now = 0.0;
            if drop > 0.85 && drop > self.was + 0.25 {
                (self.burst, burst_now) = (1.0, 1.0);
                self.shape = (self.shape + 1) % 3;
                self.changed = travel;
            }
            self.was = drop;
            self.burst *= (-dt / 0.58).exp();
            // Every hard kick hits the flock from another side.
            if frame.kick > 0.62 && self.kick < 0.45 {
                self.kick = self.kick.max(frame.kick);
                let a = travel * 2.3 + frame.cue * 1.7;
                self.way = [a.cos(), a.sin() * 0.7];
            }
            self.kick *= (-dt / 0.22).exp();
            // The mouth follows the voices, quicker to open than to close.
            let sung = if frame.signal { (frame.hits.mid * 0.6 + frame.mid * 0.75).min(1.0) * (1.0 - tension * 0.85) } else { 0.06 };
            glide(&mut self.jaw, sung, dt, 0.05, 0.14);
            // Shapes come up for about three seconds, unannounced and never stiff, and always right after a burst.
            let cycle = (travel % 11.5) / 11.5;
            let usual = ((cycle - 0.42) / 0.14).clamp(0.0, 1.0) * ((0.84 - cycle) / 0.16).clamp(0.0, 1.0);
            let after = ((0.78 - drop) / 0.3).clamp(0.0, 1.0) * ((drop - 0.06) / 0.2).clamp(0.0, 1.0);
            let form = ((usual * 0.86).max(after * 0.92) * (1.0 - tension) * (1.0 - frame.rest * 0.85)).min(0.92);
            if usual < 0.01 && after < 0.01 && travel - self.changed > 5.0 {
                self.shape = (self.shape + 1) % 3;
                self.changed = travel;
            }
            glide(&mut self.form, form, dt, 0.65, 0.95);

            // A quarter of the birds draw the map the others fly by.
            self.map.bind();
            unsafe {
                kit.gl.clear_color(0.0, 0.0, 0.0, 0.0);
                kit.gl.clear(glow::COLOR_BUFFER_BIT);
            }
            kit.add();
            self.select(kit, &self.splat, false);
            kit.points(MAPPED);

            kit.solid();
            self.flight.write().bind();
            self.select(kit, &self.steer, true)
                .f("dt", dt)
                .f("formAmt", self.form)
                .f("formIdx", self.shape as f64)
                .f("jaw", self.jaw)
                .f("burstPulse", self.burst)
                .f("dropKick", burst_now)
                .f("kickPulse", self.kick)
                .v2("kickDir", self.way);
            kit.full();
            self.flight.swap();

            self.place.write().bind();
            self.select(kit, &self.fly, true).f("dt", dt).f("riverWrap", if frame.chapters.rem_euclid(4) == 2 { 1.0 } else { 0.0 });
            kit.full();
            self.place.swap();
        }
        kit.canvas();
        kit.add();
        self.select(kit, &self.birds, true).f("formAmt", self.form).f("burstPulse", self.burst);
        kit.strips(4, BIRDS);
    }
}

impl Swarm {
    fn select<'a>(&self, kit: &Kit, program: &'a Program, mapped: bool) -> &'a Program {
        kit.select(program).texture("posTex", Some(self.place.read().texture), 0).texture("velTex", Some(self.flight.read().texture), 1);
        if mapped {
            program.texture("gridTex", Some(self.map.texture), 2);
        }
        program
    }
}
