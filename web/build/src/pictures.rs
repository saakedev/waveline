//! Takes the pictures of the guides, of the README and for sharing again, out of sight, with the planet as it is now:
//!   cargo run --release -p page -- --pictures            all of them
//!   cargo run --release -p page -- --pictures spotify    only those that begin so, or only its card: spotify-share
//! It needs Windows, a graphics card, ffmpeg and Chrome. `FFMPEG` and `CHROME` say where they are. What the planet wears and hears
//! in each of them stands here, the words that go over it in `web/pictures`, and how heavy each may be in `sizes.txt`.
//! Every film is watched for flashes before it counts.

use crate::posters::{PANES, PARTS, WAYS};
use std::collections::VecDeque;
use std::error::Error;
use std::fs::{copy, create_dir_all, metadata, read_to_string, remove_file, write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub type Done = Result<(), Box<dyn Error>>;

/// A planet to look at: its light, its surface and its trail, what it hears and from which second on.
struct Take {
    name: &'static str,
    look: [&'static str; 3],
    sound: &'static str,
    from: f64,
    /// The folder its pictures belong in.
    to: &'static str,
    /// Where it is looked at from, in a wide picture and in a tall one.
    wide: &'static str,
    tall: &'static str,
}

const WIDE: &str = "0,.09,-.86";
const TALL: &str = "0,.03,-1.38";
const fn take(name: &'static str, look: [&'static str; 3], sound: &'static str, from: f64) -> Take {
    Take { name, look, sound, from, to: "public/guide", wide: WIDE, tall: TALL }
}
/// One for every guide, and each in a light of its own.
const TAKES: [Take; 11] = [
    take("spotify", ["venom", "clean", "none"], "house", 13.0),
    take("does-spotify", ["candy", "clean", "none"], "After Hours", 52.0),
    take("youtube", ["infra", "clean", "melt"], "drum and bass", 12.0),
    take("online", ["oil", "clean", "ghosts"], "house", 21.0),
    take("pc", ["heat", "clean", "none"], "techno", 12.0),
    take("mac", ["silver", "clean", "none"], "Low Tide", 40.0),
    take("wmp", ["acid", "clean", "rainbow"], "house", 13.0),
    take("wallpaper", ["deep", "clean", "none"], "Glasshouse", 40.0),
    take("tv", ["black", "clean", "whirl"], "techno", 14.0),
    take("record", ["gold", "clean", "none"], "After Hours", 56.0),
    // The pictures of a story lie beside its words, so that they are not there before its day.
    Take { to: "web/words/how-music-visualizers-work", ..take("hearing", ["aurora", "clean", "none"], "house", 13.0) },
];
/// How long a film runs before it begins again, and how long its end takes to become its beginning.
const LONG: f64 = 8.0;
const SOFT: f64 = 0.6;

pub fn take_all(root: &Path, names: &[String]) -> Done {
    let studio = Studio::open(root)?;
    let wanted = |name: &str| names.is_empty() || names.iter().any(|asked| name.starts_with(asked.as_str()));
    // Everything there is, by the name it can be asked for with.
    type Job<'a> = (String, Box<dyn Fn() -> Done + Send + 'a>);
    let mut jobs: Vec<Job> = vec![];
    let studio = &studio;
    for take in &TAKES {
        jobs.push((take.name.into(), Box::new(move || studio.film(take))));
        jobs.push((format!("{}-share", take.name), Box::new(move || studio.card(take))));
    }
    jobs.push(("hero".into(), Box::new(|| studio.hero(false))));
    jobs.push(("hero-phone".into(), Box::new(|| studio.hero(true))));
    jobs.push(("skins".into(), Box::new(|| studio.skins())));
    jobs.push(("share".into(), Box::new(|| studio.share("public/share.jpg", [1200, 630]))));
    jobs.push(("social".into(), Box::new(|| studio.share("docs/images/social.jpg", [1280, 640]))));
    jobs.push(("wallpaper-desk".into(), Box::new(|| studio.desktop())));
    jobs.extend(WAYS.iter().map(|way| -> Job { (format!("get-{}", way.0), Box::new(move || studio.way(way))) }));
    jobs.extend(PANES.iter().map(|pane| -> Job { (pane.0.into(), Box::new(move || studio.pane(pane))) }));
    let parts: Vec<Job> = PARTS.iter().map(|part| -> Job { (part.0.into(), Box::new(move || studio.part(part))) }).collect();
    jobs.retain(|(name, _)| wanted(name));
    if PANES.iter().any(|pane| wanted(pane.0)) {
        studio.faces()?;
    }
    // Two at a time: one is drawn while the other is packed.
    let left = Mutex::new(VecDeque::from(jobs));
    let work = || -> Result<(), String> {
        loop {
            let next = left.lock().map_err(|error| error.to_string())?.pop_front();
            let Some((name, job)) = next else { return Ok(()) };
            job().map_err(|error| format!("{name}: {error}"))?;
        }
    };
    std::thread::scope(|scope| {
        let hands = [scope.spawn(work), scope.spawn(work)];
        hands.into_iter().try_for_each(|hand| hand.join().map_err(|_| "a take broke off".to_string())?)
    })?;
    // The page wants the graphics card for itself, so its pictures come last and one by one.
    if parts.iter().any(|(name, _)| wanted(name)) {
        studio.page()?;
    }
    parts.iter().filter(|(name, _)| wanted(name)).try_for_each(|(_, job)| job())
}

pub struct Studio {
    pub root: PathBuf,
    /// Where everything lies that is only on the way.
    pub desk: PathBuf,
    pub bench: PathBuf,
    pub ffmpeg: String,
    chrome: String,
    sizes: String,
}

impl Studio {
    fn open(root: &Path) -> Result<Self, Box<dyn Error>> {
        run(Command::new(env!("CARGO")).current_dir(root).args(["build", "--release", "-p", "bench"]))?;
        let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
        let desk = target.join("pictures");
        create_dir_all(&desk)?;
        Ok(Self {
            root: root.into(),
            desk,
            bench: target.join("release/bench").with_extension(std::env::consts::EXE_EXTENSION),
            ffmpeg: std::env::var("FFMPEG").unwrap_or_else(|_| "ffmpeg".into()),
            chrome: std::env::var("CHROME").unwrap_or_else(|_| "google-chrome".into()),
            sizes: read_to_string(root.join("web/pictures/sizes.txt"))?,
        })
    }

    /// How heavy a picture may be. A new one gets as much as others of its kind.
    fn most(&self, file: &str) -> Result<u64, Box<dyn Error>> {
        let of = |file: &str| self.sizes.lines().filter_map(|line| line.split_once(' ')).find(|(_, name)| *name == file)?.0.parse().ok();
        of(file).ok_or_else(|| format!("web/pictures/sizes.txt does not say how heavy {file} may be").into())
    }

    fn bench(&self, take: &Take, size: &str, from: &str, more: &[&str]) -> Done {
        let [light, texture, trail] = take.look;
        let look = ["planet", "--plays", take.sound, "--size", size, "--from", from, "--light", light, "--texture", texture, "--trail", trail];
        run(Command::new(&self.bench).args(look).args(more).env("FFMPEG", &self.ffmpeg).stdout(Stdio::null()))
    }

    /// The planet for a guide: a still picture and a film that has no end, each wide and tall, and the card for sharing.
    fn film(&self, take: &Take) -> Done {
        // The wide one is drawn larger than it is shown, so that its grains stay fine.
        for (tail, size, from, shown) in [("", "1920x1080", take.wide, "1280:720"), ("-tall", "1080x1350", take.tall, "720:900")] {
            let raw = self.desk.join(format!("{}{tail}.mp4", take.name));
            let (begin, end) = (take.from, take.from + LONG + SOFT);
            self.bench(take, size, from, &["--at", &format!("{begin},{end}"), "--film", text(&raw)?])?;
            let film = format!("{}/{}{tail}.mp4", take.to, take.name);
            let made = self.loops(&raw, &film, shown)?;
            self.watch(&made, &film)?;
            self.keep(&made, &film)?;
            // The still picture is the first one of the film, so the film begins without a jump. It is taken from what was
            // drawn, not from what was packed.
            let first = self.desk.join(format!("{}{tail}.png", take.name));
            self.ffmpeg(&["-ss", &SOFT.to_string(), "-i", text(&raw)?, "-frames:v", "1", "-vf", &format!("scale={shown}:flags=lanczos"), text(&first)?])?;
            self.pack(&first, &format!("{}/{}{tail}.webp", take.to, take.name))?;
        }
        Ok(())
    }

    /// What is shown where somebody shares a guide: its planet, its headline and where it is.
    fn card(&self, take: &Take) -> Done {
        let file = format!("public/guide/{}-share.jpg", take.name);
        let words = self.root.join("web/words");
        let mut guides = std::fs::read_dir(&words)?.filter_map(|entry| read_to_string(entry.ok()?.path()).ok()).map(|text| text.replace('\r', ""));
        let key = format!("\nkey: {}\n", take.name);
        let Some(guide) = guides.find(|text| text.contains(&key) && text.contains("\nsharealt: ")) else { return Ok(()) };
        let said = |name: &str| guide.lines().find_map(|line| line.strip_prefix(name)).unwrap_or_default();
        let (head, now) = (said("head: "), said("now: "));
        let still = self.desk.join(format!("{}-card.png", take.name));
        self.bench(take, "1920x1080", take.wide, &["--at", &take.from.to_string(), "--out", text(&self.desk.join(format!("{}-card", take.name)))?])?;
        std::fs::rename(self.desk.join(format!("{}-card-{}.png", take.name, take.from)), &still)?;
        let out = self.desk.join(format!("{}-shared.png", take.name));
        let size = if head.chars().count() < 30 {
            "82"
        } else if head.chars().count() < 40 {
            "74"
        } else {
            "66"
        };
        let picture = text(&still)?.replace('\\', "/");
        let foot = "<b>wavelineapp.com</b> · free, for Windows, Mac, Linux and the browser";
        self.shoot(
            "card.html",
            [1200, 630],
            &[
                ("{wide}", "1200"),
                ("{high}", "630"),
                ("{picture}", &picture),
                ("{words}", head),
                ("{now}", now),
                ("{size}", size),
                ("{foot}", foot),
                ("{top}", "-112"),
                ("{width}", "1150"),
                ("{bottom}", "84"),
            ],
            &out,
        )?;
        self.pack(&out, &file)
    }

    /// Where something is made before it is known to be good, so that what is there already stays until then.
    fn made(&self, file: &str) -> PathBuf {
        self.desk.join(format!("made-{}", file.replace('/', "-")))
    }

    fn keep(&self, made: &Path, file: &str) -> Done {
        let to = self.root.join(file);
        to.parent().map_or(Ok(()), create_dir_all)?;
        copy(made, to)?;
        Ok(())
    }

    /// Lets the end of a film become its beginning, and makes it as good as its weight allows.
    fn loops(&self, raw: &Path, file: &str, shown: &str) -> Result<PathBuf, Box<dyn Error>> {
        let (out, most) = (self.made(file), self.most(file)?);
        let round = format!(
            "[0]fps=30,split[a][b];[a]trim=start={SOFT},setpts=PTS-STARTPTS[a];[b]trim=end={SOFT},setpts=PTS-STARTPTS[b];[a][b]xfade=duration={SOFT}:offset={},trim=end={LONG},scale={shown}:flags=lanczos,format=yuv420p",
            LONG - SOFT
        );
        let log = self.desk.join(file.replace('/', "-"));
        // The box around the pictures weighs a little as well.
        let mut rate = (most as f64 * 8.0 / LONG * 0.985) as u64;
        for _ in 0..4 {
            let rate_text = rate.to_string();
            for pass in ["1", "2"] {
                let to = if pass == "1" {
                    if cfg!(windows) {
                        "NUL"
                    } else {
                        "/dev/null"
                    }
                } else {
                    text(&out)?
                };
                let how = [
                    "-filter_complex",
                    &round,
                    "-an",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "veryslow",
                    "-b:v",
                    &rate_text,
                    "-pass",
                    pass,
                    "-passlogfile",
                    text(&log)?,
                ];
                let kind = if pass == "1" { vec!["-f", "null", to] } else { vec!["-movflags", "+faststart", to] };
                self.ffmpeg(&[&["-i", text(raw)?][..], &how, &kind].concat())?;
            }
            let heavy = metadata(&out)?.len();
            if heavy <= most {
                println!("{file}: {} KB of {}", heavy / 1024, most / 1024);
                return Ok(out);
            }
            rate = (rate as f64 * most as f64 / heavy as f64 * 0.99) as u64;
        }
        Err(format!("{file} does not get lighter than {} KB", most / 1024).into())
    }

    /// Nothing that is shown may flash, whatever was done to it on the way.
    pub fn watch(&self, made: &Path, file: &str) -> Done {
        let raw = self.desk.join(format!("{}-watched.rgb", file.replace('/', "-")));
        // Twice round, so that the place where it begins again is seen as well.
        self.ffmpeg(&["-stream_loop", "1", "-i", text(made)?, "-vf", "fps=60,scale=96:54:flags=area", "-pix_fmt", "rgb24", "-f", "rawvideo", text(&raw)?])?;
        let said = Command::new(&self.bench).args(["planet", "--judge", text(&raw)?]).output()?;
        let said = String::from_utf8_lossy(&said.stdout).trim().to_string();
        remove_file(&raw)?;
        let verdict = said.rsplit("watched.rgb: ").next().unwrap_or_default().to_string();
        if !verdict.starts_with("passes") {
            return Err(format!("{file} flashes: {said}").into());
        }
        println!("{file}: {verdict}");
        Ok(())
    }

    /// A picture as WebP or JPEG, or a film as a WebP that moves, as good as its weight allows.
    pub fn pack(&self, from: &Path, file: &str) -> Done {
        let (out, most) = (self.made(file), self.most(file)?);
        let (web, moves) = (file.ends_with("webp"), from.extension().is_some_and(|ending| ending == "mkv"));
        // From the best to the worst that is still good enough.
        let steps: Vec<String> = if moves {
            // Each try takes the better part of a minute.
            (40..=92).rev().step_by(4).map(|step| step.to_string()).collect()
        } else if web {
            (20..=96).rev().map(|step| step.to_string()).collect()
        } else {
            (2..=24).map(|step| step.to_string()).collect()
        };
        let weigh = |step: &str| -> Result<u64, Box<dyn Error>> {
            let how: &[&str] = if moves {
                &["-c:v", "libwebp_anim", "-loop", "0", "-compression_level", "4", "-quality", step]
            } else if web {
                &["-c:v", "libwebp", "-compression_level", "6", "-preset", "picture", "-quality", step]
            } else {
                &["-c:v", "mjpeg", "-pix_fmt", "yuvj444p", "-q:v", step]
            };
            self.ffmpeg(&[&["-i", text(from)?][..], how, &[text(&out)?]].concat())?;
            Ok(metadata(&out)?.len())
        };
        // Halfway between too heavy and light enough, until the two lie side by side.
        let (mut low, mut high) = (0, steps.len());
        while low < high {
            let middle = (low + high) / 2;
            if weigh(&steps[middle])? <= most {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        let Some(step) = steps.get(low) else { return Err(format!("{file} does not get lighter than {} KB", most / 1024).into()) };
        let heavy = weigh(step)?;
        println!("{file}: {} KB of {}, quality {step}", heavy / 1024, most / 1024);
        self.keep(&out, file)
    }

    pub fn ffmpeg(&self, words: &[&str]) -> Done {
        run(Command::new(&self.ffmpeg).args(["-v", "error", "-y"]).args(words).stdin(Stdio::null()))
    }

    /// What a page of `web/pictures` looks like, with its gaps filled.
    pub fn shoot(&self, page: &str, [wide, high]: [u32; 2], gaps: &[(&str, &str)], out: &Path) -> Done {
        let all = [("{root}", self.root.display().to_string().trim_start_matches(r"\\?\").replace('\\', "/"))];
        let text = read_to_string(self.root.join("web/pictures").join(page))?;
        let text = all.iter().map(|(from, to)| (*from, to.as_str())).chain(gaps.iter().copied()).fold(text, |text, (from, to)| text.replace(from, to));
        let file = out.with_extension("html");
        write(&file, text)?;
        let own = out.with_extension("chrome");
        let address = format!("file:///{}", file.display().to_string().trim_start_matches(r"\\?\").replace('\\', "/"));
        let _ = remove_file(out);
        run(Command::new(&self.chrome)
            .args([
                "--headless=new",
                "--mute-audio",
                "--no-first-run",
                "--hide-scrollbars",
                "--allow-file-access-from-files",
                "--force-device-scale-factor=1",
                // Where the page has no ground of its own, neither has the picture.
                "--default-background-color=00000000",
                "--virtual-time-budget=4000",
            ])
            .args([format!("--user-data-dir={}", own.display()), format!("--window-size={wide},{high}"), format!("--screenshot={}", out.display()), address])
            .stderr(Stdio::null()))?;
        if out.exists() {
            Ok(())
        } else {
            Err(format!("Chrome took no picture of {page}").into())
        }
    }
}

pub fn text(path: &Path) -> Result<&str, Box<dyn Error>> {
    path.to_str().map(|path| path.trim_start_matches(r"\\?\")).ok_or_else(|| format!("{} is written strangely", path.display()).into())
}

pub fn run(command: &mut Command) -> Done {
    let done = command.status().map_err(|error| format!("{}: {error}", command.get_program().display()))?;
    if done.success() {
        Ok(())
    } else {
        Err(format!("{} said {done}", command.get_program().display()).into())
    }
}
