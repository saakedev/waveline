//! Crowd: a packed room of dark figures against the lights of the stage, and you stand among them, at the height of
//! their eyes. Nobody has a face and nobody turns round: they dance. The drum is in their knees, the snare brings
//! their hands together over their heads, each of them answers a pitch of their own with their arms, and all of it
//! runs through the room from the stage to the back like a wave. As the song winds up they get low and still. On the
//! drop the floor springs up into a barrel and throws them: a heavy one turns them over in the air, a light one only
//! makes them hop. Everybody lands where they were thrown to, gives in the knees and walks back.
//! When somebody is feeling spooky, all of them turn round at once and look at you, and then they dance on. A few do
//! not. And one stands in your way who never moves with the beat, whatever the floor does: when you have walked past,
//! it is another one, and nearer.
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
    roll: Roll,
    watcher: Watcher,
    /// How far everybody has turned round, and for how long they still will.
    stare: f64,
    staring: f64,
    /// Spooky a picture ago.
    dark: bool,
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
        roll: Roll::default(),
        watcher: Watcher::default(),
        stare: 0.0,
        staring: 0.0,
        dark: false,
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

/// A drop rolls the floor up around the lens. Keep the circumference
/// wider than the visible row of people, even at the top of the swing.
#[derive(Default)]
struct Roll {
    at: f64,
    speed: f64,
    surge: f64,
    spooky: bool,
}

impl Roll {
    /// `drop` is how heavy the drop is that comes with this picture, if one does.
    fn step(&mut self, dt: f64, drop: Option<f64>, spooky: bool, calm: bool) -> f64 {
        if let Some(heavy) = drop {
            self.surge = 0.35 + 0.65 * heavy;
        } else if spooky && !self.spooky {
            self.surge = 0.72;
        }
        self.spooky = spooky;
        let steps = (dt * 120.0).ceil().max(1.0);
        let step = dt / steps;
        for _ in 0..steps as usize {
            let target = self.surge * if spooky { 1.22 } else { 0.82 };
            self.speed += ((target - self.at) * 44.0 - self.speed * 8.5) * step;
            self.at += self.speed * step;
            self.surge *= (-step / 1.6).exp();
        }
        self.at.clamp(0.0, 1.0) * if calm { 0.14 } else { 1.0 }
    }
}

/// So deep and so wide is the floor one of them stands on. The shader knows both.
const ROW: f64 = 0.66;
const APART: f64 = 0.6;
/// How many rows ahead the watcher stands: every time a little nearer, and then further away again. Never so far that
/// their eyes would be lost in a small picture.
const AHEAD: [i64; 3] = [7, 6, 5];
/// Seconds until somebody else takes over, when nobody walks past.
const WATCHES: f64 = 26.0;

/// The one who does not dance. Nobody is put there: it is one of the dancers, who stops and turns round, and when
/// they turn back to the stage another one has already stopped.
#[derive(Default)]
struct Watcher {
    /// Which column and row they stand in, as long as anybody does.
    cell: Option<[i64; 2]>,
    /// How far they have come round.
    seen: f64,
    since: f64,
    times: usize,
    leaves: bool,
    /// Spooky a picture ago.
    dark: bool,
}

impl Watcher {
    /// `eye` is where the lens is, across and along the room, and `slope` how far it looks to the side for every step
    /// ahead.
    fn step(&mut self, dt: f64, [x, z]: [f64; 2], slope: f64, spooky: bool) {
        self.since += dt;
        let ahead = self.cell.map(|[_, row]| row as f64 * ROW - z);
        if spooky && !self.dark {
            // Whoever is still turning away when the switch comes back on turns round again.
            (self.since, self.times) = (0.0, 0);
            self.leaves = ahead.is_none_or(|ahead| ahead < 1.5);
        }
        self.dark = spooky;
        self.leaves |= !spooky || self.since > WATCHES;
        // They look after you until you are past them. Then nobody sees them go, and the next one is there at once.
        let past = ahead.is_none_or(|ahead| ahead < -0.9);
        if past || self.leaves && self.seen < 0.03 {
            (self.cell, self.seen) = (None, 0.0);
            if !spooky {
                return;
            }
            let row = (z / ROW + 0.5).floor() as i64 + AHEAD[self.times % AHEAD.len()];
            let odd = 0.5 * row.rem_euclid(2) as f64;
            let across = x + slope.clamp(-0.6, 0.6) * 0.6 * (row as f64 * ROW - z);
            self.cell = Some([(across / APART - odd).round() as i64, row]);
            (self.since, self.leaves) = (0.0, false);
            self.times += 1;
        }
        // The switch is answered at once, and so is a gap. Somebody whose time is up takes theirs.
        let (aim, seconds) = if !self.leaves { (1.0, 0.22) } else { (0.0, if spooky { 0.3 } else { 0.18 }) };
        toward(&mut self.seen, aim, ease(dt, seconds));
    }

    /// Their column and row and how far they have come round, for the shader.
    fn tell(&self) -> V3 {
        self.cell.map_or([0.0, -1e6, 0.0], |[column, row]| [column as f64, row as f64, self.seen])
    }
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
        let fell = drop > self.was + 0.22;
        let roll = self.roll.step(dt, fell.then_some(frame.heavy), kit.spooky, kit.reduced_motion);
        if fell {
            (self.part, self.wild, self.waited) = (frame.chapters, true, 0.0);
            (self.leap, self.dropped, self.lifted) = (frame.heavy, 0.0, frame.heavy);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.wild, self.waited) = (frame.chapters, frame.chapters.rem_euclid(PARTS), false, 0.0);
        }
        self.was = drop;
        self.dropped += dt;
        // They get down as well when the bass is gone and everybody knows that it has to come back.
        let hold = ((tension - 0.04) / 0.3).clamp(0.0, 1.0).max(((frame.owed - 0.2) / 0.6).clamp(0.0, 1.0));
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
        // They start looking as soon as the switch is pressed. Their bodies
        // take longer than their heads, and they keep watching as we pass.
        let look = f64::from(u8::from(kit.spooky));
        toward(&mut self.look, look, ease(0.24));
        toward(&mut self.follow, look, ease(0.50));
        // The switch turns the whole room round for a moment.
        if kit.spooky && !self.dark {
            self.staring = 1.5;
        }
        self.dark = kit.spooky;
        self.staring -= dt;
        let stares = self.staring > 0.0 && kit.spooky;
        toward(&mut self.stare, f64::from(u8::from(stares)), ease(if stares { 0.16 } else { 0.42 }));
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
        let burst = self.dropped < 1.5 + 3.5 * frame.heavy;
        toward(&mut self.arms, if burst { 1.3 } else { (0.15 + energy * 0.5) * (1.0 - hold) }, ease(if burst { 0.12 } else { 0.5 }));
        toward(&mut self.bump, kick, ease(0.05));

        // Keep a shallow curve between drops. A small wave bends the room
        // on the beat, with a full cylinder reserved for the biggest drops.
        toward(&mut self.bowl, (0.5 - 0.5 * (travel * 0.2).cos()) * (1.0 - hold), ease(0.7));
        let push = if kit.reduced_motion { 0.0 } else { self.bump * 0.015 };
        let bent = (0.006 + 0.022 * self.bowl + push + 0.016 * self.look + 0.124 * roll).min(0.142);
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
        self.watcher.step(dt, [self.side, self.z], self.ahead[0] / self.ahead[2].max(0.2), kit.spooky);
        let right = normal(cross(self.top, self.ahead));
        let up = cross(self.ahead, right);
        let zoom = aim.zoom * (1.0 + self.bump * 0.04 - 0.22 * roll) * if frame.width < frame.height { 1.05 } else { 1.0 };
        let shake = if wild { 0.0 } else { self.bump * 0.045 * (1.0 - hold) };
        let eye = [self.side + self.lean, self.height + shake + 2.65 * roll * roll, self.z];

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
        let throws = match (kit.reduced_motion, kit.spooky) {
            (true, _) => 0.12,
            (_, true) => 1.0,
            _ => 0.8,
        };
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
            .f("beatAge", self.beat_age.min(10.0))
            .f("roll", roll)
            .f("sure", frame.sure)
            .f("stare", self.stare)
            .v3("watcher", self.watcher.tell())
            // Seconds since the floor threw them, and how hard. Whoever wants less of it sees them hop.
            .v2("flung", [self.dropped.min(60.0), frame.heavy * throws])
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
            .f("uncanny", self.look)
            .list3("from", &from)
            .list3("toward", &along)
            .list2("beamBand", &bands);
        kit.solid();
        kit.full();
    }
}

#[cfg(test)]
mod tests {
    use super::{Roll, Watcher, APART, ROW};

    #[test]
    fn the_room_rolls_on_a_drop_or_on_entering_spooky_mode_and_unwinds() {
        for fps in [24, 60, 144] {
            let turn = |spooky, drop, calm| {
                let mut roll = Roll::default();
                let mut high = 0.0f64;
                for i in 0..fps * 10 {
                    let at = roll.step(1.0 / fps as f64, (drop && i == 0).then_some(1.0), spooky, calm);
                    assert!((0.0..=1.0).contains(&at));
                    high = high.max(at);
                }
                assert!(roll.at < 0.01);
                high
            };
            let normal = turn(false, true, false);
            let dark = turn(true, true, false);
            assert!(normal > 0.55 && dark > normal + 0.2);
            assert!(turn(true, false, false) > 0.55);
            assert!(turn(true, true, true) < 0.15);
            assert_eq!(turn(false, false, false), 0.0);
        }
    }

    #[test]
    fn a_light_drop_bends_the_room_less() {
        let high = |heavy: f64| {
            let mut roll = Roll::default();
            (0..600).map(|i| roll.step(1.0 / 60.0, (i == 0).then_some(heavy), false, false)).fold(0.0, f64::max)
        };
        assert!(high(0.35) < 0.7 * high(1.0) && high(0.35) > 0.2);
    }

    /// How far ahead of the lens somebody watches, and how far to the side.
    fn stands(watcher: &Watcher, [x, z]: [f64; 2]) -> [f64; 2] {
        let [column, row, _] = watcher.tell();
        [row * ROW - z, (column + 0.5 * row.rem_euclid(2.0)) * APART - x]
    }

    #[test]
    fn somebody_watches_from_ahead_as_soon_as_it_is_spooky() {
        for (fps, z) in [24, 60, 144].into_iter().flat_map(|fps| [(fps, 0.0), (fps, 0.4), (fps, 57.3)]) {
            for before in [0, 3 * fps] {
                // Either the scene begins like that, or somebody throws the switch after a while.
                let (mut watcher, dt) = (Watcher::default(), 1.0 / fps as f64);
                (0..before).for_each(|_| watcher.step(dt, [0.3, z], 0.4, false));
                assert!(watcher.cell.is_none() && watcher.tell()[2] == 0.0);
                watcher.step(dt, [0.3, z], 0.4, true);
                let [ahead, side] = stands(&watcher, [0.3, z]);
                assert!((4.0..5.2).contains(&ahead) && side.abs() < 0.5 * ahead, "{fps} fps at {z}: {ahead} {side}");
                (0..fps / 2).for_each(|_| watcher.step(dt, [0.3, z], 0.4, true));
                assert!(watcher.seen > 0.85, "{fps} fps at {z}: {}", watcher.seen);
                // Off again: gone in well under a second, and nobody is left standing.
                (0..fps * 7 / 10).for_each(|_| watcher.step(dt, [0.3, z], 0.4, false));
                assert!(watcher.tell()[2] == 0.0, "{fps} fps at {z}: {}", watcher.seen);
            }
        }
    }

    #[test]
    fn the_switch_can_be_thrown_back_and_forth() {
        for fps in [24, 60, 144] {
            let (mut watcher, dt) = (Watcher::default(), 1.0 / fps as f64);
            (0..fps).for_each(|_| watcher.step(dt, [0.0, 0.0], 0.0, true));
            let first = watcher.cell;
            (0..fps / 6).for_each(|_| watcher.step(dt, [0.0, 0.0], 0.0, false));
            let left = watcher.seen;
            assert!((0.2..0.7).contains(&left), "{fps} fps: {left}");
            // The same one turns back, from where they were.
            watcher.step(dt, [0.0, 0.0], 0.0, true);
            assert!(watcher.cell == first && watcher.seen >= left && watcher.seen < left + 0.2);
            (0..fps / 2).for_each(|_| watcher.step(dt, [0.0, 0.0], 0.0, true));
            assert!(watcher.seen > 0.9);
            // Somebody who has been left behind does not: it is another one, ahead.
            watcher.step(dt, [0.0, 0.0], 0.0, false);
            watcher.step(dt, [0.0, 9.0], 0.0, true);
            assert!(watcher.cell != first && stands(&watcher, [0.0, 9.0])[0] > 4.0);
        }
    }

    #[test]
    fn the_gaze_is_held_until_you_are_past_and_the_next_one_is_nearer() {
        for fps in [24, 60, 144] {
            let (mut watcher, mut z, mut stood) = (Watcher::default(), 0.0, vec![]);
            let (mut gone, mut longest) = (0.0f64, 0.0f64);
            for i in 0..60 * fps {
                let (was, seen) = (watcher.cell, watcher.seen);
                z += 0.5 / fps as f64;
                watcher.step(1.0 / fps as f64, [0.2, z], 0.1, true);
                if watcher.cell != was {
                    stood.push(stands(&watcher, [0.2, z])[0]);
                    if let Some([_, row]) = was {
                        assert!(seen > 0.99 && row as f64 * ROW < z - 0.9, "{fps} fps: let go at {seen}");
                    }
                } else if i > fps {
                    gone = if watcher.seen < 0.6 { gone + 1.0 / fps as f64 } else { 0.0 };
                    longest = longest.max(gone);
                }
            }
            assert!(stood.len() >= 4 && stood[0] > stood[1] && stood[1] > stood[2] && stood[3] > stood[2], "{fps} fps: {stood:?}");
            assert!(stood[2] > 2.5 && longest < 0.3, "{fps} fps: {stood:?}, nobody watched for {longest} s");
        }
    }

    #[test]
    fn somebody_else_takes_over_when_nobody_walks() {
        let (mut watcher, mut cells) = (Watcher::default(), vec![]);
        for _ in 0..60 * 60 {
            watcher.step(1.0 / 60.0, [0.0, 0.0], 0.0, true);
            if cells.last() != Some(&watcher.cell) {
                cells.push(watcher.cell);
            }
        }
        assert_eq!(cells.len(), 3, "{cells:?}");
    }
}
