//! Crowd: a packed room of dark figures under the lights, and you stand among them, at the height of their eyes. Nobody
//! has a face: they dance. The drum is in their knees, the snare brings their hands together over their heads, each of
//! them answers a pitch of their own with their arms, and all of it runs through the room like a wave. Seven lamps fall
//! on them and do what the song does (`crowd/rig.rs`). In a tender song they sway together and hold small lights up.
//! As the song winds up they get down, until only the last lamp is on. When it lets go the floor rolls up round you
//! until it is closed (`crowd/ring.rs`): a heavy one turns them over in the air, a light one only makes them hop.
//! Everybody stands where they stand, and only you move.
//! When somebody is feeling spooky, one of the dancers looks over their shoulder at you now and then.
//! Parts: standing among them, looking about; walking through them to the stage.

#[path = "crowd/feel.rs"]
mod feel;
#[path = "crowd/looker.rs"]
mod looker;
#[path = "crowd/rig.rs"]
mod rig;
#[path = "crowd/ring.rs"]
mod ring;

use crate::frame::ease;
use crate::gl::{Mesh, Program, Target};
use crate::math::{blend, cross, glide, mix, normal, toward, V3};
use crate::{Kit, Scene};
use feel::Feel;
use glow::HasContext;
use looker::Looker;
use rig::{Cue, Rig, AWAY};
use ring::{Pit, Ring, APART, PEOPLE, ROW};

/// How many different people there are: models/people.py makes them.
const CAST: i64 = 8;
/// How many rows and columns each way from the lens somebody is still drawn in this size: close by, in the middle of
/// the room and far away.
const REACH: [[i64; 2]; 3] = [[3, 3], [10, 11], [32, PEOPLE]];
/// How many parts it goes through.
const PARTS: i64 = 2;
/// How much floor they leave free round you before a heavy one: none, because to make room they would have to slide.
const FREE: f64 = 0.0;
/// Nobody further away than this is seen.
const SEEN: f64 = 22.5;

struct Crowd {
    picture: Program,
    people: Program,
    bodies: Mesh,
    /// Which of the triangles are whose body in which size: where they begin, how many, whose, which size.
    sizes: Vec<[f32; 4]>,
    joints: Vec<[f64; 3]>,
    /// The people before the smoke is laid over them, and how far away every dot of them is.
    room: Option<Target>,
    /// Where everybody stands who can be seen, by size and by who of the cast they are.
    stand: [Vec<[f32; 2]>; 24],
    part: i64,
    mode: i64,
    feel: Feel,
    rig: Rig,
    ring: Ring,
    pit: Pit,
    looker: Looker,
    /// A drop has made them wild. In a song without one they get there by themselves, and calm down again.
    wild: bool,
    waited: f64,
    /// Counts the beats of the song, for everything in a dance that swings.
    step: f64,
    /// Goes up when the floor goes and falls back: everybody leaves it. How long ago that was, and how hard.
    leap: f64,
    dropped: f64,
    /// Seconds since a small one made a few of them hop.
    hopped: f64,
    /// It went, and the song has not let go of it yet.
    spent: bool,
    force: f64,
    still: f64,
    /// How long they have been down there, 0 to 1: everything draws together.
    waits: f64,
    arms: f64,
    tender: f64,
    /// How many of them hold a light up, 0 to 1.
    stars: f64,
    /// How much the floor comes up at both sides.
    bowl: f64,
    fold: f64,
    /// Seconds since a beat hit the front row.
    beat_age: f64,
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
        stand: Default::default(),
        part: -1,
        mode: 0,
        feel: Feel::new(),
        rig: Rig::new(),
        ring: Ring::default(),
        pit: Pit::default(),
        looker: Looker::default(),
        wild: false,
        waited: 0.0,
        step: 0.0,
        leap: 0.0,
        dropped: 99.0,
        hopped: 99.0,
        spent: false,
        force: 0.0,
        still: 0.0,
        waits: 0.0,
        arms: 0.4,
        tender: 0.0,
        stars: 0.0,
        bowl: 0.0,
        fold: 0.0,
        beat_age: 10.0,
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

/// Where the lens is and what it sees: ahead, right and up, how close, and how wide and high the picture is when its
/// shorter side is 1.
struct Lens {
    eye: V3,
    ahead: V3,
    right: V3,
    up: V3,
    zoom: f64,
    shape: [f64; 2],
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Chance that is always the same for the same row, for who of the cast begins it and how the eight are mixed.
fn mixed(row: i64) -> [i64; 2] {
    let chance = (row.rem_euclid(389) as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    [1 + 2 * (chance % 4) as i64, (chance / 4 % 8) as i64]
}

/// Everybody who can be seen from here, nearest row first, so that whoever stands in front hides those behind before
/// they are worked out. `high` is how high they may be in the air.
fn stands(lens: &Lens, ring: &Ring, high: f64, stand: &mut [Vec<[f32; 2]>; 24]) {
    stand.iter_mut().for_each(Vec::clear);
    let eye = lens.eye;
    let margin = high * lens.zoom;
    let middle = (eye[2] / ROW + 0.5).floor() as i64;
    let size = |row: i64, column: i64| REACH.iter().position(|[rows, columns]| row.abs() <= *rows && column.abs() <= *columns);
    for i in 0..=REACH[2][0] * 2 {
        // 0, 1, -1, 2, -2 and so on.
        let away = if i % 2 == 1 { i / 2 + 1 } else { -i / 2 };
        let row = middle + away;
        let z = row as f64 * ROW - eye[2];
        if z < -3.0 && lens.ahead[2] > 0.8 {
            continue;
        }
        let odd = 0.5 * row.rem_euclid(2) as f64;
        let [bent, round] = ring.bent(z);
        let wedge = APART * bent;
        let here = (eye[0].atan2(round - eye[1]) / wedge + 0.5 - odd).floor() as i64;
        let [step, start] = mixed(row);
        // Once round and not one more: in a closed ring the next one would stand in the first.
        for column in here - PEOPLE / 2..here + PEOPLE / 2 {
            let turn = (column as f64 + odd) * wedge;
            let (sin, cos) = turn.sin_cos();
            let middle = [(round - 1.0) * sin - eye[0], round - (round - 1.0) * cos - eye[1], z];
            let (depth, far) = (dot(middle, lens.ahead), dot(middle, middle).sqrt());
            // The picture is bent as in crowd.vert: this is how deep it counts there.
            let counts = (far + depth) * 0.5;
            if depth < -1.3
                || far > SEEN
                || dot(middle, lens.right).abs() * lens.zoom > (counts + high * 0.5) * lens.shape[0] + margin
                || dot(middle, lens.up).abs() * lens.zoom > (counts + high * 0.5) * lens.shape[1] + margin
            {
                continue;
            }
            let who = (start + column * step).rem_euclid(CAST);
            if let Some(size) = size(away, column - here) {
                stand[size * CAST as usize + who as usize].push([column as f32, row as f32]);
            }
        }
    }
}

impl Scene for Crowd {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop, kick, energy) = (frame.dt, frame.travel, frame.tension, frame.drop, frame.kick, frame.energy);
        let ease = |seconds: f64| ease(dt, seconds);
        // What they waited for is worth more, also in the moment it comes and they stop waiting.
        self.feel.waited = if self.dropped < 1.0 { self.feel.waited } else { self.waits };
        let slam = self.feel.step(frame);
        if let Some(force) = slam {
            (self.leap, self.dropped, self.force, self.spent) = (force, 0.0, force, true);
        } else if let Some(force) = self.feel.grows(frame) {
            self.leap += (force - self.force).max(0.0);
            self.force = self.force.max(force);
            self.ring.harder(self.force);
        }
        self.hopped = if self.feel.hops { 0.0 } else { self.hopped + dt };
        let heavy = self.dropped < 0.15 && self.force > 0.45;
        if heavy {
            (self.part, self.wild, self.waited) = (frame.chapters, true, 0.0);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.wild, self.waited) = (frame.chapters, frame.chapters.rem_euclid(PARTS), false, 0.0);
        }
        self.dropped += dt;
        let (drive, tender) = (self.feel.drive(), self.feel.tender() * (1.0 - frame.rest));
        // They get down as well when the bass is gone and everybody knows that it has to come back.
        let hold = ((tension - 0.04) / 0.3).clamp(0.0, 1.0).max(((frame.owed - 0.2) / 0.6).clamp(0.0, 1.0));
        // A song without a drop does not leave them tame: after a while they are wild by themselves, later they calm
        // down, and you go on to the other part.
        self.waited += dt * if energy > 0.25 { 1.0 } else { 0.5 } * (1.0 - hold * 0.5);
        if !self.wild && self.waited > 11.0 && hold < 0.3 && kick > 0.3 && drive > 0.5 {
            (self.wild, self.waited) = (true, 0.0);
        } else if self.wild && self.waited > 19.0 && drop < 0.1 && kick > 0.3 {
            (self.wild, self.waited, self.mode) = (false, 0.0, (self.mode + 1) % PARTS);
        }
        let (wild, mode) = (self.wild && self.dropped > 0.0, self.mode);
        // What they waited for has come: they dance before they wait for the next.
        self.spent &= hold > 0.25 && self.dropped < 9.0 || self.dropped < 1.5;
        let hold = if self.spent { 0.0 } else { hold };
        // Between two phrases of a soft song they breathe out.
        glide(&mut self.still, hold.max(0.3 * frame.quiet.breath), dt, 0.6, 0.14);
        toward(&mut self.leap, 0.0, ease(0.42));
        toward(&mut self.tender, tender, ease(1.2));
        // Steadily, so that every bar of it is more than the one before.
        self.waits = if self.still > 0.5 { (self.waits + dt / 10.0).min(1.0) } else { self.waits * (-dt / 0.3).exp() };
        self.pit.step(dt, self.still, slam.is_some());
        let free = FREE * self.pit.open;
        let speed = if frame.bpm > 30.0 { frame.bpm / 60.0 } else { 1.9 };
        self.step += dt * speed * (0.3 + 0.7 * (1.0 - frame.rest));
        // Pull the sway into phase without snapping to a new tempo.
        let offset = (frame.phase - self.step + 0.5).rem_euclid(1.0) - 0.5;
        self.step += offset * frame.sure * ease(0.20);
        self.beat_age += dt;
        if frame.beat || frame.hits.low > self.bump + 0.28 && self.beat_age > 0.22 {
            self.beat_age = 0.0;
        }
        // After a drop every arm is thrown up for a while. Only a drop does that: when they get wild by themselves
        // the dance goes on as it was.
        let burst = self.dropped < 1.0 + 3.5 * self.force;
        let usual = (0.15 + energy * 0.5) * (1.0 - hold) * (1.0 - 0.7 * self.tender);
        toward(&mut self.arms, if burst { mix(0.85, 1.3, ((self.force - 0.3) / 0.3).clamp(0.0, 1.0)) } else { usual }, ease(if burst { 0.12 } else { 0.5 }));
        toward(&mut self.bump, kick, ease(0.05));

        // Between two hits the floor is a shallow bowl, and the drum runs through it.
        toward(&mut self.bowl, 0.5, ease(0.7));
        let push = if kit.reduced_motion { 0.0 } else { self.bump * 0.015 };
        // In a tender song the floor already comes up round them while they wait, and all those lights with it.
        glide(&mut self.fold, self.waits * self.feel.ballad(), dt, 1.5, 1.0);
        self.ring.step(dt, slam, 0.006 + 0.022 * self.bowl + 0.042 * self.fold + push, frame.hits.low, kit.reduced_motion);
        let roll = self.ring.roll() * if kit.reduced_motion { 0.14 } else { 1.0 };
        // In a tender song some hold a light up, and while it holds its breath one after the other joins them. They stay
        // on all the way round the ring.
        let ballad = self.feel.ballad();
        let stars = tender * mix(0.25, 0.42 + 0.58 * self.waits, ballad);
        let stars = stars.max(0.34 * ((frame.rest - 0.35) / 0.45).clamp(0.0, 1.0));
        let stars = if roll > 0.05 && ballad > 0.3 { self.stars.max(stars) } else { stars };
        glide(&mut self.stars, stars, dt, 1.0, 2.0);
        let (s, c) = ((travel * 0.17).sin(), (travel * 0.131).cos());

        // Standing among them, or walking through them to the stage; faster once they are wild, and a drop pushes
        // you forward.
        let usual = [0.36, 0.95][mode as usize % 2] * (0.5 + energy) * (1.0 - hold) * (1.0 - frame.rest * 0.6) * (1.0 - 0.6 * self.tender);
        toward(&mut self.speed, usual * if wild { 1.5 } else { 1.0 } + 2.6 * self.leap, ease(0.5));
        self.z += self.speed * dt;

        // As the song winds up the lens goes down with them, and comes up again on the drop.
        let dip = -0.34 * self.still - 0.16 * self.waits + 0.08 * self.leap;
        let (u, w) = ((travel * 0.37).sin(), (travel * 0.23 + 1.0).sin());
        let aim = if mode == 0 {
            // Among them, looking about.
            Aim {
                height: 1.92 + 0.06 * w + dip,
                side: 0.22 * u,
                ahead: [0.14 * (travel * 0.29).sin() + 0.06 * s, 0.01 - 0.04 * w, 1.0],
                top: [0.12 * (travel * 0.31 + 2.0).sin(), 1.0, 0.0],
                zoom: (1.12 + 0.18 * u) * (1.0 + 0.10 * self.leap),
            }
        } else {
            // Walking through them, with more of the room in the picture.
            Aim {
                height: 1.96 + 0.06 * c + dip,
                side: 0.2 * s,
                ahead: [0.12 * s, 0.03 + 0.03 * w, 1.0],
                top: [0.07 * s, 1.0, 0.0],
                zoom: 0.98 * (1.0 + 0.10 * self.leap),
            }
        };
        toward(&mut self.height, aim.height, ease(if wild { 0.8 } else { 0.6 }));
        toward(&mut self.side, aim.side * (1.0 - free), ease(0.8));
        // In the ring it looks up a little, to where the floor comes together, and straight ahead.
        let looks = blend(aim.ahead, [0.0, 0.10, 1.0], roll);
        let looks = blend(looks, [0.0, -0.10, 1.0], free * (1.0 - roll));
        self.ahead = normal(blend(self.ahead, looks, ease(if roll > 0.1 { 0.25 } else { 0.7 })));
        self.top = blend(self.top, aim.top, ease(0.8));
        toward(&mut self.lean, (travel * 0.9).sin() * 0.03 * energy, ease(0.3));
        self.looker.step(dt, [self.side, self.z], self.ahead[0] / self.ahead[2].max(0.2), kit.spooky);
        let right = normal(cross(self.top, self.ahead));
        let up = cross(self.ahead, right);
        let zoom = aim.zoom * (1.0 + self.bump * 0.04) * (1.28 - 0.16 * roll) * (1.0 + 0.16 * self.waits) * if frame.width < frame.height { 1.05 } else { 1.0 };
        let shake = if wild { 0.0 } else { self.bump * 0.045 * (1.0 - hold) };
        let eye = [self.side + self.lean, self.height + shake + 2.65 * roll * roll, self.z];

        let cue = Cue {
            hold: self.still,
            waits: self.waits,
            drive,
            full: self.feel.full().max(f64::from(u8::from(wild))),
            tender: self.tender,
            ballad: self.feel.ballad(),
            slam,
            dark: self.feel.dark(frame) * self.pit.open,
            pit: free,
            calm: kit.reduced_motion,
        };
        let mut lamps = self.rig.step(frame, &kit.colours(), &cue, &self.ring);
        lamps.from.iter_mut().for_each(|from| from[2] += self.z);

        let [wide, high] = kit.room();
        if self.room.as_ref().is_none_or(|room| room.size() != [wide, high]) {
            self.room = Some(kit.deep(wide, high));
        }
        let Some(room) = &self.room else { return };
        // Whoever wants less of it sees them hop.
        let force = self.force * if kit.reduced_motion { 0.12 } else { 0.85 };
        let flung =
            if self.hopped < self.dropped { [self.hopped, if kit.reduced_motion { 0.1 } else { 0.5 * (1.0 - self.still) }] } else { [self.dropped, force] };
        let least = wide.min(high);
        let lens = Lens { eye, ahead: self.ahead, right, up, zoom, shape: [wide / least, high / least] };
        stands(&lens, &self.ring, 1.7 + if flung[0] < 3.0 { 2.0 * flung[1] } else { 0.0 }, &mut self.stand);
        self.bodies.stand(3, &self.stand.iter().flatten().flatten().copied().collect::<Vec<f32>>());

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
            .list1("bends", &self.ring.moments())
            .f("small", self.ring.small())
            .f("step_", self.step % 64.0)
            .f("beatAge", self.beat_age.min(10.0))
            .f("roll", roll)
            .f("sure", frame.sure)
            .f("tender", self.tender)
            .f("stars", self.stars)
            .f("touch", frame.quiet.touch)
            .v3("looker", self.looker.tell())
            // Seconds since the floor threw them, and how hard.
            .v2("flung", [flung[0].min(60.0), flung[1]])
            .f("arms", self.arms)
            .f("still", self.still)
            .f("waits", self.waits)
            .list3("lampAt", &lamps.from)
            .list3("lampTo", &lamps.along)
            .list2("lamp", &lamps.beam)
            .list3("tint", &lamps.tint)
            .v4("pool", [0.0, 0.1, self.z + AWAY, 1.5 * free])
            .list3("joint", &self.joints);
        for size in 0..REACH.len() {
            for [first, count, whose, _] in self.sizes.iter().filter(|piece| piece[3] as usize == size) {
                let list = size * CAST as usize + *whose as usize;
                let from = self.stand[..list].iter().map(Vec::len).sum();
                // Whoever has an even number has the first body's bones.
                people.f("body", f64::from(*whose % 2.0));
                self.bodies.there(*first as i32, *count as i32, from, self.stand[list].len());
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
            .v2("pit", [free, AWAY])
            .f("waits", self.waits)
            .list3("lampAt", &lamps.from)
            .list3("lampTo", &lamps.along)
            .list2("lamp", &lamps.beam)
            .list3("tint", &lamps.tint);
        kit.solid();
        kit.full();
    }
}
