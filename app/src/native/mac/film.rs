//! Videos on a Mac.

use std::path::{Path, PathBuf};

pub struct Film;

impl Film {
    pub fn new(_: Option<&Path>, _: [usize; 2], _: Option<u32>) -> Result<Self, String> {
        Err("not here yet".into())
    }

    pub fn picture(&mut self, _: f64, _: &[u8]) -> Result<(), String> {
        Ok(())
    }

    pub fn sound(&mut self, _: &[[f32; 2]], from: usize, _: usize) -> Result<usize, String> {
        Ok(from)
    }

    pub fn close(self) -> Result<(), String> {
        Ok(())
    }
}

/// Where videos go: a folder of its own among the films of whoever is signed in.
pub fn folder() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Movies").join("Waveline"))
}

/// Opens the folder with this file picked out.
pub fn reveal(file: &Path) {
    let _ = std::process::Command::new("open").arg("-R").arg(file).spawn();
}
