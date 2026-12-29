//! Grains hold the shape of a planet. Each circle of latitude is a pitch, so what sounds stands up out of the ground, and
//! notes and kicks run round it as waves. It has weight: see [`crate::body`]. Rings of dust go round it, each at the speed
//! it has to have so far out.

use crate::body::{rings, Body};
use crate::gl::{Program, Table};
use crate::trace::Trace;
use crate::{Kit, Scene};

/// For a picture that is 780 high or more. A smaller one has no room for all of them.
const GROUND: f64 = 100_000.0;
const RINGS: f64 = 38_000.0;
const DUST: f64 = 8_000.0;
/// Places in the table of waves: from where it was struck to the far side, and from then to the end.
const TABLE: [i32; 2] = [128, 160];

struct Planet {
    body: Body,
    trace: Trace,
    rung: Table,
    ground: Program,
    rings: Program,
    dust: Program,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let program = |vert| Program::new(&kit.gl, Some(vert), shader!("planet.frag"));
    let [wide, high] = TABLE;
    let rung = Table::smooth(&kit.gl, wide, high);
    rung.fill(&rings(wide as usize, high as usize));
    Box::new(Planet {
        body: Body::default(),
        trace: Trace::default(),
        rung,
        ground: program(shader!("planet.vert")),
        rings: program(shader!("planet.rings.vert")),
        dust: program(shader!("planet.dust.vert")),
    })
}

impl Scene for Planet {
    fn draw(&mut self, kit: &Kit) {
        self.body.read(&kit.frame);
        self.trace.read(&kit.frame);
        let body = &self.body;
        let form = [body.squash.at.clamp(-0.22, 0.34), body.size.at, body.reach.at.clamp(0.7, 1.9), body.halo];
        // What is looked at stays sharp from everywhere, so how near it is goes along by itself in the fourth.
        let ([x, y, z, _], [right, up, near]) = (body.hangs(), kit.frame.view);
        let motion = if kit.reduced_motion { 0.3 } else { 1.0 };
        let hangs = [x * motion + right, y * motion + up, z * motion + near, near];
        let part = (kit.frame.unit * 1.15).clamp(0.45, 1.0);
        let lay = |program: &Program, grains: f64| {
            // As many in every cloud.
            let grains = (grains * part / 10.0).round() * 10.0;
            kit.select(program)
                .f("grains", grains)
                .list3("stand", &body.stands(kit.frame.time))
                .list3("lies", &body.lies(kit.frame.time))
                .v4("hangs", hangs)
                .v4("form", form)
                .list2("shaken", &body.shaken);
            grains as i32
        };
        kit.add();
        let grains = lay(&self.ground, GROUND);
        let waves = body.waves.map(|wave| [wave.from[0], wave.from[1], wave.from[2], wave.ago]);
        self.ground.list4("waves", &waves).list2("force", &body.waves.map(|wave| [wave.hard, wave.wide])).f("rough", body.rough).f("owed", kit.frame.owed);
        self.ground.texture("rung", Some(self.rung.texture), 0);
        kit.points(grains);
        // The same seeds stay in orbit. Accents bring out more of them, and a drop all there are.
        let [fell, heavy] = body.shaken[2];
        let open = heavy * (-fell * 0.8).exp();
        let grains = lay(&self.rings, RINGS * (0.52 + 0.48 * body.halo.max(open)));
        self.rings.f("round_", body.round).list2("trace", &self.trace.line);
        kit.points(grains);
        // Hats close together can leave several clouds in flight.
        if body.clouds.iter().all(|cloud| cloud.ago > 2.6) {
            return;
        }
        let grains = lay(&self.dust, DUST);
        self.dust.list3("clouds", &body.clouds.map(|cloud| [cloud.ago, cloud.hard, cloud.seed]));
        kit.points(grains);
    }
}
