//! Crowd: a packed room of dark figures against the lights of the stage, and you stand among them, at the height of
//! their eyes. Nobody has a face and nobody turns round: they dance. The drum is in their knees, the snare brings
//! their hands together over their heads, each of them answers a pitch of their own with their arms, and all of it
//! runs through the room from the stage to the back like a wave. As the song winds up they get low and still. On the
//! drop everybody is in the air with both arms thrown up, the beams open, and you are pushed forward. When somebody
//! is feeling spooky a few of them have slowly come round: they stand still and look at you.
//! Parts: standing among them, looking about; walking through them to the stage.

use crate::frame::ease;
use crate::gl::{Mesh, Program, Target};
use crate::math::{blend, cross, normal, sub, toward, V3};
use crate::{Kit, Scene};
use glow::HasContext;

const BEAMS: usize = 7;
/// How many different people there are: models/people.py makes them, and the shader knows the number too.
const CAST: f64 = 8.0;
/// How many rows and columns each way from the lens a body is drawn in each of its sizes: close by, in the middle of
/// the room and far away.
const REACH: [[f64; 2]; 3] = [[3.0, 3.0], [10.0, 11.0], [32.0, 36.0]];
/// How many parts it goes through.
const PARTS: i64 = 2;
/// How far away the stage is.
const STAGE: f64 = 17.0;

struct Crowd {
    picture: Program,
    people: Program,
    bodies: Mesh,
    /// Which of the triangles are whose body in which size: where they begin, how many, whose, which size.
    sizes: Vec<[f32; 4]>,
    joints: Vec<[f64; 3]>,
    /// The people before the smoke is laid over them, and how far away every dot of them is.
    room: Option<Target>,
    part: i64,
    mode: i64,
    was: f64,
    /// A drop has made them wild. In a song without one they get there by themselves, and calm down again.
    wild: bool,
    waited: f64,
    /// How far the few who turn round when somebody is feeling spooky have come round: their heads, and the rest of
    /// them after their heads.
    look: f64,
    follow: f64,
    /// Counts the beats of the song, for everything in a dance that swings.
    step: f64,
    /// Goes to one on a drop and falls back: everybody leaves the floor.
    leap: f64,
    /// How long ago the song last dropped, in seconds.
    dropped: f64,
    /// Goes to one on a drop and falls back slowly: the beams open.
    lifted: f64,
    still: f64,
    arms: f64,
    /// How much the floor comes up at both sides.
    bowl: f64,
    z: f64,
    speed: f64,
    height: f64,
    side: f64,
    lean: f64,
    bump: f64,
    ahead: V3,
    top: V3,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let model = kit.model("people").expect("the people of the crowd");
    Box::new(Crowd {
        picture: Program::new(&kit.gl, None, shader!("crowd.show.frag")),
        people: Program::new(&kit.gl, Some(shader!("crowd.vert")), shader!("crowd.skin.frag")),
        bodies: kit.mesh(&model),
        sizes: model.pieces.clone(),
        joints: model.marks.iter().map(|mark| mark.map(f64::from)).collect(),
        room: None,
        part: -1,
        mode: 0,
        was: 0.0,
        wild: false,
        waited: 0.0,
        look: 0.0,
        follow: 0.0,
        step: 0.0,
        leap: 0.0,
        dropped: 99.0,
        lifted: 0.0,
        still: 0.0,
        arms: 0.4,
        bowl: 0.0,
        z: 0.0,
        speed: 0.3,
        height: 1.8,
        side: 0.0,
        lean: 0.0,
        bump: 0.0,
        ahead: [0.0, 0.0, 1.0],
        top: [0.0, 1.0, 0.0],
    })
}

/// Where the lens wants to be.
struct Aim {
    height: f64,
    side: f64,
    ahead: V3,
    top: V3,
    zoom: f64,
}

impl Scene for Crowd {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop, kick, energy) = (frame.dt, frame.travel, frame.tension, frame.drop, frame.kick, frame.energy);
        let ease = |seconds: f64| ease(dt, seconds);
        if drop > self.was + 0.22 {
            (self.part, self.wild, self.waited) = (frame.chapters, true, 0.0);
            (self.leap, self.dropped, self.lifted) = (1.0, 0.0, 1.0);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.wild, self.waited) = (frame.chapters, frame.chapters.rem_euclid(PARTS), false, 0.0);
        }
        self.was = drop;
        self.dropped += dt;
        let hold = ((tension - 0.04) / 0.3).clamp(0.0, 1.0);
        // A song without a drop does not leave them tame: after a while they are wild by themselves, later they calm
        // down, and you go on to the other part.
        self.waited += dt * if energy > 0.25 { 1.0 } else { 0.5 } * (1.0 - hold * 0.5);
        if !self.wild && self.waited > 11.0 && hold < 0.3 && kick > 0.3 {
            (self.wild, self.waited) = (true, 0.0);
        } else if self.wild && self.waited > 19.0 && drop < 0.1 && kick > 0.3 {
            (self.wild, self.waited, self.mode) = (false, 0.0, (self.mode + 1) % PARTS);
        }
        let (wild, mode) = (self.wild, self.mode);
        toward(&mut self.still, if wild { 0.0 } else { hold }, ease(if wild { 0.2 } else { 0.5 }));
        toward(&mut self.leap, 0.0, ease(0.42));
        toward(&mut self.lifted, 0.0, ease(2.2));
        // Nobody turns round, unless somebody is feeling spooky: then a few of them slowly come round to you while
        // the song winds up or the room is wild, the head first.
        let look = f64::from(u8::from(kit.spooky && (wild || hold > 0.5)));
        toward(&mut self.look, look, ease(2.6));
        toward(&mut self.follow, look, ease(4.2));
        // A song whose beat is not known is danced to at a walking pace.
        self.step += dt * if frame.bpm > 30.0 { frame.bpm / 60.0 } else { 1.9 } * (0.3 + 0.7 * (1.0 - frame.rest));
        // After a drop every arm is thrown up for a while. Only a drop does that: when they get wild by themselves
        // the dance goes on as it was.
        let burst = self.dropped < 5.0;
        toward(&mut self.arms, if burst { 1.3 } else { (0.15 + energy * 0.5) * (1.0 - hold) }, ease(if burst { 0.12 } else { 0.5 }));
        toward(&mut self.bump, kick, ease(0.05));

        // The lens stays at the height of their eyes all song. The floor only breathes: it comes up a little at both
        // sides, so that the room is full to the horizon, and lies flat again.
        toward(&mut self.bowl, (0.5 - 0.5 * (travel * 0.2).cos()) * (1.0 - hold), ease(0.7));
        let bent = 0.006 + 0.022 * self.bowl;
        let (s, c) = ((travel * 0.17).sin(), (travel * 0.131).cos());

        // Standing among them, or walking through them to the stage; faster once they are wild, and a drop pushes
        // you forward.
        let usual = [0.36, 0.95][mode as usize % 2] * (0.5 + energy) * (1.0 - hold) * (1.0 - frame.rest * 0.6);
        toward(&mut self.speed, usual * if wild { 1.5 } else { 1.0 } + 2.6 * self.leap, ease(0.5));
        self.z += self.speed * dt;

        // As the song winds up the lens goes down with them, and comes up again on the drop.
        let dip = -0.16 * hold + 0.08 * self.leap;
        let (u, w) = ((travel * 0.37).sin(), (travel * 0.23 + 1.0).sin());
        let aim = if mode == 0 {
            // Among them, looking about.
            Aim {
                height: 1.80 + 0.10 * w + dip,
                side: 0.6 * u,
                ahead: [0.42 * (travel * 0.29).sin() + 0.2 * s, 0.01 - 0.04 * w, 1.0],
                top: [0.12 * (travel * 0.31 + 2.0).sin(), 1.0, 0.0],
                zoom: (1.12 + 0.18 * u) * (1.0 + 0.10 * self.leap),
            }
        } else {
            // Walking through them, with more of the room in the picture.
            Aim {
                height: 1.86 + 0.06 * c + dip,
                side: 0.35 * s,
                ahead: [0.28 * s, 0.03 + 0.03 * w, 1.0],
                top: [0.07 * s, 1.0, 0.0],
                zoom: 0.98 * (1.0 + 0.10 * self.leap),
            }
        };
        toward(&mut self.height, aim.height, ease(if wild { 0.8 } else { 0.6 }));
        toward(&mut self.side, aim.side, ease(0.8));
        self.ahead = normal(blend(self.ahead, aim.ahead, ease(if wild { 0.8 } else { 0.6 })));
        self.top = blend(self.top, aim.top, ease(0.8));
        toward(&mut self.lean, (travel * 0.9).sin() * 0.03 * energy, ease(0.3));
        let right = normal(cross(self.top, self.ahead));
        let up = cross(self.ahead, right);
        let zoom = aim.zoom * (1.0 + self.bump * 0.04) * if frame.width < frame.height { 1.05 } else { 1.0 };
        let shake = if wild { 0.0 } else { self.bump * 0.045 * (1.0 - hold) };
        let eye = [self.side + self.lean, self.height + shake, self.z];

        // The beams of the stage: they sweep over the room, stand still as the song winds up, and open on a drop.
        let (mut from, mut along, mut bands) = ([[0.0; 3]; BEAMS], [[0.0; 3]; BEAMS], [[0.0; 2]; BEAMS]);
        for i in 0..BEAMS {
            let n = i as f64;
            let f = n / (BEAMS - 1) as f64 * 2.0 - 1.0;
            let start = [f * 7.5, 4.6 - f.abs(), self.z + STAGE];
            let swing = (travel * 0.35 + n * 1.7).sin() * (1.0 - hold * 0.8);
            let end = [f * 5.0 + swing * 4.0, 3.4 + (travel * 0.27 + n * 2.1).cos() * 2.2, self.z + STAGE * 0.1];
            from[i] = start;
            along[i] = normal(sub(end, start));
            bands[i] = [0.04 + n / BEAMS as f64 * 0.92, 0.34 * (1.0 - hold * 0.45) * (1.0 + 0.3 * self.lifted)];
        }

        let [wide, high] = kit.room();
        if self.room.as_ref().is_none_or(|room| room.size() != [wide, high]) {
            self.room = Some(kit.deep(wide, high));
        }
        let Some(room) = &self.room else { return };
        room.bind();
        unsafe {
            kit.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            kit.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        kit.solid();
        kit.hide();
        let people = kit.select(&self.people);
        people
            .v3("eye", eye)
            .v3("ahead_", self.ahead)
            .v3("right", right)
            .v3("up", up)
            .f("zoom", zoom)
            .f("bent", bent)
            .f("look", self.look)
            .f("follow", self.follow)
            .f("step_", self.step % 64.0)
            .f("leap", self.leap)
            .f("arms", self.arms)
            .f("still", self.still)
            .v3("stage_", [0.0, 5.4, self.z + STAGE])
            .list3("joint", &self.joints);
        // Nearest first, so that whoever stands in front hides those behind before they are worked out.
        for size in 0..REACH.len() {
            for [first, count, whose, _] in self.sizes.iter().filter(|piece| piece[3] as usize == size) {
                let [rows, columns] = REACH[size];
                let inner = if size == 0 { [-1.0; 2] } else { REACH[size - 1] };
                // Whoever has an even number has the first body's bones. One of the cast stands in every eighth cell
                // of a row, and there is one more copy than that needs, because a row begins anywhere.
                people.f("which", f64::from(*whose)).f("body", f64::from(*whose % 2.0)).v4("ring", [rows, columns, inner[0], inner[1]]);
                let across = ((columns * 2.0 + 1.0) / CAST).floor() + 1.0;
                self.bodies.some(*first as i32, *count as i32, ((rows * 2.0 + 1.0) * across) as i32);
            }
        }
        kit.flat();
        kit.canvas();
        kit.select(&self.picture)
            .texture("people", Some(room.texture), 0)
            .v3("eye", eye)
            .v3("ahead_", self.ahead)
            .v3("right", right)
            .v3("up", up)
            .f("zoom", zoom)
            .list3("from", &from)
            .list3("toward", &along)
            .list2("beamBand", &bands);
        kit.solid();
        kit.full();
    }
}
