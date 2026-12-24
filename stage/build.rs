//! The shaders travel with the program, so what only people read in them stays here.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=shaders");
    println!("cargo:rerun-if-changed=build.rs");
    pack(Path::new("shaders"), &PathBuf::from(env::var_os("OUT_DIR").expect("a place to write to")).join("shaders"))
}

fn pack(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (here, there) = (entry.path(), to.join(entry.file_name()));
        if here.is_dir() {
            pack(&here, &there)?;
        } else {
            fs::write(there, fs::read_to_string(here)?.lines().map(bare).filter(|line| !line.is_empty()).map(|line| line + "\n").collect::<String>())?;
        }
    }
    Ok(())
}

/// A line without its comment. `//:` names a part that is shared, and stays.
fn bare(line: &str) -> String {
    let line = line.trim();
    let end = if line.starts_with("//:") { line.len() } else { line.find("//").unwrap_or(line.len()) };
    line[..end].trim_end().to_string()
}
