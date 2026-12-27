//! The guides, the blog and the page about what is counted. Their words stand in `web/words`, and everything they share is
//! put around them here: the head, the bar, the planet, the end, the lists, and what is said to search engines.
//!
//! A file says a few things about itself, `name: value`, one to a line, and then come its parts, each under `== its name`.
//! A story has a day. Until that day it is nowhere: no page, no list, no picture. `--day 2026-12-29` builds as if it were
//! that day already.

use crate::named;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::Write;
use std::fs::{copy, create_dir_all, read, read_dir, read_to_string, remove_file, write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const SITE: &str = "https://wavelineapp.com/";
const REPO: &str = "https://github.com/saakedev/waveline";
const FLASHES: &str =
    "Waveline moves fast and can flash. It holds large flashes back, which lowers the risk for people with photosensitive epilepsy but does not remove it.";
/// What stands under the last button, once for each kind of computer.
const FINE: [(&str, &str); 3] = [
    ("windows", "Free, 14 MB, no account. Not signed yet: press More info, then Run anyway."),
    ("mac", "Brand new: it has run on one M1 and on GitHub’s Macs, not yet with a real Spotify. Free, 14 MB, no account, for a Mac with Apple silicon (M1 or newer) and macOS 14.2 or later. The app isn’t signed with Apple yet. After you try to open it, go to System Settings, Privacy &amp; Security, scroll down and press Open Anyway."),
    ("linux", "Brand new: so far it has run on GitHub’s Ubuntu computers. Free, 6 MB, no account. The .deb is for Ubuntu, Debian and what is made from them, on a 64-bit PC. For others there is a <a href=\"{repo}/releases/latest/download/Waveline-linux-x86_64.tar.gz\">.tar.gz</a>."),
];
/// The guides in the order somebody meets them: the services first, then the computer, then the room.
const GUIDES: [&str; 10] = [
    "spotify-visualizer",
    "does-spotify-have-a-visualizer",
    "youtube-music-visualizer",
    "visualize-music-online",
    "music-visualizer-for-pc",
    "music-visualizer-for-mac",
    "windows-media-player-visualizations",
    "music-wallpaper-windows",
    "music-visualizer-for-tv",
    "music-visualizer-for-record-player",
];
/// What a story sends its readers to when there are too few other stories.
const AFTER: [(&str, &str); 3] = [
    ("music-visualizer-for-pc", "Six Windows visualizers compared"),
    ("visualize-music-online", "Play a song in your browser"),
    ("music-visualizer-for-tv", "Put the picture on a TV"),
];

const GET: &str = r#"<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4v10.5M7.5 10.5L12 15l4.5-4.5M5 19.5h14"/></svg>"#;
const PLAY: &str = r#"<svg class="icon solid" viewBox="0 0 24 24" aria-hidden="true"><path d="M7.5 5.2v13.6c0 .8.9 1.3 1.6.9l10.8-6.8c.6-.4.6-1.3 0-1.7L9.1 4.3c-.7-.4-1.6.1-1.6.9z"/></svg>"#;
const SEND: &str = r#"<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5.5h16V16H4zM9 19.5h6M12 13.5v-5M9.5 10.5L12 8l2.5 2.5"/></svg>"#;
const TAB: &str = r#"<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d="M3.5 6h17v12.5h-17zM3.5 10h17M11 6v4"/></svg>"#;

const GITHUB: &str = r#"<svg class="icon solid" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2a10 10 0 0 0-3.16 19.49c.5.09.68-.22.68-.48v-1.7c-2.78.6-3.37-1.34-3.37-1.34-.45-1.16-1.11-1.47-1.11-1.47-.91-.62.07-.61.07-.61 1 .07 1.53 1.03 1.53 1.03.89 1.53 2.34 1.09 2.91.83.09-.65.35-1.09.63-1.34-2.22-.25-4.56-1.11-4.56-4.94 0-1.09.39-1.98 1.03-2.68-.1-.25-.45-1.27.1-2.65 0 0 .84-.27 2.75 1.03a9.6 9.6 0 0 1 5 0c1.91-1.3 2.75-1.03 2.75-1.03.55 1.38.2 2.4.1 2.65.64.7 1.03 1.59 1.03 2.68 0 3.84-2.34 4.69-4.57 4.94.36.31.68.92.68 1.85v2.75c0 .27.18.58.69.48A10 10 0 0 0 12 2z"/></svg>"#;
const STAR: &str = "M186 90 104 148 151 216Q165 236 185 256Q205 276 226 293Q246 311 262 323L259 329Q239 330 213 332Q186 335 159 340Q132 345 110 353L33 381L67 476L144 448Q167 440 191 426Q215 412 237 396Q260 381 275 368L280 372Q275 392 267 418Q260 445 255 473Q250 502 250 527V610H350V527Q350 502 345 473Q340 445 333 418Q326 392 319 372L324 368Q340 381 362 397Q384 412 408 426Q432 440 455 448L533 476L567 381L489 353Q468 345 441 340Q414 335 388 332Q361 330 341 329L338 322Q354 310 374 293Q395 275 415 255Q435 236 448 216L496 148L414 90L365 159Q352 178 340 204Q328 230 318 255Q309 281 303 300H296Q291 281 281 255Q271 230 259 204Q247 178 233 159Z";

struct Page {
    slug: String,
    said: HashMap<String, String>,
    parts: HashMap<String, String>,
}

impl Page {
    fn read(slug: &str, text: &str) -> Self {
        let (head, body) = text.split_once("\n== ").unwrap_or((text, ""));
        let said = head.lines().filter_map(|line| line.split_once(": ")).map(|(name, value)| (name.into(), value.trim().into())).collect();
        let parts = format!("\n{body}")
            .split("\n== ")
            .filter_map(|part| part.trim_start().split_once('\n'))
            .map(|(name, text)| (name.trim().into(), text.trim_end().into()))
            .collect();
        Self { slug: slug.into(), said, parts }
    }

    fn get(&self, name: &str) -> &str {
        self.said.get(name).map_or("", String::as_str)
    }

    fn part(&self, name: &str) -> &str {
        self.parts.get(name).map_or("", String::as_str)
    }

    fn kind(&self) -> &str {
        self.said.get("kind").map_or("guide", String::as_str)
    }

    fn url(&self) -> String {
        format!("{SITE}{}.html", self.slug)
    }

    fn here(&self) -> String {
        format!("./{}.html", self.slug)
    }
}

/// Everything there is to read on one day.
struct Shelf {
    pages: Vec<Page>,
    /// The stories whose day is still to come.
    wait: Vec<String>,
    /// The words around the facts for programs that answer questions.
    facts: String,
}

impl Shelf {
    fn open(from: &Path, day: &str) -> Result<Self, Box<dyn Error>> {
        // Days are compared as text, which only works for days that are written alike.
        if day.len() != 10 || !day.bytes().enumerate().all(|(at, byte)| if matches!(at, 4 | 7) { byte == b'-' } else { byte.is_ascii_digit() }) {
            return Err(format!("{day} is not a day: it is written like 2026-12-29").into());
        }
        let (mut pages, mut wait) = (vec![], vec![]);
        for entry in read_dir(from)? {
            let path = entry?.path();
            let Some(slug) = path.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(".html")) else { continue };
            let page = Page::read(slug, &read_to_string(&path)?.replace('\r', ""));
            for name in ["title", "description", "head", "crumb", "changed"] {
                if page.get(name).is_empty() {
                    return Err(format!("{slug} says nothing about its {name}").into());
                }
            }
            if page.kind() == "story" && page.get("day") > day {
                println!("{slug} waits for {}", page.get("day"));
                wait.push(slug.into());
                continue;
            }
            pages.push(page);
        }
        // The newest story first, and the same order every time.
        pages.sort_by(|a, b| b.get("day").cmp(a.get("day")).then(a.slug.cmp(&b.slug)));
        Ok(Self { pages, wait, facts: read_to_string(from.join("llms.txt"))?.replace('\r', "") })
    }

    fn find(&self, slug: &str) -> Result<&Page, Box<dyn Error>> {
        self.pages.iter().find(|page| page.slug == slug).ok_or_else(|| format!("there are no words for {slug}").into())
    }

    fn guides(&self) -> Result<Vec<&Page>, Box<dyn Error>> {
        GUIDES.iter().map(|slug| self.find(slug)).collect()
    }

    fn stories(&self) -> Vec<&Page> {
        self.pages.iter().filter(|page| page.kind() == "story").collect()
    }

    /// When something about it changed last. A list changes with what is new in it.
    fn changed(&self, page: &Page) -> String {
        let newest = self.stories().first().map_or("", |story| story.get("day"));
        let own = page.get("changed");
        if matches!(page.kind(), "list" | "blog") { own.max(newest) } else { own.max(page.get("day")) }.into()
    }
}

/// Writes them all into the folder of the finished page. `planet` makes the program that draws the planet alone and says
/// where it is; that only happens when there is a page that asks for it, with `{planet}` and `{program}` in its script.
pub fn put(root: &Path, out: &Path, day: Option<&str>, planet: impl FnOnce() -> Result<[String; 2], Box<dyn Error>>) -> Result<(), Box<dyn Error>> {
    let from = root.join("web/words");
    let day = day.map_or_else(today, String::from);
    let mut shelf = Shelf::open(&from, &day)?;
    if shelf.pages.iter().any(|page| page.part("script").contains("{planet}")) {
        let [planet, program] = planet()?;
        shelf
            .pages
            .iter_mut()
            .filter_map(|page| page.parts.get_mut("script"))
            .for_each(|script| *script = script.replace("{planet}", &planet).replace("{program}", &program));
    }
    // In the page itself, so that the first words do not wait for a second answer.
    let style = read_to_string(from.join("read.css"))?.replace('\r', "");
    let script = named(out, "read", "js", &read(from.join("read.js"))?)?;
    // The folder may hold a build of a later day, or an older program.
    let asks = |file: &str| shelf.pages.iter().any(|page| page.part("script").contains(file));
    for entry in read_dir(out.join("assets")).into_iter().flatten() {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("planet-") && (name.ends_with(".js") || name.ends_with(".wasm")) && !asks(&name) {
            remove_file(entry.path())?;
        }
    }
    for slug in &shelf.wait {
        let _ = remove_file(out.join(format!("{slug}.html")));
        for entry in read_dir(from.join(slug)).into_iter().flatten() {
            let _ = remove_file(out.join("guide").join(entry?.file_name()));
        }
    }
    for page in &shelf.pages {
        write(out.join(format!("{}.html", page.slug)), whole(page, &shelf, &style, &script)?)?;
        // What only this one shows lies beside its words, so that nothing of a story is there before its day.
        let own = from.join(&page.slug);
        if own.is_dir() {
            create_dir_all(out.join("guide"))?;
            for entry in read_dir(own)? {
                let entry = entry?;
                copy(entry.path(), out.join("guide").join(entry.file_name()))?;
            }
        }
    }
    write(out.join("sitemap.xml"), addresses(&shelf)?)?;
    write(out.join("llms.txt"), facts(&shelf)?)?;
    println!("{} pages to read, as of {day}", shelf.pages.len());
    Ok(())
}

/// The day it is, in the calendar everybody uses.
fn today() -> String {
    let days = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() / 86400) as i64;
    let z = days + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    format!("{:04}-{month:02}-{day:02}", year + era * 400 + i64::from(month <= 2))
}

/// `2026-12-29` the way it is said.
fn spoken(day: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let mut parts = day.split('-').map(|part| part.parse::<usize>().unwrap_or(1));
    let (year, month, day) = (parts.next().unwrap_or(1), parts.next().unwrap_or(1), parts.next().unwrap_or(1));
    format!("{day} {} {year}", MONTHS[(month - 1) % 12])
}

fn time(day: &str) -> String {
    format!("<time datetime=\"{day}\">{}</time>", spoken(day))
}

/// Text inside HTML, and inside a quoted attribute.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Text as JSON writes it. A script ends at the first `</`, whatever it stands in.
fn json(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace("</", "<\\/"))
}

/// Text inside an address.
fn address(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

fn icon(name: &str) -> &'static str {
    match name {
        "get" => GET,
        "play" => PLAY,
        "send" => SEND,
        "tab" => TAB,
        _ => "",
    }
}

/// `first windows | get | windows | Get the Windows app | Free, 14 MB`: for whom, its picture, where it goes and what it says.
fn button(line: &str, page: &Page) -> Result<String, Box<dyn Error>> {
    let mut words = line.split('|').map(str::trim);
    let mut next = || words.next().ok_or_else(|| format!("{}: this is no button: {line}", page.slug));
    let (class, icon, to, says) = (next()?, icon(next()?), next()?, next()?);
    let small = words.next();
    let sends = if to == "send" { " data-do=\"send\"" } else { "" };
    let download = |file: &str| format!("{REPO}/releases/latest/download/{file}");
    let to = match to {
        "windows" => download("Waveline-Setup.exe"),
        "mac" => download("Waveline.dmg"),
        "linux" => download("Waveline-linux-x86_64.deb"),
        "page" => "./".into(),
        // Where the start page asks for a tab, a file or the microphone.
        "tab" => "./#ground".into(),
        "send" => {
            let about = if page.get("letter").is_empty() { "Waveline, the music visualizer for my computer" } else { page.get("letter") };
            format!("mailto:?subject={}&amp;body={}", address(about), address(&page.url()))
        }
        other => other.into(),
    };
    let mark = if sends.is_empty() { "" } else { " data-send" };
    Ok(match small {
        Some(small) => {
            let class = format!("way {class}").replace("way any", "way");
            format!("<a class=\"{class}\" href=\"{to}\"{sends}>{icon}<span><strong>{says}</strong><small{mark}>{small}</small></span></a>")
        }
        None => format!("<a class=\"{class}\" href=\"{to}\"{sends}>{icon}<span{mark}>{says}</span></a>"),
    })
}

/// The words of a part, with the buttons among them made into buttons.
fn with_buttons(text: &str, page: &Page) -> Result<String, Box<dyn Error>> {
    let (mut out, mut row) = (vec![], vec![]);
    for line in text.lines().chain([""]) {
        if line.contains(" | ") && !line.starts_with('<') {
            row.push(button(line, page)?);
            continue;
        }
        if !row.is_empty() {
            let small = row[0].contains("<small");
            let all = std::mem::take(&mut row).join("\n");
            out.push(if small { all } else { format!("<p class=\"row\">\n{all}\n</p>") });
        }
        out.push(line.to_string());
    }
    Ok(out.join("\n").trim_end().replace("{repo}", REPO))
}

fn whole(page: &Page, shelf: &Shelf, style: &str, script: &str) -> Result<String, Box<dyn Error>> {
    let stories = shelf.stories();
    // The blog wears the newest story.
    let shown = if page.kind() == "blog" { *stories.first().ok_or("there is no story yet")? } else { page };
    let (kind, now) = (page.kind(), if shown.get("now").is_empty() { "#ffb27a" } else { shown.get("now") });
    let mut out = head(page, shown, shelf, &(style.to_string() + page.part("style")))?;
    writeln!(out, "<body data-kind=\"{kind}\" style=\"--now:{now}\">\n{}", bar(page))?;
    let shows = !shown.get("key").is_empty();
    if shows {
        let live = page.part("live");
        out.push_str(if live.is_empty() { planet(shown.get("key"), shown.get("alt")) } else { live.to_string() + "\n" }.as_str());
    }
    let sky = if shows { "<div class=\"sky\"></div>\n" } else { "" };
    let top = match kind {
        "blog" => {
            let (lead, link) = (shown.get("lead"), shown.here());
            format!(
                "<div class=\"under\">\n<div>\n{}\n</div>\n<div class=\"newest\">\n<h2><a href=\"{link}\">{}</a></h2>\n<p class=\"answer\">{}</p>\n{}\n</div>\n</div>\n",
                page.part("top"),
                esc(shown.get("head")),
                esc(lead),
                time(shown.get("day"))
            )
        }
        "story" => format!(
            "<h1>{}</h1>\n<div class=\"under\">\n<div>\n<p class=\"answer\">{}</p>\n{}\n</div>\n</div>\n<p class=\"fine\">{FLASHES}</p>\n",
            esc(page.get("head")),
            esc(page.get("lead")),
            time(page.get("day"))
        ),
        "list" => {
            let story = stories.first().ok_or("there is no story yet")?;
            let blog = format!("<p class=\"lead\">From the <a href=\"./blog.html\">blog</a>: <a href=\"{}\">{}</a></p>", story.here(), esc(story.get("head")));
            under(page.part("top"), &blog, "")
        }
        "plain" => under(page.part("top"), "", ""),
        _ => {
            let ways = with_buttons(page.part("ways"), page)?;
            under(page.part("top"), "", &format!("<div class=\"ways\">\n{ways}\n</div>\n")) + &format!("<p class=\"fine\">{FLASHES}</p>\n")
        }
    };
    writeln!(out, "<main>\n<section class=\"top\">\n{sky}<div class=\"words\">\n{top}</div>\n</section>")?;
    match kind {
        "list" => out.push_str(&planets(&shelf.guides()?)),
        "blog" => out.push_str(&rest(&stories, shelf)?),
        _ => {
            let by = if kind == "guide" {
                format!(
                    "\n<section class=\"by\">\n<p class=\"fine\">Written by Saake, who makes Waveline. Checked on {}.</p>\n</section>",
                    spoken(page.get("checked"))
                )
            } else {
                String::new()
            };
            writeln!(out, "<article class=\"read\">\n{}{by}\n</article>", with_buttons(page.part("read"), page)?)?;
        }
    }
    let end = match kind {
        "guide" => {
            let fine = FINE.iter().fold(String::new(), |mut all, (who, says)| {
                let _ = write!(all, "\n<p class=\"fine {who}\">{says}</p>");
                all
            });
            format!(
                "{sky}<div class=\"words\">\n<div class=\"part\">\n{}{}\n</div>\n{}",
                with_buttons(page.part("end"), page)?,
                fine.replace("{repo}", REPO),
                more(page, shelf)?
            )
        }
        "story" => format!("{sky}<div class=\"words\">\n<div class=\"part\">\n{}\n</div>\n{}", with_buttons(STORY_END, page)?, keep_reading(page, &stories)),
        _ => "<div class=\"words\">\n".into(),
    };
    writeln!(out, "<section class=\"end\">\n{end}{}\n</div>\n</section>\n</main>", foot())?;
    writeln!(out, "<script type=\"module\" src=\"./count.js\"></script>\n<script type=\"module\" src=\"./assets/{script}\"></script>")?;
    if !page.part("script").is_empty() {
        writeln!(out, "{}", page.part("script"))?;
    }
    out.push_str("</body>\n</html>\n");
    Ok(out)
}

const STORY_END: &str = "<h2>Now with your music.</h2>
<p>Waveline is free, and it starts right here in the browser.</p>
big | play | page | Open Waveline
chip | | ./guides.html | Read the guides";

/// The headline over its first lines, and what can be pressed beside them.
fn under(top: &str, after: &str, ways: &str) -> String {
    let (h1, answer) = top.split_once('\n').unwrap_or((top, ""));
    format!("{h1}\n<div class=\"under\">\n<div>\n{answer}\n{after}</div>\n{ways}</div>\n")
}

fn head(page: &Page, shown: &Page, shelf: &Shelf, style: &str) -> Result<String, Box<dyn Error>> {
    let (url, title, about) = (page.url(), esc(page.get("title")), esc(page.get("description")));
    let story = matches!(page.kind(), "story" | "blog");
    let plain = "A planet of coloured grains bursting with a song, and the words: See what you’re hearing.";
    let (share, alt, high) = if story {
        (format!("{SITE}guide/{}.webp", shown.get("key")), shown.get("alt"), 720)
    } else if page.get("sharealt").is_empty() {
        (format!("{SITE}share.jpg"), plain, 630)
    } else {
        (format!("{SITE}guide/{}-share.jpg", page.get("key")), page.get("sharealt"), 630)
    };
    let kind = if matches!(page.kind(), "guide" | "story") { "article" } else { "website" };
    Ok(format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>{title}</title>
<meta name="description" content="{about}">
<link rel="canonical" href="{url}">
<meta property="og:type" content="{kind}">
<meta property="og:site_name" content="Waveline">
<meta property="og:url" content="{url}">
<meta property="og:title" content="{head}">
<meta property="og:description" content="{about}">
<meta property="og:image" content="{share}">
<meta property="og:image:width" content="{wide}">
<meta property="og:image:height" content="{high}">
<meta property="og:image:alt" content="{alt}">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#000000">
<meta name="color-scheme" content="dark">
<link rel="icon" href="./mark.svg" type="image/svg+xml">
<link rel="preload" href="./fonts/MonaSans.ttf" as="font" type="font/ttf" crossorigin>
<style>{style}</style>
<script>{DEVICE}</script>
<script type="application/ld+json">{facts}</script>
</head>
"##,
        head = esc(page.get(if story { "title" } else { "head" })),
        wide = if story { 1280 } else { 1200 },
        alt = esc(alt),
        facts = said(page, shelf)?,
    ))
}

/// What this browser can share and where it runs, said the way the start page says it, before anything is drawn. An iPad
/// calls itself a Mac too, but it has a screen to touch, and no Mac has one. A phone with Android calls itself Linux.
const DEVICE: &str = "(function (p, u, n) { function is(names) { return names.test(u); }
p.toggleAttribute('data-tabs', !!(n.mediaDevices && n.mediaDevices.getDisplayMedia) && is(/Chrom|Edg/) && !is(/Android|iPhone|iPad|Firefox/));
p.toggleAttribute('data-windows', is(/Windows/)); p.toggleAttribute('data-mac', is(/Macintosh/) && !(n.maxTouchPoints > 1));
p.toggleAttribute('data-linux', is(/Linux/) && !is(/Android/)); })(document.documentElement, navigator.userAgent, navigator);";

/// The same facts for search engines.
fn said(page: &Page, shelf: &Shelf) -> Result<String, Box<dyn Error>> {
    let (url, title, about) = (page.url(), json(page.get("title")), json(page.get("description")));
    let blogs = matches!(page.kind(), "story" | "blog");
    let site = if blogs {
        format!(r#"{{"@type":"WebSite","name":"Waveline","url":"{SITE}"}}"#)
    } else {
        format!(r#"{{"@type":"WebSite","@id":"{SITE}#website","name":"Waveline","url":"{SITE}"}}"#)
    };
    let saake = r#"{"@type":"Person","@id":"https://saake.dev/#saake","name":"Saake","url":"https://saake.dev/"}"#;
    let list = |all: Vec<(&str, String)>| {
        let all = all.iter().enumerate();
        let all = all.map(|(i, (name, url))| format!(r#"{{"@type":"ListItem","position":{},"name":{},"url":"{url}"}}"#, i + 1, json(name)));
        format!(r#"{{"@type":"ItemList","itemListElement":[{}]}}"#, all.collect::<Vec<_>>().join(","))
    };
    let plain = |kind: &str| {
        let own = if blogs { "" } else { &format!(r#""@id":"{url}","#) };
        let crumbs = if blogs { "" } else { &format!(r#","breadcrumb":{{"@id":"{url}#crumbs"}}"#) };
        format!(r#"{{"@type":"{kind}",{own}"url":"{url}","name":{title},"description":{about},"inLanguage":"en","isPartOf":{site}{crumbs}"#)
    };
    let changed = shelf.changed(page);
    let first = match page.kind() {
        "list" => {
            let all = shelf.guides()?.iter().map(|guide| (guide.get("short"), guide.url())).collect();
            plain("CollectionPage") + &format!(r#","mainEntity":{}}}"#, list(all))
        }
        "blog" => {
            let all = shelf.stories().iter().map(|story| (story.get("head"), story.url())).collect();
            plain("CollectionPage") + &format!(r#","mainEntity":{}}}"#, list(all))
        }
        "plain" => plain("WebPage") + "}",
        "story" => {
            plain("BlogPosting")
                + &format!(
                    r#","headline":{},"image":{{"@type":"ImageObject","url":"{SITE}guide/{}.webp","width":1280,"height":720}},"datePublished":"{}","dateModified":"{changed}","mainEntityOfPage":"{url}","author":{{"@type":"Organization","name":"Waveline","url":"{SITE}"}}}}"#,
                    json(page.get("head")),
                    page.get("key"),
                    page.get("day")
                )
        }
        _ => {
            let share = if page.get("sharealt").is_empty() { "share.jpg".into() } else { format!("guide/{}-share.jpg", page.get("key")) };
            format!(
                r#"{{"@type":"Article","@id":"{url}#article","mainEntityOfPage":"{url}","url":"{url}","headline":{},"description":{about},"inLanguage":"en","image":{{"@type":"ImageObject","url":"{SITE}{share}","width":1200,"height":630}},"datePublished":"{}","dateModified":"{changed}","author":{saake},"publisher":{saake},"isPartOf":{site},"about":{{"@id":"{SITE}#{}"}}}}"#,
                json(page.get("head")),
                page.get("day"),
                page.get("about")
            )
        }
    };
    let up = match page.kind() {
        "guide" => vec![("Guides", format!("{SITE}guides.html"))],
        "story" => vec![("Blog", format!("{SITE}blog.html"))],
        _ => vec![],
    };
    let way = [("Waveline", SITE.to_string())].into_iter().chain(up).chain([(page.get("crumb"), url.clone())]).enumerate();
    let way = way.map(|(i, (name, to))| format!(r#"{{"@type":"ListItem","position":{},"name":{},"item":"{to}"}}"#, i + 1, json(name)));
    let own = if blogs { String::new() } else { format!(r#""@id":"{url}#crumbs","#) };
    let crumbs = format!(r#"{{"@type":"BreadcrumbList",{own}"itemListElement":[{}]}}"#, way.collect::<Vec<_>>().join(","));
    Ok(format!(r#"{{"@context":"https://schema.org","@graph":[{first},{crumbs}]}}"#))
}

fn bar(page: &Page) -> String {
    let link = |kinds: [&str; 2], to: &str, name: &str| {
        let on = if page.kind() == kinds[0] {
            " aria-current=\"page\""
        } else if page.kind() == kinds[1] {
            " aria-current=\"true\""
        } else {
            ""
        };
        format!("<a href=\"./{to}.html\"{on}>{name}</a>")
    };
    let get = [("windows", "Windows", "Waveline-Setup.exe"), ("mac", "Mac", "Waveline.dmg"), ("linux", "Linux", "Waveline-linux-x86_64.deb")];
    let get = get.map(|(who, name, file)| {
        format!("<a class=\"chip get {who}\" href=\"{REPO}/releases/latest/download/{file}\">Download<span class=\"wide\">&nbsp;for {name}</span></a>")
    });
    format!(
        r#"<header class="bar">
<a class="name" href="./"><img src="./mark.svg" alt="" width="44" height="44">Waveline</a>
<nav aria-label="Something to read">{}{}</nav>
<div class="chips">
<a class="chip star" href="{REPO}" aria-label="Star Waveline on GitHub">{GITHUB}<span>Star<span class="wide"> on GitHub</span></span></a>
{}
</div>
</header>"#,
        link(["list", "guide"], "guides", "Guides"),
        link(["blog", "story"], "blog", "Blog"),
        get.join("\n")
    )
}

/// The planet in the light of this page: a still picture at once, and the film over it as soon as it is there.
fn planet(key: &str, alt: &str) -> String {
    // On a screen this narrow the taller film shows more of it.
    let tall = "media=\"(max-aspect-ratio: 3/5)\"";
    format!(
        r#"<div class="planet">
<picture><source {tall} srcset="./guide/{key}-tall.webp" width="720" height="900"><img src="./guide/{key}.webp" width="1280" height="720" alt="{}" fetchpriority="high"></picture>
<video muted loop playsinline preload="none" aria-hidden="true" tabindex="-1" disablepictureinpicture disableremoteplayback><source {tall} src="./guide/{key}-tall.mp4" type="video/mp4"><source src="./guide/{key}.mp4" type="video/mp4"></video>
</div>
"#,
        esc(alt)
    )
}

/// All guides, each with the planet it wears.
fn planets(guides: &[&Page]) -> String {
    let rows = guides.iter().enumerate().fold(String::new(), |mut rows, (i, guide)| {
        let late = if i > 1 { " loading=\"lazy\"" } else { "" };
        let _ = write!(
            rows,
            "\n<li style=\"--now:{}\"><a href=\"{}\"><img src=\"./guide/{}.webp\" width=\"1280\" height=\"720\" alt=\"\"{late}><strong>{}</strong><span>{}</span></a></li>",
            guide.get("now"),
            guide.here(),
            guide.get("key"),
            esc(guide.get("short")),
            esc(guide.get("blurb"))
        );
        rows
    });
    format!("<ul class=\"guides\" aria-label=\"All guides\">{rows}\n</ul>\n")
}

/// The other stories, and guides beside them while there are few.
fn rest(stories: &[&Page], shelf: &Shelf) -> Result<String, Box<dyn Error>> {
    let card = |page: &Page, name: &str, says: &str, day: &str| {
        let day = if day.is_empty() { String::new() } else { format!("\n{}", time(day)) };
        format!("<a href=\"{}\" style=\"--now:{}\"><img src=\"./guide/{}.webp\" width=\"1280\" height=\"720\" loading=\"lazy\" alt=\"\"><h3>{}</h3>\n<p>{}</p>{day}</a>", page.here(), page.get("now"), page.get("key"), esc(name), esc(says))
    };
    let mut out = String::new();
    if stories.len() > 1 {
        let all: Vec<String> = stories[1..].iter().map(|story| card(story, story.get("head"), story.get("lead"), story.get("day"))).collect();
        write!(out, "<section class=\"stories\">\n<h2>Earlier</h2>\n{}\n</section>\n", all.join("\n"))?;
    }
    if stories.len() < 5 {
        let some = [GUIDES[0], GUIDES[8]]
            .iter()
            .map(|slug| self::Shelf::find(shelf, slug).map(|guide| card(guide, guide.get("short"), guide.get("blurb"), "")))
            .collect::<Result<Vec<_>, _>>()?;
        write!(out, "<section class=\"stories\">\n<h2>From the guides</h2>\n{}\n</section>\n", some.join("\n"))?;
    }
    Ok(out)
}

fn more(page: &Page, shelf: &Shelf) -> Result<String, Box<dyn Error>> {
    let rows = shelf.guides()?.iter().fold(String::new(), |mut rows, guide| {
        let on = if guide.slug == page.slug { " aria-current=\"page\"" } else { "" };
        let _ = write!(rows, "\n<li><a href=\"{}\"{on}>{}</a></li>", guide.here(), esc(guide.get("short")));
        rows
    });
    Ok(format!("<nav class=\"more\" aria-labelledby=\"more\">\n<h2 id=\"more\">More guides</h2>\n<ul>{rows}\n</ul>\n</nav>\n"))
}

fn keep_reading(page: &Page, stories: &[&Page]) -> String {
    let others = stories.iter().filter(|story| story.slug != page.slug).map(|story| (story.here(), esc(story.get("head")))).take(2);
    let after = AFTER.iter().map(|(slug, name)| (format!("./{slug}.html"), (*name).to_string()));
    let rows = others.chain(after).take(3).fold(String::new(), |mut rows, (to, name)| {
        let _ = write!(rows, "\n<li><a href=\"{to}\">{name}</a></li>");
        rows
    });
    format!("<nav class=\"more large\" aria-labelledby=\"more\">\n<h2 id=\"more\">Keep reading</h2>\n<ul>{rows}\n</ul>\n</nav>\n")
}

fn foot() -> String {
    format!(
        r##"<footer>
<a class="saake-credit" href="https://saake.dev/" target="_blank" rel="noopener">Made with care by <strong>Saake</strong><svg aria-hidden="true" focusable="false" viewBox="0 0 600 600" fill="currentColor"><path transform="translate(0 650) scale(1 -1)" d="{STAR}"/></svg></a>
<p>I build websites, business apps and things like this one. <a href="https://saake.dev/" target="_blank" rel="noopener">See the rest at saake.dev</a></p>
<ul>
<li><a href="./guides.html">All guides</a></li>
<li><a href="./blog.html">The blog</a></li>
<li><a href="{REPO}">GitHub</a></li>
<li><a href="{REPO}/issues/new/choose">Report a problem</a></li>
<li><a href="./privacy.html">What this site counts</a></li>
<li><a href="#">Back to the top</a></li>
</ul>
</footer>"##
    )
}

/// Every page, with the day it changed last. The start page changes with every release.
fn addresses(shelf: &Shelf) -> Result<String, Box<dyn Error>> {
    let mut rows = vec![];
    for page in [shelf.find("guides")?].into_iter().chain(shelf.guides()?).chain([shelf.find("privacy")?, shelf.find("blog")?]).chain(shelf.stories()) {
        rows.push((page.url(), shelf.changed(page)));
    }
    let newest = rows.iter().map(|(_, day)| day.clone()).max().unwrap_or_default();
    rows.insert(0, (SITE.into(), newest));
    let rows: String = rows.iter().map(|(url, day)| format!("  <url><loc>{url}</loc><lastmod>{day}</lastmod></url>\n")).collect();
    Ok(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{rows}</urlset>\n"))
}

/// Plain facts for programs that answer questions.
fn facts(shelf: &Shelf) -> Result<String, Box<dyn Error>> {
    let fact = |guide: &Page| guide.said.get("fact").map_or_else(|| guide.get("blurb").to_string(), String::clone);
    let guides: String = shelf.guides()?.iter().map(|guide| format!("- [{}]({}): {}\n", guide.get("short"), guide.url(), fact(guide))).collect();
    let stories: String = shelf.stories().iter().map(|story| format!("- [{}]({})\n", story.get("head"), story.url())).collect();
    let blog = format!("- [The Waveline blog]({SITE}blog.html)\n{stories}");
    Ok(shelf.facts.replace("{guides}", &format!("{guides}- [All guides]({SITE}guides.html)\n")).replace("{blog}", &blog))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that is in a folder, names and words, except for pictures.
    fn all(folder: &Path) -> String {
        let mut said = String::new();
        for entry in read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            said += &format!("{}\n", path.display());
            said += &if path.is_dir() { all(&path) } else { read_to_string(&path).unwrap_or_default() };
        }
        said
    }

    #[test]
    fn a_story_is_nowhere_before_its_day() {
        let desk = std::env::temp_dir().join(format!("waveline-words-{}", std::process::id()));
        let (root, out) = (desk.join("root"), desk.join("out"));
        let words = root.join("web/words");
        crate::carry(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../words"), &words).unwrap();
        create_dir_all(out.join("assets")).unwrap();
        // A program that only a later story needs is not made either.
        let none = || -> Result<[String; 2], Box<dyn Error>> { Err("nothing asks for the planet yet".into()) };
        let story = read_to_string(words.join("best-free-music-visualizers.html")).unwrap().replace('\r', "");
        let (head, body) = story.split_once("\n== ").unwrap();
        let head: Vec<String> = head
            .lines()
            .map(|line| match line.split_once(": ") {
                Some(("day", _)) => "day: 2031-02-03".into(),
                Some((name @ ("title" | "head" | "crumb" | "description" | "lead"), _)) => format!("{name}: Quokkas"),
                _ => line.into(),
            })
            .collect();
        write(words.join("quokka.html"), format!("{}\n== {body}\n== script\n<script type=\"module\" src=\"{{planet}}\"></script>\n", head.join("\n"))).unwrap();
        // Only the new one may ask for the planet, or an older one would have it made on every day.
        for entry in read_dir(&words).unwrap() {
            let path = entry.unwrap().path();
            if !path.ends_with("quokka.html") && read_to_string(&path).is_ok_and(|text| text.contains("{planet}")) {
                remove_file(path).unwrap();
            }
        }
        create_dir_all(words.join("quokka")).unwrap();
        write(words.join("quokka/quokka.webp"), "a picture").unwrap();

        put(&root, &out, Some("2031-02-02"), none).unwrap();
        assert!(!all(&out).to_lowercase().contains("quokka"));
        let made = || {
            write(out.join("assets/planet-quokka.js"), "a program")?;
            Ok(["./assets/planet-quokka.js".into(), "./assets/planet-quokka.wasm".into()])
        };
        put(&root, &out, Some("2031-02-03"), made).unwrap();
        for file in ["quokka.html", "blog.html", "sitemap.xml", "llms.txt"] {
            assert!(read_to_string(out.join(file)).unwrap().to_lowercase().contains("quokka"), "{file}");
        }
        assert!(out.join("guide/quokka.webp").exists());
        assert!(read_to_string(out.join("quokka.html")).unwrap().contains("./assets/planet-quokka.js") && out.join("assets/planet-quokka.js").exists());
        // Built once more into the same folder, for a day before, it is gone again.
        put(&root, &out, Some("2031-02-02"), none).unwrap();
        assert!(!all(&out).to_lowercase().contains("quokka"));
        assert!(put(&root, &out, Some("3.2.2031"), none).is_err());
        std::fs::remove_dir_all(desk).unwrap();
    }

    #[test]
    fn a_day_is_said_the_way_people_say_it() {
        assert_eq!(spoken("2026-12-29"), "29 December 2026");
        assert_eq!(today().len(), 10);
    }
}
