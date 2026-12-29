//! The stage: draws music as light, on any OpenGL ES 3 or WebGL 2 context it is handed.
//! It opens no window and makes no sound, so the app, the page and the tests all use this same one.

/// The text of a shader, as `build.rs` packed it.
macro_rules! shader {
    ($name:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/shaders/", $name))
    };
}

mod bend;
pub mod body;
pub mod camera;
mod ear;
mod engine;
pub mod frame;
pub mod gl;
mod guest;
mod haunt;
pub mod lights;
mod limit;
mod math;
mod melt;
pub mod model;
pub mod scenes;
pub mod sense;
pub mod skins;
pub mod song;
mod story;
pub mod textures;
mod trace;
pub mod trails;

pub use engine::{Engine, Kit, Scene};
pub use frame::Frame;
pub use guest::Company;

/// Chance, from 0 up to 1. Handed in, so that a test can do without it.
pub type Chance = Box<dyn FnMut() -> f64>;
