//! Does changing scenes and skins as fast as a hand can leave anything behind? Twice the same twenty seconds: once
//! somebody hammers the keys, once nobody touches anything. After that both walk through every scene the same way, at
//! the same second of the same song. Whatever differs then was left behind by the hammering.
//!
//! Two pictures are compared. What the stage drew has to be the same, dot for dot. What is shown comes after the flash
//! limiter, and the limiter is meant to remember what it has let through: it may be holding another stretch of a
//! sparkling picture than it would have, so that one is only told, and must not have gone dark.

use crate::flash::small;
use crate::{read, save};
use stage::gl::{held, Gl, Held, Kind, Target};
use stage::scenes::SCENES;
use stage::Engine;
use std::cell::Cell;
use std::error::Error;
use std::rc::Rc;
use studio::show::{Settings, Show};

pub struct Ask<'a> {
    pub size: (i32, i32),
    /// The shortest wait between two keys, in pictures.
    pub every: u32,
    /// Seconds of hammering, and seconds every scene gets afterwards.
    pub storm: f64,
    pub land: f64,
    /// Where to keep the pictures, if anywhere.
    pub out: Option<&'a str>,
    pub scenes: Vec<&'static str>,
}

/// What one scene looked like after it was landed on.
struct Seen {
    scene: &'static str,
    /// Pictures that went by before it was on, or nothing if it never came.
    waited: Option<u32>,
    /// Small copies of what the stage drew and of what was shown, and what was shown in full.
    drawn: Vec<Vec<u8>>,
    small: Vec<Vec<u8>>,
    whole: Vec<Vec<u8>>,
    held: Held,
    kept: [usize; 3],
}

struct Pass {
    seen: Vec<Seen>,
    said: String,
}

const MOMENTS: [f64; 3] = [0.5, 0.75, 1.0];
/// How long each key is followed by nothing, in turns of the shortest wait.
const RHYTHM: [u32; 13] = [1, 1, 1, 3, 1, 1, 5, 1, 3, 1, 1, 1, 8];

fn pass(gl: glow::Context, ask: &Ask, hammer: bool) -> Pass {
    let from = Rc::new(Cell::new(0.0));
    let mut engine = {
        let (from, mut song) = (from.clone(), stage::song::song());
        Engine::new(gl, move |frame, now| song(frame, now - from.get()), Box::new(|| 0.5))
    };
    let gl: Gl = engine.gl();
    let (width, height) = ask.size;
    let screen = Target::new(&gl, f64::from(width), f64::from(height), Kind::Plain);
    engine.screen = Some(screen.fbo);
    engine.set_size(f64::from(width), f64::from(height));
    let mut show = Show::new(Settings::default(), Box::new(|| 0.5));
    let now = Cell::new(0.0);
    let tick = |engine: &mut Engine, show: &mut Show| {
        show.update(engine, None);
        engine.step(now.get(), 1.0 / 60.0);
        now.set(now.get() + 1000.0 / 60.0);
    };
    // Somebody looking for a scene: a run of quick keys, a short look, and on. The quick ones come faster than a scene
    // can be made, the looks are long enough for one to arrive.
    let (mut most, mut pressed, mut arrived, mut there) = ([0usize; 3], 0, 0, true);
    let (mut next, mut key) = (0, 0);
    for i in 0..(ask.storm * 60.0) as u32 {
        if hammer && i == next {
            // Mostly the next scene, now and then the next skin.
            if key % 4 == 3 {
                show.step_skin(1);
            } else {
                show.step_scene(1);
            }
            next = i + ask.every * RHYTHM[key % RHYTHM.len()];
            key += 1;
            pressed += 1;
        }
        tick(&mut engine, &mut show);
        let kept = engine.kept();
        (0..3).for_each(|k| most[k] = most[k].max(kept[k]));
        arrived += u32::from(show.settled() && !there);
        there = show.settled();
    }
    let skin = show.skin();
    let now_on = &show.settings;
    let said = format!(
        "{pressed} keys, {arrived} scenes came. Then: scene {}, light {}, texture {}, trail {}, skin {}. At most {} scenes made, {} being made, {} shaders waited for. Now {}.",
        now_on.scene,
        now_on.light,
        now_on.texture,
        now_on.trail,
        skin.map_or("none", |skin| skin.id),
        most[0],
        most[1],
        most[2],
        megabytes(held()),
    );
    // Both leave whatever was on, so that the first scene is as new to the one as to the other.
    let other = SCENES.iter().rev().map(|scene| scene.id).find(|id| ask.scenes.first() != Some(id)).unwrap_or(SCENES[0].id);
    show.set_scene(other);
    // The hammering itself is bright and restless, and the flash limiter and the light meter remember that for a
    // while, as they should. They are given time to settle, because they are not what is being looked for here.
    (0..600).for_each(|_| tick(&mut engine, &mut show));
    let mut seen = vec![];
    for scene in &ask.scenes {
        // Every scene hears the same stretch of the song: the groove.
        from.set(now.get() - 8000.0);
        show.set_scene(scene);
        let pictures = (ask.land * 60.0) as u32;
        let (mut waited, mut drawn, mut small_ones, mut whole) = (None, vec![], vec![], vec![]);
        for i in 0..pictures {
            tick(&mut engine, &mut show);
            if waited.is_none() && show.settled() {
                waited = Some(i);
            }
            if MOMENTS.iter().any(|part| (part * f64::from(pictures)) as u32 == i + 1) {
                let picture = read(&gl, &screen);
                small_ones.push(small(&picture, width as usize, height as usize));
                drawn.push(
                    engine.drawn().map_or_else(|| small_ones[small_ones.len() - 1].clone(), |stage| small(&read(&gl, stage), width as usize, height as usize)),
                );
                whole.push(picture);
            }
        }
        seen.push(Seen { scene, waited, drawn, small: small_ones, whole, held: held(), kept: engine.kept() });
    }
    Pass { seen, said }
}

fn megabytes(held: Held) -> String {
    format!("{} shaders, {} pictures, {:.0} MB", held.shaders, held.pictures, held.bytes as f64 / 1048576.0)
}

/// How far two pictures are apart: the mean difference of a dot, of 255.
fn apart(a: &[u8], b: &[u8]) -> f64 {
    a.iter().zip(b).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / a.len().max(1) as f64
}

pub fn run(fresh: &dyn Fn() -> glow::Context, ask: &Ask) -> Result<(), Box<dyn Error>> {
    let before = held();
    let storm = pass(fresh(), ask, true);
    println!("Hammered: {}", storm.said);
    println!(
        "Left on the graphics card when the stage is gone: {}.",
        megabytes(Held { shaders: held().shaders - before.shaders, pictures: held().pictures - before.pictures, bytes: held().bytes - before.bytes })
    );
    let calm = pass(fresh(), ask, false);
    println!("Untouched: {}", calm.said);
    let mut bad = vec![];
    for (after, clean) in storm.seen.iter().zip(&calm.seen) {
        let far = |a: &[Vec<u8>], b: &[Vec<u8>]| -> Vec<f64> { a.iter().zip(b).map(|(a, b)| apart(a, b)).collect() };
        let (drawn, shown) = (far(&after.drawn, &clean.drawn), far(&after.small, &clean.small));
        let light =
            |seen: &Seen| seen.small.iter().flatten().map(|dot| f64::from(*dot)).sum::<f64>() / seen.small.iter().map(Vec::len).sum::<usize>().max(1) as f64;
        let worst = drawn.iter().copied().fold(0.0, f64::max);
        let came = |seen: &Seen| seen.waited.map_or("never".to_string(), |pictures| pictures.to_string());
        let three = |far: &[f64]| far.iter().map(|far| format!("{far:5.2}")).collect::<Vec<_>>().join(" ");
        println!(
            "{:10} drawn apart {}  shown apart {}  light {:5.1} / {:5.1}  came after {:>5} / {:>5} pictures  holds {} / {}  scenes {:?} / {:?}",
            after.scene,
            three(&drawn),
            three(&shown),
            light(after),
            light(clean),
            came(after),
            came(clean),
            megabytes(after.held),
            megabytes(clean.held),
            after.kept,
            clean.kept,
        );
        if worst > 0.5 || after.waited.is_none() || light(after) < light(clean) * 0.5 {
            bad.push(after.scene);
        }
        if let Some(out) = ask.out {
            let (width, height) = ask.size;
            for (k, (a, b)) in after.whole.iter().zip(&clean.whole).enumerate() {
                save(&format!("{out}/{}-{k}-hammered.png", after.scene), width, height, a)?;
                save(&format!("{out}/{}-{k}-untouched.png", after.scene), width, height, b)?;
            }
        }
    }
    let (most, least) = (storm.seen.iter().map(|seen| seen.held.bytes).max().unwrap_or(0), calm.seen.iter().map(|seen| seen.held.bytes).max().unwrap_or(0));
    println!("Most held at once: {:.0} MB after hammering, {:.0} MB untouched.", most as f64 / 1048576.0, least as f64 / 1048576.0);
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("{} look different after hammering: {}", bad.len(), bad.join(", ")).into())
    }
}

/// The scenes somebody asked for, or all of them.
pub fn scenes(asked: &str) -> Vec<&'static str> {
    let all = SCENES.iter().map(|scene| scene.id);
    if asked == "all" {
        all.collect()
    } else {
        all.filter(|id| asked.split(',').any(|one| one == *id)).collect()
    }
}
