//! Somebody else. Now and then, far back in whatever is playing, a figure stands and looks. It comes when nobody would
//! notice it coming, goes on a beat, and is a little closer the next time.

use crate::frame::{ease, Frame};
use crate::gl::{Gl, Program, Texture};
use crate::lights::Stops;
use crate::Chance;
use glow::HasContext;

/// The scenes it never comes to. In the crowd somebody who only stands there looks like a mistake.
const WITHOUT: [&str; 1] = ["crowd"];

struct Level {
    /// How tall it stands on the screen, where its feet are, and how blurred it is.
    tall: f64,
    y: f64,
    soft: f64,
}

const LEVELS: [Level; 7] = [
    Level { tall: 0.1, y: 0.39, soft: 0.02 },
    Level { tall: 0.15, y: 0.36, soft: 0.015 },
    Level { tall: 0.23, y: 0.31, soft: 0.012 },
    Level { tall: 0.36, y: 0.22, soft: 0.010 },
    Level { tall: 0.56, y: 0.1, soft: 0.009 },
    Level { tall: 0.92, y: -0.13, soft: 0.009 },
    Level { tall: 2.1, y: -1.1, soft: 0.010 },
];

/// How often it comes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Company {
    #[default]
    Never,
    /// Beside whatever else is on the screen: once a listener has forgotten that it can.
    Rarely,
    /// In a dark room, where the music is all there is.
    Often,
}

impl Company {
    /// Seconds of music before it comes for the first time.
    fn first(self, chance: &mut Chance) -> f64 {
        if self == Self::Rarely {
            180.0 + chance() * 180.0
        } else {
            50.0 + chance() * 40.0
        }
    }

    /// Seconds of music from one time to the next.
    fn next(self, chance: &mut Chance) -> f64 {
        if self == Self::Rarely {
            600.0 + chance() * 600.0
        } else {
            45.0 + chance() * 75.0
        }
    }

    /// The closest that is still too far away. In a window nobody would ever find the smallest ones.
    fn far(self) -> usize {
        if self == Self::Rarely {
            2
        } else {
            0
        }
    }
}

/// When it comes, where it stands and when it goes.
struct Visit {
    company: Company,
    /// The scene that is on is one it never comes to.
    barred: bool,
    /// What the wait was meant for.
    paced: Company,
    /// How close it stood last time, so that it is not further away on another evening.
    level: usize,
    wait: f64,
    here: bool,
    stayed: f64,
    fade: f64,
    long: f64,
    x: f64,
    turn: f64,
    turned: f64,
    lean: f64,
}

impl Visit {
    fn new() -> Self {
        Self {
            company: Company::Never,
            barred: false,
            paced: Company::Never,
            level: 0,
            wait: 0.0,
            here: false,
            stayed: 0.0,
            fade: 0.0,
            long: 0.0,
            x: 0.5,
            turn: 0.0,
            turned: 0.0,
            lean: 0.0,
        }
    }

    fn come(&mut self, chance: &mut Chance) {
        if self.barred {
            return;
        }
        self.here = true;
        (self.stayed, self.fade, self.turn) = (0.0, 0.0, 0.0);
        self.level = self.level.max(self.company.far());
        self.long = 9.0 + chance() * 9.0;
        // Never in the very middle until it is close.
        let side = if chance() < 0.5 { -1.0 } else { 1.0 };
        self.x = 0.5 + side * if self.level > 4 { 0.06 } else { 0.13 + chance() * 0.23 };
        self.lean = (chance() - 0.5) * 2.0;
        self.turned = if chance() < 0.5 { -1.0 } else { 1.0 } * (0.22 + chance() * 0.3);
    }

    fn go(&mut self, closer: bool, chance: &mut Chance) {
        self.here = false;
        self.fade = 0.0;
        self.wait = self.paced.next(chance);
        if closer {
            self.level += 1;
        }
        // Right in front of you once, and then not for a long time.
        if self.level >= LEVELS.len() {
            self.level = 0;
            self.wait = self.wait.max(420.0 + chance() * 300.0);
        }
    }

    fn set(&mut self, company: Company, chance: &mut Chance) {
        self.company = company;
        if company == Company::Never {
            if self.here {
                self.go(false, chance);
            }
        } else if company != self.paced {
            // Coming back to the same is no new beginning, or whoever stops the music now and then would never meet it.
            self.paced = company;
            self.wait = company.first(chance);
        }
    }

    /// A new scene takes it away: it belongs to the place it was seen in. And some scenes it never comes to.
    fn enter(&mut self, scene: &str, chance: &mut Chance) {
        if self.here {
            self.go(self.stayed > 5.0, chance);
        }
        self.barred = WITHOUT.contains(&scene);
    }

    fn update(&mut self, frame: &Frame, chance: &mut Chance) {
        if self.company == Company::Never || !frame.signal {
            if self.here && !frame.signal {
                self.fade *= (-frame.dt * 2.0).exp();
            }
            return;
        }
        if !self.here {
            if self.barred {
                return;
            }
            self.wait -= frame.dt;
            // It waits for a moment when nobody is looking for it: not in a drop, not in the middle of a build-up.
            if self.wait < 0.0 && frame.drop < 0.15 && frame.tension < 0.45 {
                self.come(chance);
            }
            return;
        }
        self.stayed += frame.dt;
        // Slower than anybody notices.
        self.fade = (self.stayed / 4.5).min(1.0);
        if self.stayed > self.long * 0.55 {
            self.turn += (1.0 - self.turn) * ease(frame.dt, 1.0 / 1.1);
        }
        if (self.stayed > 5.0 && frame.drop > 0.9) || (self.stayed > self.long && frame.beat && frame.kick > 0.5) || self.stayed > self.long + 8.0 {
            self.go(true, chance);
        }
    }
}

pub struct Guest {
    gl: Gl,
    pass: Program,
    visit: Visit,
}

impl Guest {
    pub fn new(gl: &Gl) -> Self {
        Self { gl: gl.clone(), pass: Program::new(gl, None, shader!("guest.frag")), visit: Visit::new() }
    }

    pub fn set(&mut self, company: Company, chance: &mut Chance) {
        self.visit.set(company, chance);
    }

    /// For looking at one of them; nothing in the app calls it.
    pub fn summon(&mut self, level: usize, chance: &mut Chance) {
        self.visit.set(Company::Often, chance);
        self.visit.level = level.min(LEVELS.len() - 1);
        self.visit.come(chance);
    }

    /// Another scene is on: `scene` is its name.
    pub fn enter(&mut self, scene: &str, chance: &mut Chance) {
        self.visit.enter(scene, chance);
    }

    pub fn update(&mut self, frame: &Frame, chance: &mut Chance) {
        self.visit.update(frame, chance);
    }

    /// Straight onto the picture. `glow` is a small, soft copy of the last one.
    pub fn show(&self, glow: Texture, size: [f64; 2], frame: &Frame, stops: &Stops, draw: &dyn Fn()) {
        let Visit { level, here, fade, turn, turned, lean, x, .. } = self.visit;
        if !here || fade <= 0.0 {
            return;
        }
        let Level { tall, y, soft } = LEVELS[level];
        self.pass.select();
        self.pass
            .list3("light", stops)
            .texture("glow", Some(glow), 0)
            .v2("size", size)
            .v2("foot", [x, y])
            .f("tall", tall)
            .f("fade", fade * fade * (3.0 - 2.0 * fade))
            .f("time", frame.time)
            .f("tilt", turned * turn)
            .f("lean", lean)
            .f("soft", soft)
            // Not from the start, and only when it is close enough to have a face.
            .f("eyes", if level > 1 { turn * (0.25 + 0.75 * frame.kick) * (level as f64 / 4.0).min(1.0) } else { 0.0 })
            .f("reach", if level == 5 { turn } else { 0.0 });
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            draw();
            self.gl.disable(glow::BLEND);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When it came, in seconds of music, and how close.
    fn hours(company: Company, seconds: usize, mut each: impl FnMut(&mut Visit, usize, &mut Chance)) -> Vec<(usize, usize)> {
        let mut seed = 7u32;
        let mut chance: Chance = Box::new(move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed) / f64::from(u32::MAX)
        });
        let (mut visit, mut came) = (Visit::new(), vec![]);
        visit.set(company, &mut chance);
        for i in 0..seconds {
            each(&mut visit, i, &mut chance);
            let was = visit.here;
            visit.update(&Frame { dt: 1.0, signal: true, ..Frame::default() }, &mut chance);
            if visit.here && !was {
                came.push((i, visit.level));
            }
        }
        came
    }

    #[test]
    fn it_never_comes_unasked() {
        assert!(hours(Company::Never, 20_000, |_, _, _| {}).is_empty());
    }

    #[test]
    fn in_a_window_it_comes_rarely_and_is_big_enough_to_be_seen() {
        let came = hours(Company::Rarely, 4 * 3600, |_, _, _| {});
        assert!((180..=362).contains(&came[0].0), "{came:?}");
        assert!(came.windows(2).all(|two| two[1].0 - two[0].0 >= 600), "{came:?}");
        assert!((11..=24).contains(&came.len()), "{came:?}");
        assert!(came.iter().all(|(_, level)| *level >= 2), "{came:?}");
    }

    #[test]
    fn in_a_dark_room_it_comes_as_often_as_ever() {
        let came = hours(Company::Often, 1200, |_, _, _| {});
        assert!((50..=92).contains(&came[0].0) && came[0].1 == 0, "{came:?}");
        assert!(came.len() >= 7, "{came:?}");
    }

    #[test]
    fn it_never_comes_to_the_crowd() {
        // The name has to be the one the scene really has.
        assert!(crate::scenes::SCENES.iter().any(|entry| entry.id == "crowd"));
        for company in [Company::Rarely, Company::Often] {
            // It is there when the crowd comes on, somebody calls it, and the switch goes off and on again.
            let came = hours(company, 6 * 3600, |visit, i, chance| {
                if i == 0 {
                    visit.come(chance);
                    assert!(visit.here);
                    visit.enter("crowd", chance);
                }
                if i % 1000 == 999 {
                    visit.come(chance);
                    visit.set(Company::Never, chance);
                    visit.set(company, chance);
                }
                assert!(!visit.here);
            });
            assert!(came.is_empty(), "{came:?}");
            // Every other scene still has it, also right after the crowd.
            let came = hours(company, 2 * 3600, |visit, i, chance| match i {
                0 => visit.enter("crowd", chance),
                3600 => visit.enter("planet", chance),
                _ => (),
            });
            assert!(came.len() > 2 && came[0].0 >= 3600, "{came:?}");
        }
    }

    #[test]
    fn stopping_the_music_now_and_then_does_not_keep_it_away_or_bring_it_sooner() {
        // Every two minutes back to the start screen and on again.
        let came = hours(Company::Rarely, 3600, |visit, i, chance| {
            if i % 120 == 119 {
                visit.set(Company::Never, chance);
                visit.set(Company::Rarely, chance);
            }
        });
        assert!((180..=362).contains(&came[0].0) && came.len() >= 3, "{came:?}");
        assert!(came.windows(2).all(|two| two[1].0 - two[0].0 >= 600), "{came:?}");
    }
}
