//! A skull made of grains, with nothing in its eyes. It is never drawn: every grain flies towards it from outside and
//! stops where bone begins, then asks how much bone is around it, so the holes are truly black.
//! The mouth follows the voices until it comes off its hinge, hard hits shake the head faster than an eye can follow,
//! loud parts wear the face away, and a drop blows it to pieces.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{glide, toward};
use crate::{Kit, Scene};

const GRAINS: i32 = 230_000;

struct Skull {
    grains: Program,
    jaw: f64,
    form: f64,
    shake: f64,
    skew: f64,
    rested: f64,
    loom: f64,
    dark: f64,
    night: f64,
    chapter: i64,
    was: f64,
    into: f64,
    among: bool,
    crowd: f64,
    came: i64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Skull {
        grains: Program::new(&kit.gl, Some(shader!("skull.vert")), shader!("skull.frag")),
        jaw: 0.0,
        form: 0.0,
        shake: 0.0,
        skew: 1.0,
        rested: 0.0,
        loom: 0.0,
        dark: 0.0,
        night: 9.0,
        chapter: -1,
        was: 0.0,
        into: 99.0,
        among: false,
        crowd: 0.0,
        came: 0,
    })
}

impl Scene for Skull {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, drop, tension, rest) = (frame.dt, frame.drop, frame.tension, frame.rest);
        let ease = |seconds: f64| ease(dt, seconds);
        // Voices sit in the middle of the sound: the mouth follows them, opening faster than it shuts.
        let sung = if frame.signal {
            (frame.hits.mid * 0.55 + frame.mid * 0.75 + drop * 0.5).min(1.0) * (1.0 - tension * 0.9)
        } else {
            0.05 + 0.04 * (frame.time * 0.6).sin()
        };
        // The drop turns it on whoever is watching, mouth hanging.
        let facing = if drop > 0.12 { (drop * 1.6).min(1.0) } else { 0.0 };
        glide(&mut self.loom, facing, dt, 0.09, 1.1);
        // In a quiet stretch, or when a new part begins without a bang, it goes dark for a moment and comes back.
        self.night += dt;
        if (frame.chapters != self.chapter && drop < 0.1) || (self.night > 26.0 && frame.energy < 0.45 && frame.beat) {
            if self.chapter >= 0 && self.night > 12.0 {
                self.night = 0.0;
            }
            self.chapter = frame.chapters;
        }
        let out = if self.night < 2.6 && drop < 0.1 && rest < 0.5 { 1.0 } else { 0.0 };
        glide(&mut self.dark, out, dt, 0.3, 0.7);
        glide(&mut self.jaw, sung.max(self.loom * 1.05), dt, 0.045, 0.13);
        // Every part of the song has its own head.
        toward(&mut self.form, [0.0, 1.0, 2.0, 0.0, 3.0][frame.chapters.rem_euclid(5) as usize], ease(0.8));
        // It shakes only now and then, on the hardest hits, and never for long: that is what makes it frightening.
        self.rested += dt;
        if frame.beat && frame.kick > 0.55 && frame.energy > 0.5 && self.rested > 4.5 {
            self.rested = 0.0;
            self.skew = -self.skew;
        }
        let shaking = if self.rested < 0.5 && rest < 0.5 { 1.0 } else { tension.powi(3) * 0.3 };
        glide(&mut self.shake, shaking, dt, 0.07, 0.22);
        // Every other drop pulls the viewer in through its eye, and leaves them among the others until the song turns.
        self.into += dt;
        if drop > self.was + 0.3 && !self.among {
            self.into = 0.0;
            self.came = frame.chapters;
        }
        self.was = drop;
        if self.into < 0.5 && self.into + dt >= 0.42 {
            self.among = true;
            self.into = 9.0;
        }
        if self.among && self.into > 15.0 && (frame.chapters != self.came || self.into > 40.0 || tension > 0.75) {
            self.among = false;
        }
        self.crowd = if self.among { (self.crowd + dt * 1.6).min(1.0) } else { (self.crowd - dt * 0.9).max(0.0) };
        let fall = if !self.among && self.into < 0.5 { (self.into / 0.42).min(1.0).powi(2) } else { 0.0 };
        kit.select(&self.grains)
            .f("crowd", self.crowd)
            .f("dive", fall)
            .f("shake", self.shake * (1.0 - self.crowd))
            .f("skew", self.skew)
            .f("loom", self.loom)
            .f("dark", self.dark)
            .f("voices", self.jaw)
            .f("form", self.form);
        kit.add();
        kit.points(GRAINS);
    }
}
