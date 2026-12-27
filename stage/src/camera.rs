//! Where the planet is looked at from. A page that is read can send the camera somewhere, and it flies there: off gently,
//! and from rest it arrives without swinging past. Sent somewhere nearer on the way, it still has its speed, so it drifts
//! a little too far once and comes back. In steps of a fixed length, like the planet itself, so every screen sees the same
//! flight.

use crate::body::{Swing, STEP};
use crate::math::{blend, length, normal, sub, V3};

/// How far the eye is from where the planet hangs, how much larger things are drawn for it, and the ground of the planet.
/// The same numbers as in planet.glsl.
const EYE: f64 = 2.1;
const LENS: f64 = 2.05;
const GROUND: f64 = 0.54;
/// The nearest it is ever brought, just over its ground, and the furthest it is ever sent.
const NEAREST: f64 = 1.4;
const FURTHEST: f64 = 9.0;
/// The way the axis of the planet points at rest.
const AXIS: V3 = [-0.41, 0.87, 0.30];
/// How many times a second it would swing, if it did.
const HURRY: f64 = 1.9;

#[derive(Default)]
pub struct Camera {
    at: [Swing; 3],
    left: f64,
    last: Option<f64>,
    /// Where it was sent with the last picture.
    was: V3,
}

impl Camera {
    /// One picture, `now` in milliseconds. Says how far the planet lies from where it usually hangs: right, up and nearer.
    /// `at_once` is for a browser that draws only when it is asked to, and the first picture is always there already.
    pub fn fly(&mut self, to: V3, now: f64, at_once: bool) -> V3 {
        let dt = self.last.map(|last| ((now - last) / 1000.0).clamp(0.0, 0.1));
        self.last = Some(now);
        let was = std::mem::replace(&mut self.was, to);
        let Some(dt) = dt.filter(|_| !at_once) else {
            self.at = to.map(|at| Swing { at, speed: 0.0 });
            return to;
        };
        self.left += dt;
        while self.left >= STEP {
            self.left -= STEP;
            // What is new counts from this picture on, so when it began does not depend on how many pictures there are.
            self.at.iter_mut().zip(was).for_each(|(at, was)| at.step(was, HURRY, 1.0));
        }
        self.at.map(|at| at.at)
    }
}

/// Where on the planet a place in the picture is, from 0 at its foot to 1 at its crown, seen from `view`. `at` goes from
/// -1 to 1, up being up. Whatever sounds stands up out of it, so a little beside it counts as well.
pub fn pitch(at: [f64; 2], wide: f64, high: f64, view: V3) -> Option<f64> {
    let small = if wide < high { wide / high * 1.25 } else { 1.0 };
    let way = [at[0] / small * wide / high / LENS, (at[1] - 0.05) / small / LENS, -1.0];
    // From the eye along that way until the ground is met, or to where it comes nearest.
    let from = sub([0.0, 0.0, EYE], view);
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (a, b) = (dot(way, way), dot(way, from));
    let under = b * b - a * (dot(from, from) - GROUND * GROUND);
    let met = (-b - under.max(0.0).sqrt()) / a;
    let place: V3 = std::array::from_fn(|i| from[i] + way[i] * met);
    if met < 0.0 || length(place) > GROUND * 1.2 {
        return None;
    }
    let up = dot(normal(place), normal(AXIS));
    Some((up * 0.5 + 0.5).clamp(0.0, 0.999))
}

/// Where it has to be looked at from so that it lies in the middle of a place in the picture and is as large as that.
/// `at` as in [`pitch`], `size` is how high the planet itself is, in parts of the picture's height.
pub fn fill(at: [f64; 2], size: f64, wide: f64, high: f64) -> V3 {
    let small = if wide < high { wide / high * 1.25 } else { 1.0 };
    let far = (GROUND * LENS * small / size.max(0.01)).clamp(EYE - NEAREST, EYE + FURTHEST);
    let by = LENS * small / far;
    [at[0] * wide / high / by, (at[1] - 0.05) / by, EYE - far]
}

/// Where in the picture the planet then lies, and how high it is: [`fill`] the other way round.
pub fn seen(view: V3, wide: f64, high: f64) -> ([f64; 2], f64) {
    let by = LENS / (EYE - view[2]) * if wide < high { wide / high * 1.25 } else { 1.0 };
    ([view[0] * by * high / wide, view[1] * by + 0.05], GROUND * by)
}

/// Several places one after the other, so many seconds at each, there and round again.
pub fn tour(places: &[V3], stay: f64, now: f64) -> V3 {
    places.get((now / 1000.0 / stay) as usize % places.len().max(1)).copied().unwrap_or_default()
}

/// So much of the way from one place to another, 0 to 1.
pub fn between(from: V3, to: V3, part: f64) -> V3 {
    let part = part.clamp(0.0, 1.0);
    // Soft at both ends, so that no part of a page ends with a jolt.
    let part = part * part * (3.0 - 2.0 * part);
    blend(from, to, part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{add, cross, times};

    const PLACES: [V3; 4] = [[0.0, 0.1, -0.2], [0.0, -0.6, 1.3], [-0.7, 0.0, 0.4], [0.0, 1.0, -1.9]];

    /// Where it is every tenth of a second, on a screen of so many pictures a second.
    fn film(pictures: f64, stay: f64) -> Vec<V3> {
        let mut camera = Camera::default();
        let mut seen = vec![];
        for picture in 0..(8.0 * pictures) as usize {
            let now = picture as f64 * 1000.0 / pictures;
            let at = camera.fly(tour(&PLACES, stay, now + 0.001), now, false);
            if picture % (pictures / 10.0) as usize == 0 {
                seen.push(at);
            }
        }
        seen
    }

    #[test]
    fn a_fast_screen_sees_the_same_flight() {
        for stay in [2.0, 0.4] {
            let slow = film(60.0, stay);
            for pictures in [30.0, 120.0, 180.0, 240.0] {
                let off = slow.iter().zip(film(pictures, stay)).map(|(a, b)| length(sub(*a, b))).fold(0.0, f64::max);
                // The longest way is 3.8.
                assert!(off < 0.02, "{off} at {pictures}, {stay}");
            }
        }
    }

    #[test]
    fn it_arrives_and_never_swings_past() {
        let mut camera = Camera::default();
        camera.fly([0.0; 3], 0.0, false);
        let (mut was, mut fastest) = (0.0, 0.0f64);
        for picture in 1..=180 {
            let [x, ..] = camera.fly([1.0, 0.0, 0.0], f64::from(picture) * 1000.0 / 60.0, false);
            assert!(x >= was - 1e-9 && x <= 1.0 + 1e-9, "{x} after {was}");
            fastest = fastest.max(x - was);
            was = x;
        }
        assert!(was > 0.999, "{was}");
        // Gently: never more than a twelfth of the way from one picture to the next.
        assert!(fastest < 1.0 / 12.0, "{fastest}");
    }

    #[test]
    fn stopped_on_the_way_it_drifts_a_little_and_comes_back() {
        for stopped in [6, 12, 20, 40] {
            let mut camera = Camera::default();
            camera.fly([0.0; 3], 0.0, false);
            let (mut aim, mut furthest, mut last) = (1.0, 0.0f64, 0.0);
            for picture in 1..=240 {
                if picture == stopped {
                    aim = last;
                }
                [last, ..] = camera.fly([aim, 0.0, 0.0], f64::from(picture) * 1000.0 / 60.0, false);
                furthest = furthest.max(last - aim);
            }
            assert!(furthest < 0.2 && (last - aim).abs() < 0.001, "{furthest} too far, stopped at {stopped}");
        }
    }

    #[test]
    fn it_starts_where_the_page_is_and_can_be_there_at_once() {
        let mut camera = Camera::default();
        assert_eq!(camera.fly(PLACES[1], 5000.0, false), PLACES[1]);
        assert_eq!(camera.fly(PLACES[2], 5016.0, true), PLACES[2]);
        assert_eq!(camera.fly(PLACES[2], 5032.0, false), PLACES[2]);
    }

    #[test]
    fn a_finger_finds_the_same_place_from_everywhere() {
        // A place on the ground that can be seen from the front, drawn as planet.glsl draws it.
        for n in [0.5f64, 0.0, -0.4] {
            let axis = normal(AXIS);
            let side = normal(cross(axis, [0.0, 0.0, 1.0]));
            let near = cross(side, axis);
            let place = add(times(axis, n * GROUND), times(near, (1.0 - n * n).sqrt() * GROUND));
            for view in [[0.0; 3], [0.3, 0.1, 0.3], [-0.2, -0.2, -0.8]] {
                for (wide, high) in [(1920.0, 1080.0), (390.0, 844.0)] {
                    let p = add(place, view);
                    let by = LENS / (EYE - p[2]) * if wide < high { wide / high * 1.25 } else { 1.0 };
                    let at = [p[0] * by * high / wide, p[1] * by + 0.05];
                    let found = pitch(at, wide, high, view).unwrap_or(-1.0);
                    assert!((found - (n * 0.5 + 0.5)).abs() < 1e-6, "{found} for {n} from {view:?}");
                }
            }
        }
        assert!(pitch([0.95, 0.95], 1920.0, 1080.0, [0.0; 3]).is_none());
        // Far away it is small, and the middle of the picture may have nothing in it.
        assert!(pitch([0.0, 0.0], 1920.0, 1080.0, [0.0, 1.0, -1.9]).is_none());
    }

    #[test]
    fn it_fills_the_place_it_is_given() {
        for (wide, high) in [(1920.0, 1080.0), (390.0, 844.0)] {
            for (at, size) in [([0.0, 0.0], 0.5), ([-0.4, 0.3], 0.3), ([0.6, -0.5], 0.12)] {
                let view = fill(at, size, wide, high);
                let (place, large) = seen(view, wide, high);
                assert!((place[0] - at[0]).abs() < 1e-9 && (place[1] - at[1]).abs() < 1e-9 && (large - size).abs() < 1e-9, "{place:?} {large}");
                // Whoever points at the middle of that place finds the planet there.
                assert!(pitch(at, wide, high, view).is_some());
            }
        }
        // Never so near that the eye would be inside.
        assert!(fill([0.0, 0.0], 9.0, 1920.0, 1080.0)[2] <= NEAREST + 1e-9);
    }

    #[test]
    fn half_way_is_half_way() {
        assert_eq!(between([0.0; 3], [2.0, 0.0, 0.0], 0.5), [1.0, 0.0, 0.0]);
        assert_eq!(between([0.0; 3], [2.0, 0.0, 0.0], 1.4), [2.0, 0.0, 0.0]);
    }

    #[test]
    fn it_is_home_soon_after_the_music_starts() {
        // The engine draws a trail in its own way while the camera is further off than this.
        for away in [[0.0, 0.66, -1.45], [2.94, -1.86, -4.39]] {
            let mut camera = Camera::default();
            camera.fly(away, 0.0, false);
            let mut at = away;
            for picture in 1..=120 {
                at = camera.fly([0.0; 3], f64::from(picture) * 1000.0 / 60.0, false);
            }
            assert!(length(at) < 0.01, "{at:?}");
        }
    }
}
