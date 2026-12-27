//! Puts the page together, without any other tool: compiles it for the web and writes everything a server needs into a
//! folder: `cargo run -p page -- [folder]`, or `dist` when none is named.
//!   `--quick`  is there sooner, but bigger and slower, and says more when something goes wrong
//!   `--names`  as fast as it gets, and still says where its time goes
//!   `--serve`  shows it at http://localhost:5188 afterwards, until Ctrl+C
//!   `--check`  opens it in Chrome afterwards, out of sight, and fails when nothing is drawn
//!   `--day=2026-12-29`  with the stories of that day, instead of those of today: see `words.rs`
//!   `--pictures`  takes the pictures of the guides and the README again instead: see `pictures.rs`
//!   `--words`  only the pages to read, into a folder where all the rest is already

mod pictures;
mod posters;
mod serve;
mod words;

use std::error::Error;
use std::fs::{copy, create_dir_all, read, read_dir, read_to_string, remove_dir_all, write};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use wasm_bindgen_cli_support::Bindgen;

fn main() -> Result<(), Box<dyn Error>> {
    // Cargo says which checkout it was started in. Where two of them share a target folder, cargo may start the program of
    // the other one, and that would put together a page nobody asked for.
    let made = env!("CARGO_MANIFEST_DIR");
    let here = std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| made.into());
    let root = Path::new(&here).join("../..").canonicalize()?;
    if Path::new(made).join("../..").canonicalize().ok().as_ref() != Some(&root) {
        return Err(format!("this program was built in {made}: give every checkout a CARGO_TARGET_DIR of its own, or run cargo clean -p page").into());
    }
    let (options, places): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|word| word.starts_with("--"));
    let asks = |name: &str| options.iter().any(|word| word == name);
    if asks("--pictures") {
        return pictures::take_all(&root, &places);
    }
    let (quick, names, out) = (asks("--quick"), asks("--quick") || asks("--names"), places.first().map_or_else(|| root.join("dist"), PathBuf::from));
    let day = options.iter().find_map(|word| word.strip_prefix("--day="));
    // Where it was put together is nobody's business, so the names of folders stay out of it.
    let hide = [(root.clone(), "waveline"), (home("CARGO_HOME", ".cargo"), "cargo"), (home("RUSTUP_HOME", ".rustup"), "rust")];
    let hide: Vec<String> = hide.iter().map(|(from, to)| format!("--remap-path-prefix={}={to}", plain(from))).collect();
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let made = target.join("page");
    let compile = |programs: &[&str]| -> Result<(), Box<dyn Error>> {
        let mut args = vec!["build", "--target", "wasm32-unknown-unknown"];
        programs.iter().for_each(|name| args.extend(["-p", *name]));
        if !quick {
            args.extend(["--profile", "web"]);
        }
        let done = Command::new(env!("CARGO")).current_dir(&root).env("CARGO_ENCODED_RUSTFLAGS", hide.join("\u{1f}")).args(args).status()?;
        if !done.success() {
            return Err("the page did not compile".into());
        }
        let compiled = target.join("wasm32-unknown-unknown").join(if quick { "debug" } else { "web" });
        for name in programs {
            let mut bind = Bindgen::new();
            bind.input_path(compiled.join(name).with_extension("wasm")).web(true)?.typescript(false);
            bind.remove_name_section(!names).remove_producers_section(true).out_name(name).generate(&made)?;
        }
        Ok(())
    };
    // The two files of a program, and where they are.
    let program = |name: &str| -> Result<[String; 2], Box<dyn Error>> {
        let program = named(&out, name, "wasm", &read(made.join(format!("{name}_bg.wasm")))?)?;
        let glue = read_to_string(made.join(format!("{name}.js")))?.replace(&format!("{name}_bg.wasm"), &program);
        println!("{program}: {} KB", read(out.join("assets").join(&program))?.len() / 1024);
        Ok([named(&out, name, "js", glue.as_bytes())?, program])
    };
    let planet = || -> Result<[String; 2], Box<dyn Error>> {
        compile(&["planet"])?;
        Ok(program("planet")?.map(|file| format!("./assets/{file}")))
    };
    if asks("--words") {
        return words::put(&root, &out, day, planet);
    }
    let _ = remove_dir_all(&made);
    compile(&["web", "work"])?;

    if out.exists() {
        // Only ever what an earlier run of this left there.
        if !out.join("index.html").exists() && read_dir(&out)?.next().is_some() {
            return Err(format!("{} holds something else", out.display()).into());
        }
        remove_dir_all(&out)?;
    }
    create_dir_all(out.join("assets"))?;
    let page = root.join("web/page");
    // Named after what is in them, so that a browser may keep them forever.
    let put = |name: &str, script: &str, work: &str| -> Result<[String; 3], Box<dyn Error>> {
        let [glue, program] = program(name)?;
        let text = read_to_string(page.join(script))?;
        let text = [("{glue}", &*glue), ("{program}", &program), ("{work}", work)].iter().fold(text, |text, (from, to)| text.replace(from, &format!("./{to}")));
        Ok([named(&out, script.trim_end_matches(".js"), "js", text.as_bytes())?, glue, program])
    };
    // The page knows where to find what works beside it.
    let [work, ..] = put("work", "work.js", "")?;
    let [script, glue, program] = put("web", "start.js", &work)?;
    // The planet as a picture, for the moment before the real one is there.
    let picture = |name: &str| -> Result<String, Box<dyn Error>> {
        Ok(format!("./assets/{}", named(&out, name, "webp", &read(page.join(name).with_extension("webp"))?)?))
    };
    let index = read_to_string(page.join("index.html"))?
        .replace("{style}", &read_to_string(page.join("style.css"))?)
        .replace("{tall}", &picture("planet-tall")?)
        .replace("{wide}", &picture("planet-wide")?)
        .replace("{wider}", &picture("planet-wider")?)
        .replace("{song}", &song(&out)?)
        .replace("{script}", &format!("./assets/{script}"))
        .replace("{glue}", &format!("./assets/{glue}"))
        .replace("{program}", &format!("./assets/{program}"));
    write(out.join("index.html"), index)?;
    for (from, to) in [("public", ""), ("app/fonts", "fonts")] {
        carry(&root.join(from), &out.join(to))?;
    }
    words::put(&root, &out, day, planet)?;
    if asks("--check") {
        serve::check(&out)?;
    }
    if asks("--serve") {
        serve::serve(&out)?;
    }
    Ok(())
}

/// `WAVELINE_SONG` can name a song of one's own for "Play a song". Without one, Waveline plays what it makes itself.
fn song(out: &Path) -> Result<String, Box<dyn Error>> {
    let Some(from) = std::env::var_os("WAVELINE_SONG").map(PathBuf::from) else { return Ok(String::new()) };
    let name = from.file_name().ok_or("WAVELINE_SONG is not a file")?;
    create_dir_all(out.join("songs"))?;
    copy(&from, out.join("songs").join(name))?;
    Ok(format!("./songs/{}", name.to_string_lossy()))
}

fn home(name: &str, folder: &str) -> PathBuf {
    let usual = || std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|home| Path::new(&home).join(folder));
    std::env::var_os(name).map(PathBuf::from).or_else(usual).unwrap_or_default()
}

/// Windows writes a full path with a sign in front that nothing else understands.
fn plain(path: &Path) -> String {
    path.display().to_string().trim_start_matches(r"\\?\").to_string()
}

fn named(out: &Path, name: &str, ending: &str, bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    let name = format!("{name}-{:010x}.{ending}", hash.finish() & 0xff_ffff_ffff);
    write(out.join("assets").join(&name), bytes)?;
    Ok(name)
}

fn carry(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    create_dir_all(to)?;
    for entry in read_dir(from)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            carry(&entry.path(), &to.join(entry.file_name()))?;
        } else {
            copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}
