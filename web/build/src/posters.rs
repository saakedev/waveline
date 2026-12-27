//! The pictures that are more than a planet: the windows in the guides, the page itself, and what stands on the README and
//! where somebody shares a link.

use crate::pictures::{run, text, Done, Studio};
use crate::serve;
use std::error::Error;
use std::fs::{create_dir_all, read, remove_dir_all, write};
use std::process::{Command, Stdio};

/// A window of a guide: the file, the controls that lie over the planet, what is shown of it, and a narrow one or not.
/// The controls are called as in `app/src/native/faces.rs`.
pub struct Pane(pub &'static str, &'static str, &'static str, bool);

pub const PANES: [Pane; 14] = [
    Pane("spotify-start", "start", "scale=1440:900:flags=lanczos", false),
    Pane("spotify-start-phone", "start", "crop=1000:560:0:836", true),
    Pane("does-spotify-list", "list", "crop=1060:662:1310:140", false),
    Pane("pc-scenes", "scenes", "scale=1600:1000:flags=lanczos", false),
    Pane("pc-scenes-phone", "scenes", "scale=1000:1400:flags=lanczos", true),
    Pane("wmp-skins", "skins", "scale=1600:1000:flags=lanczos", false),
    Pane("wmp-skins-phone", "skins", "scale=1000:1400:flags=lanczos", true),
    Pane("record-inputs", "inputs", "crop=1060:960:1310:140", false),
    Pane("tv-window", "window", "scale=1600:1000:flags=lanczos", false),
    Pane("tv-window-phone", "window", "scale=1000:1400:flags=lanczos", true),
    Pane("tv-warning", "warning", "scale=1600:1000:flags=lanczos", false),
    Pane("tv-warning-phone", "warning", "scale=1000:1400:flags=lanczos", true),
    Pane("wallpaper-switch", "switch", "scale=1600:1000:flags=lanczos", false),
    Pane("wallpaper-switch-phone", "switch", "scale=1000:1400:flags=lanczos", true),
];

/// A part of the page itself: the file, the window it is open in, and whether the question about a tab is up.
pub struct Part(pub &'static str, [u32; 2], bool);

pub const PARTS: [Part; 4] = [
    Part("online-start", [1280, 800], false),
    Part("online-start-phone", [500, 700], false),
    Part("youtube-tab", [1280, 800], true),
    Part("youtube-tab-phone", [500, 700], true),
];

/// A way to get it: what it is called, its light, what is done and what is said beside that.
pub struct Way(pub &'static str, &'static str, &'static str, &'static str, &'static str);

pub const WAYS: [Way; 4] = [
    Way("windows", "deep", "Windows", "Download", "Windows 11"),
    Way("mac", "heat", "Mac", "Download", "Apple silicon"),
    Way("linux", "gold", "Linux", "Download", "Brand new"),
    Way("browser", "venom", "Browser", "Open it", "Nothing to install"),
];

/// The lights and textures side by side in the film on the README, from the left.
const BANDS: [[&str; 2]; 7] =
    [["infra", "clean"], ["venom", "clean"], ["deep", "thread"], ["aurora", "clean"], ["gold", "wall"], ["heat", "clean"], ["turns", "clean"]];
/// How far the edges between them lean over: so much to the side for one down.
const LEAN: f64 = 0.17;

/// The moment of a song the still pictures are taken at.
const MOMENT: &str = "14.6";

impl Studio {
    /// Draws the controls the guides show, once for all of them.
    pub fn faces(&self) -> Done {
        // Nobody's own choices, and no window.
        let nobody = self.desk.join("nobody");
        let _ = remove_dir_all(&nobody);
        create_dir_all(&nobody)?;
        for (folder, wide, high) in [("wide", "1200", "750"), ("tall", "500", "700")] {
            let to = self.desk.join("faces").join(folder);
            run(Command::new(env!("CARGO"))
                .current_dir(&self.root)
                .env("WAVELINE_TEST_PROFILE", &nobody)
                .args(["run", "--release", "-p", "waveline", "--features", "rehearsal", "--example", "faces", "--", text(&to)?, "guides", wide, high])
                .stdout(Stdio::null()))?;
        }
        Ok(())
    }

    pub fn pane(&self, Pane(name, face, shown, tall): &Pane) -> Done {
        let behind = self.desk.join(name);
        // Where nothing plays yet it moves to what the start moves to, and otherwise to the second the window says.
        let (how, at): (&[&str], _) = if *face == "start" { (&["--greeting"], "4") } else { (&["--plays", "After Hours"], "73") };
        self.planet(&[&["--wear", "bare", "--size", if *tall { "1000x1400" } else { "2400x1500" }, "--at", at, "--out", text(&behind)?], how].concat())?;
        let over = self.desk.join("faces").join(if *tall { "tall" } else { "wide" }).join(face).with_extension("png");
        let whole = self.desk.join(format!("{name}-whole.png"));
        let how = format!("[0][1]overlay=format=rgb,{shown}");
        self.ffmpeg(&["-i", &format!("{}-{at}.png", text(&behind)?), "-i", text(&over)?, "-filter_complex", &how, "-frames:v", "1", text(&whole)?])?;
        self.pack(&whole, &format!("public/guide/{name}.webp"))
    }

    /// The planet with nothing over it, as large as a screen.
    pub fn desktop(&self) -> Done {
        let out = self.desk.join("desktop");
        self.planet(&["--plays", "After Hours", "--at", "56", "--size", "2400x1350", "--out", text(&out)?])?;
        let small = self.desk.join("desktop.png");
        self.ffmpeg(&["-i", &format!("{}-56.png", text(&out)?), "-vf", "scale=1280:720:flags=lanczos", text(&small)?])?;
        self.pack(&small, "public/guide/wallpaper-desk.webp")
    }

    /// Puts the page together, so that it can be looked at.
    pub fn page(&self) -> Done {
        run(Command::new(std::env::current_exe()?).current_dir(&self.root).arg(self.desk.join("page")).stdout(Stdio::null()))
    }

    pub fn part(&self, Part(name, [wide, high], asks): &Part) -> Done {
        let script = format!(
            "document.querySelector('#ground').scrollIntoView({{ behavior: 'instant' }}); {}",
            if *asks { "document.querySelector('#ground [data-do=tab]').click();" } else { "" }
        );
        let out = self.desk.join(name).with_extension("png");
        serve::picture(&self.desk.join("page"), &script, [*wide, *high], &out)?;
        let small = self.desk.join(format!("{name}-small.png"));
        // On a phone only what is about the music, so that it can be read.
        let shown = match (wide > high, asks) {
            (true, _) => "scale=1600:1000:flags=lanczos",
            (false, false) => "crop=1000:470:0:900",
            (false, true) => "scale=1000:1400:flags=lanczos",
        };
        self.ffmpeg(&["-i", text(&out)?, "-vf", shown, text(&small)?])?;
        self.pack(&small, &format!("public/guide/{name}.webp"))
    }

    /// What is shown where somebody shares the page, and where somebody shares the repository.
    pub fn share(&self, file: &str, [wide, high]: [u32; 2]) -> Done {
        let name = file.replace('/', "-");
        let still = self.still(&name, &["--wear", "bare", "--size", "1920x1080", "--from", "0,.09,-.86"])?;
        let out = self.desk.join(format!("{name}-shared.png"));
        let (w, h, across) = (wide.to_string(), high.to_string(), (wide - 50).to_string());
        self.shoot(
            "card.html",
            [wide, high],
            &[
                ("{wide}", &w),
                ("{high}", &h),
                ("{picture}", &still),
                ("{words}", "See what you’re hearing."),
                ("{now}", "#ffb35c"),
                ("{size}", "88"),
                ("{foot}", "<b>wavelineapp.com</b> · free, for Windows, Mac, Linux and the browser"),
                ("{top}", "-112"),
                ("{width}", &across),
                ("{bottom}", "84"),
            ],
            &out,
        )?;
        self.pack(&out, file)
    }

    pub fn way(&self, Way(icon, light, name, does, fine): &Way) -> Done {
        let still = self.still(&format!("way-{icon}"), &["--light", light, "--size", "1200x900", "--from", "0,.05,-1.05"])?;
        for (tail, page, size) in [("", "get.html", [800, 430]), ("-phone", "get-phone.html", [360, 360])] {
            let out = self.desk.join(format!("get-{icon}{tail}.png"));
            self.shoot(page, size, &[("{picture}", &still), ("{icon}", icon), ("{name}", name), ("{does}", does), ("{fine}", fine)], &out)?;
            self.pack(&out, &format!("docs/images/get-{icon}{tail}.webp"))?;
        }
        Ok(())
    }

    /// One moment in every skin.
    pub fn skins(&self) -> Done {
        let names = Command::new(&self.bench).args(["--names", "skins"]).output()?;
        let names = String::from_utf8(names.stdout)?;
        let mut cells = String::new();
        for name in names.split_whitespace() {
            let still = self.still(&format!("skin-{name}"), &["--wear", name, "--size", "480x480", "--from", "0,.05,-.95"])?;
            cells += &format!(r#"<img src="file:///{still}">"#);
        }
        for (file, across, cell) in [("skins", 8, 207), ("skins-phone", 4, 195)] {
            let out = self.desk.join(file).with_extension("png");
            let (wide, high) = (across * cell, 32 / across * cell);
            let (w, h, a, c) = (wide.to_string(), high.to_string(), across.to_string(), cell.to_string());
            self.shoot("skins.html", [wide, high], &[("{wide}", &w), ("{high}", &h), ("{across}", &a), ("{cell}", &c), ("{cells}", &cells)], &out)?;
            self.pack(&out, &format!("docs/images/{file}.webp"))?;
        }
        Ok(())
    }

    /// The film on the README: one planet in several skins side by side. The slow one is for whoever asked for less motion.
    /// Flashes are counted just before it is packed, because ffmpeg can't read a WebP that moves.
    pub fn hero(&self, phone: bool) -> Done {
        let (file, slow, [wide, high], from, rate) = if phone {
            ("hero-phone", "hero-phone-slow", [560u32, 690u32], "0,.1,-1.35", 12.0)
        } else {
            ("hero-bands", "hero-slow", [1040, 614], ".13,.22,-.76", 15.0)
        };
        let words = self.desk.join(format!("{file}-words.png"));
        let (w, h) = (wide.to_string(), high.to_string());
        let gaps: [(&str, &str); 7] = if phone {
            [("{left}", "28"), ("{mark}", "66"), ("{small}", "37"), ("{shade}", "250"), ("{bottom}", "44"), ("{size}", "113"), ("{wide}", &w)]
        } else {
            [("{left}", "36"), ("{mark}", "58"), ("{small}", "37"), ("{shade}", "230"), ("{bottom}", "38"), ("{size}", "214"), ("{wide}", &w)]
        };
        self.shoot("hero.html", [wide, high], &[&gaps[..], &[("{high}", h.as_str())]].concat(), &words)?;

        // Whole pictures at 12 and at 15 a second, or the end waits for one that never comes.
        let (long, soft) = (23.0 / 3.0, 2.0 / 3.0);
        let begin = 13.0;
        let size = format!("{}x{}", wide * 3 / 2 / 2 * 2, high * 3 / 2 / 2 * 2);
        let films: Vec<String> = BANDS
            .iter()
            .map(|[light, texture]| {
                let film = text(&self.desk.join(format!("{file}-{light}.mp4")))?.to_string();
                self.planet(&[
                    "--plays",
                    "house",
                    "--light",
                    light,
                    "--texture",
                    texture,
                    "--size",
                    &size,
                    "--from",
                    from,
                    "--at",
                    &format!("{begin},{}", begin + long + soft + 0.2),
                    "--film",
                    &film,
                ])?;
                Ok(film)
            })
            .collect::<Result<_, Box<dyn Error>>>()?;

        // Each skin is laid over the one to its left, from its own edge on.
        let whole = self.desk.join(format!("{file}.mkv"));
        // The bands share the middle of the picture, and the first and the last go on to its edges.
        let (first, last) = if phone { (0.2, 0.8) } else { (0.38, 0.76) };
        let mut how: Vec<String> = (0..films.len()).map(|i| format!("[{i}]fps={rate},scale={wide}:{high}:flags=lanczos,format=gbrp[f{i}]")).collect();
        let mut under = "f0".to_string();
        // As many pictures as the films have, or it would never end.
        let many = ((long + soft) * rate) as u32 + 1;
        for i in 1..films.len() {
            let edge = (first + (last - first) * (i - 1) as f64 / (films.len() - 2) as f64) * f64::from(wide) + f64::from(high) * LEAN / 2.0;
            how.push(format!(
                "color=black:s={wide}x{high}:r={rate},format=gray,trim=end_frame=1,geq=lum='255*clip(X+Y*{LEAN}-{edge:.1}+0.5,0,1)',loop={many}:1[m{i}]"
            ));
            how.push(format!("[m{i}]format=gbrp[n{i}]"));
            how.push(format!("[{under}][f{i}][n{i}]maskedmerge[u{i}]"));
            under = format!("u{i}");
        }
        how.push(format!(
            "[{under}]trim=end={},setpts=PTS-STARTPTS,split[a][b];[a]trim=start={soft},setpts=PTS-STARTPTS[a1];[b]trim=end={soft},setpts=PTS-STARTPTS[b1];[a1][b1]xfade=duration={soft}:offset={},trim=end={long}[o]",
            long + soft,
            long - soft
        ));
        how.push(format!("[o][{}]overlay=format=gbrp,format=gbrp[out]", films.len()));
        let mut all: Vec<&str> = films.iter().flat_map(|film| ["-i", film.as_str()]).collect();
        let how = how.join(";");
        all.extend(["-i", text(&words)?, "-filter_complex", &how, "-map", "[out]", "-c:v", "ffv1", text(&whole)?]);
        self.ffmpeg(&all)?;
        // The slow one has the same pictures and gives them more time.
        let slower = if phone { 2.0 } else { 1.4 };
        let [quick, slow] = [file, slow].map(|name| format!("docs/images/{name}.webp"));
        self.watch(&whole, &quick)?;
        self.pack(&whole, &quick)?;
        let timed = self.desk.join(format!("{file}-slow.mkv"));
        self.ffmpeg(&["-i", text(&whole)?, "-vf", &format!("setpts={slower}*PTS"), "-r", &(rate / slower).to_string(), "-c:v", "ffv1", text(&timed)?])?;
        self.watch(&timed, &slow)?;
        write(self.root.join(slow), slowed(&read(self.root.join(quick))?, slower)?)?;
        Ok(())
    }

    fn planet(&self, how: &[&str]) -> Done {
        run(Command::new(&self.bench).arg("planet").args(how).env("FFMPEG", &self.ffmpeg).stdout(Stdio::null()))
    }

    /// The planet at one moment. Says where the picture lies, the way a page writes it.
    fn still(&self, name: &str, how: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = self.desk.join(name);
        self.planet(&[&["--plays", "house", "--at", MOMENT, "--out", text(&out)?], how].concat())?;
        Ok(format!("{}-{MOMENT}.png", text(&out)?).replace('\\', "/"))
    }
}

/// A WebP that moves, with more time for each of its pictures. It is a row of boxes with a name and a length, and a box
/// called ANMF says how many thousandths of a second it stays, 12 bytes in.
fn slowed(film: &[u8], by: f64) -> Result<Vec<u8>, Box<dyn Error>> {
    let (mut film, mut at, mut many) = (film.to_vec(), 12, 0);
    while let Some(head) = film.get(at..at + 8) {
        let long = u32::from_le_bytes(head[4..].try_into()?) as usize;
        if head.starts_with(b"ANMF") {
            let time = film.get_mut(at + 20..at + 23).ok_or("the film breaks off")?;
            let stays = f64::from(u32::from_le_bytes([time[0], time[1], time[2], 0])) * by;
            time.copy_from_slice(&(stays.round() as u32).to_le_bytes()[..3]);
            many += 1;
        }
        at += 8 + long + long % 2;
    }
    if many > 1 {
        Ok(film)
    } else {
        Err("this does not move".into())
    }
}

#[cfg(test)]
mod tests {
    use super::slowed;

    #[test]
    fn a_slow_film_has_the_same_pictures_for_longer() {
        let film = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/images/hero-phone.webp")).unwrap();
        let slow = slowed(&film, 2.0).unwrap();
        let changed = film.iter().zip(&slow).filter(|(a, b)| a != b).count();
        assert!(film.len() == slow.len() && (1..400).contains(&changed), "{changed} bytes changed");
        assert!(slowed(&film[..200], 2.0).is_err());
    }
}
