//! Shows the finished page on this computer, and to nobody else.

use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Condvar, Mutex};
use std::thread::spawn;
use std::time::Duration;

pub fn serve(folder: &Path) -> Result<(), Box<dyn Error>> {
    let door = TcpListener::bind(("127.0.0.1", 5188))?;
    println!("http://localhost:5188");
    stand(&door, folder, "");
    Ok(())
}

/// A browser that draws on the processor is left a picture of the planet until somebody asks for more, and the browser
/// that checks is one of those. So its copy of the page asks, by trying on a skin, and says `lit` once the stage is seen.
/// Until then a picture called `wait` is on its way, which keeps the browser from being done with the page. The page
/// itself is the same.
const ASKS: &str = r#"<script type="module">
document.querySelector('[data-do^=wear]').click();
const look = setInterval(() => document.documentElement.hasAttribute('data-lit') && (clearInterval(look), fetch('lit')), 100);
</script><img src="wait" alt="" hidden>"#;

/// Whether the page that is checked has said `lit`, and how long it is given to.
static LIT: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
const PATIENCE: Duration = Duration::from_secs(90);

/// Opens the page in Chrome, where nobody sees or hears it, and looks whether a picture was drawn.
pub fn check(folder: &Path) -> Result<(), Box<dyn Error>> {
    let door = TcpListener::bind(("127.0.0.1", 0))?;
    let address = format!("http://{}/", door.local_addr()?);
    let folder = folder.to_path_buf();
    spawn(move || stand(&door, &folder, ASKS));
    let chrome = std::env::var("CHROME").unwrap_or_else(|_| "google-chrome".into());
    let own = std::env::temp_dir().join(format!("waveline-check-{}", std::process::id()));
    let said = Command::new(chrome)
        .args(["--headless=new", "--mute-audio", "--no-first-run", "--no-sandbox", "--enable-unsafe-swiftshader", "--timeout=120000"])
        .args([format!("--user-data-dir={}", own.display()), "--dump-dom".into(), address])
        .output();
    let _ = std::fs::remove_dir_all(own);
    let said = said?;
    let page = String::from_utf8_lossy(&said.stdout);
    // The stylesheet has the word in it as well. What counts is the mark on the page itself.
    if !page.contains("data-lit=\"\"") {
        return Err(format!("the page drew nothing\n{}", String::from_utf8_lossy(&said.stderr)).into());
    }
    println!("the page draws");
    Ok(())
}

/// Takes a picture of the page once it draws and `script` has had a few seconds to settle, in a window of so many points.
pub fn picture(folder: &Path, script: &str, [wide, high]: [u32; 2], out: &Path) -> Result<(), Box<dyn Error>> {
    let more = format!(
        r#"<script type="module">
const look = setInterval(() => {{
  if (!document.documentElement.hasAttribute('data-lit')) return;
  clearInterval(look);
  {script}
  setTimeout(() => fetch('lit'), 5000);
}}, 100);
</script><img src="wait" alt="" hidden>"#
    );
    *LIT.0.lock().map_err(|error| error.to_string())? = false;
    let door = TcpListener::bind(("127.0.0.1", 0))?;
    let address = format!("http://{}/", door.local_addr()?);
    let folder = folder.to_path_buf();
    spawn(move || stand(&door, &folder, &more));
    let chrome = std::env::var("CHROME").unwrap_or_else(|_| "google-chrome".into());
    let own = std::env::temp_dir().join(format!("waveline-picture-{}", std::process::id()));
    let _ = std::fs::remove_file(out);
    Command::new(chrome)
        .args(["--headless=new", "--mute-audio", "--no-first-run", "--hide-scrollbars", "--force-device-scale-factor=2", "--timeout=120000"])
        .args([format!("--user-data-dir={}", own.display()), format!("--window-size={wide},{high}"), format!("--screenshot={}", out.display()), address])
        .output()?;
    let _ = std::fs::remove_dir_all(own);
    if out.exists() && LIT.0.lock().is_ok_and(|lit| *lit) {
        Ok(())
    } else {
        Err("the page drew nothing to take a picture of".into())
    }
}

/// `more` goes at the end of the page itself.
fn stand(door: &TcpListener, folder: &Path, more: &str) {
    for guest in door.incoming().flatten() {
        let (folder, more) = (folder.to_path_buf(), more.to_string());
        spawn(move || {
            // Whoever hangs up in the middle has gone somewhere else.
            let _ = answer(&guest, &folder, &more);
        });
    }
}

fn answer(mut guest: &TcpStream, folder: &Path, more: &str) -> std::io::Result<()> {
    let mut lines = BufReader::new(guest).lines();
    let first = lines.next().unwrap_or_else(|| Ok(String::new()))?;
    while lines.next().transpose()?.is_some_and(|line| !line.is_empty()) {}
    let asked = first.split(' ').nth(1).unwrap_or("/");
    let asked = Path::new(asked.split('?').next().unwrap_or_default().trim_start_matches('/'));
    if !more.is_empty() {
        match asked.to_str() {
            Some("lit") => {
                if let Ok(mut lit) = LIT.0.lock() {
                    *lit = true;
                }
                LIT.1.notify_all();
            }
            // Answered once the stage is seen, or when the page has had its time.
            Some("wait") => {
                if let Ok(lit) = LIT.0.lock() {
                    drop(LIT.1.wait_timeout_while(lit, PATIENCE, |lit| !*lit));
                }
            }
            _ => {}
        }
    }
    // Nothing outside of the folder is anybody's business.
    let inside = asked.components().all(|part| matches!(part, Component::Normal(_)));
    let file: PathBuf = if asked.as_os_str().is_empty() { folder.join("index.html") } else { folder.join(asked) };
    let Some(mut body) = std::fs::read(&file).ok().filter(|_| inside) else {
        return guest.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    };
    if asked.as_os_str().is_empty() {
        body.extend(more.bytes());
    }
    let kind = match file.extension().and_then(|ending| ending.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("jpg") => "image/jpeg",
        Some("mp4") => "video/mp4",
        Some("ttf") => "font/ttf",
        _ => "application/octet-stream",
    };
    write!(guest, "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n", body.len())?;
    guest.write_all(&body)
}
