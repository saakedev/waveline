//! Keyboards, mice and strips with lights in them take on the colours of the scene. Three ways lead to them: the lights
//! Windows knows itself, Razer's own program, and OpenRGB, which knows nearly everything else. All of them stay on this
//! computer.

use stage::lights::Stops;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// From left to right.
pub const COLUMNS: usize = 22;
type Glow = [[f32; 3]; COLUMNS];
const PACE: Duration = Duration::from_millis(50);
/// How often it looks for lights that were not there before.
const LOOK: Duration = Duration::from_secs(6);
/// How slowly a light follows, in seconds. Next to a face, a keyboard that flashes is worse than a screen that does.
const SLOW: f32 = 0.35;

/// What the lights should look like now: the colours of the scene from left to right, brighter where the music is.
pub fn glow(stops: &Stops, spectrum: &[f32], level: f64) -> Glow {
    std::array::from_fn(|i| {
        let part = i as f32 / (COLUMNS - 1) as f32;
        let colour = crate::theme::sample(stops, f64::from(part));
        // The highest sounds are too thin to light anything up.
        let heard = spectrum.get((part * spectrum.len() as f32 * 0.7) as usize).copied().unwrap_or(0.0);
        let light = (0.22 + level as f32 * 0.35 + heard * 0.6).min(1.0);
        [colour.r(), colour.g(), colour.b()].map(|value| f32::from(value) / 255.0 * light)
    })
}

/// Moves a light a part of the way.
fn follow(now: &mut Glow, aim: &Glow, dt: f32) {
    let part = 1.0 - (-dt / SLOW).exp();
    for (now, aim) in now.iter_mut().flatten().zip(aim.iter().flatten()) {
        *now += (aim - *now) * part;
    }
}

struct Shared {
    aim: Mutex<Glow>,
    found: Mutex<Vec<String>>,
    over: AtomicBool,
}

pub struct Lamps {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Lamps {
    pub fn new() -> std::io::Result<Self> {
        let shared = Arc::new(Shared { aim: Mutex::default(), found: Mutex::default(), over: AtomicBool::new(false) });
        let theirs = shared.clone();
        let thread = std::thread::Builder::new().name("lamps".into()).spawn(move || shine(&theirs))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    pub fn aim(&self, glow: Glow) {
        *self.shared.aim.lock().unwrap_or_else(PoisonError::into_inner) = glow;
    }

    /// What glows now.
    pub fn found(&self) -> Vec<String> {
        self.shared.found.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Lamps {
    fn drop(&mut self) {
        self.shared.over.store(true, Ordering::Relaxed);
        // The lights go back to how they were, and that takes a moment.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Something with lights in it. It is given up on when it no longer answers.
trait Lit {
    fn name(&self) -> String;
    fn show(&mut self, glow: &Glow) -> std::io::Result<()>;
    fn leave(&mut self);
}

type Find = fn() -> Option<Box<dyn Lit>>;

fn shine(shared: &Shared) {
    // A test has made-up lights of its own, and leaves the real ones alone.
    let ways: &[Find] = if cfg!(feature = "rehearsal") { &[Razer::find, Open::find] } else { &[own::find, Razer::find, Open::find] };
    let mut all: Vec<Option<Box<dyn Lit>>> = ways.iter().map(|_| None).collect();
    let (mut now, mut last, mut looked) = (Glow::default(), Instant::now(), None::<Instant>);
    while !shared.over.load(Ordering::Relaxed) {
        if looked.is_none_or(|looked| looked.elapsed() > LOOK) {
            looked = Some(Instant::now());
            for (one, find) in all.iter_mut().zip(ways) {
                if one.is_none() {
                    *one = find();
                }
            }
        }
        let aim = *shared.aim.lock().unwrap_or_else(PoisonError::into_inner);
        follow(&mut now, &aim, last.elapsed().as_secs_f32());
        last = Instant::now();
        for one in &mut all {
            if one.as_mut().is_some_and(|lit| lit.show(&now).is_err()) {
                *one = None;
            }
        }
        *shared.found.lock().unwrap_or_else(PoisonError::into_inner) = all.iter().flatten().map(|lit| lit.name()).collect();
        std::thread::sleep(PACE.saturating_sub(last.elapsed()));
    }
    all.iter_mut().flatten().for_each(|lit| lit.leave());
}

/// Where a program on this computer listens. A test says so itself.
fn port(name: &str, usual: u16) -> Option<u16> {
    if cfg!(feature = "rehearsal") {
        std::env::var(name).ok()?.parse().ok()
    } else {
        Some(usual)
    }
}

fn call(port: u16) -> std::io::Result<TcpStream> {
    let line = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(250))?;
    line.set_read_timeout(Some(Duration::from_millis(1500)))?;
    line.set_write_timeout(Some(Duration::from_millis(1500)))?;
    line.set_nodelay(true)?;
    Ok(line)
}

/// One of the colours for a place from 0 to 1.
fn at(glow: &Glow, part: f32) -> [u8; 3] {
    let place = part.clamp(0.0, 1.0) * (COLUMNS - 1) as f32;
    let (left, over) = (place as usize, place.fract());
    let right = (left + 1).min(COLUMNS - 1);
    std::array::from_fn(|i| ((glow[left][i] * (1.0 - over) + glow[right][i] * over).clamp(0.0, 1.0) * 255.0) as u8)
}

/// Asks a program on this computer over HTTP, and gives back what it says.
fn ask(port: u16, how: &str, path: &str, body: &str) -> std::io::Result<String> {
    let mut line = call(port)?;
    write!(
        line,
        "{how} {path} HTTP/1.1\r\nHost: localhost:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    let (mut answer, mut some) = (vec![], [0; 1024]);
    // Not every program hangs up when it is asked to, so it ends where the answer does.
    loop {
        let text = String::from_utf8_lossy(&answer);
        if let Some((head, rest)) = text.split_once("\r\n\r\n") {
            let long =
                head.lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").and_then(|long| long.trim().parse::<usize>().ok()));
            if long.is_some_and(|long| rest.len() >= long) {
                return Ok(rest.to_string());
            }
        }
        match line.read(&mut some)? {
            0 => return Ok(text.split_once("\r\n\r\n").map(|(_, rest)| rest.to_string()).unwrap_or_default()),
            more => answer.extend_from_slice(&some[..more]),
        }
        if answer.len() > 64 * 1024 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
    }
}

/// Everything Razer's program looks after.
struct Razer {
    port: u16,
    path: String,
    spoke: Instant,
    drawn: Glow,
}

impl Razer {
    fn find() -> Option<Box<dyn Lit>> {
        let about = r#"{"title":"Waveline","description":"Turns music into light","author":{"name":"Saake","contact":"https://github.com/saakedev/waveline"},"device_supported":["keyboard","mouse","headset","mousepad","keypad","chromalink"],"category":"application"}"#;
        let answer = ask(port("WAVELINE_TEST_RAZER", 54_235)?, "POST", "/razer/chromasdk", about).ok()?;
        let answer: serde_json::Value = serde_json::from_str(&answer).ok()?;
        // It gives every app a door of its own, on this computer.
        let door = answer["uri"].as_str()?.strip_prefix("http://localhost:")?;
        let (port, path) = door.split_once('/')?;
        Some(Box::new(Self { port: port.parse().ok()?, path: format!("/{path}"), spoke: Instant::now(), drawn: Glow::default() }))
    }

    /// So many rows of so many lights, or one row of them.
    fn grid(glow: &Glow, rows: Option<usize>, columns: usize) -> serde_json::Value {
        let line: Vec<u32> = (0..columns)
            .map(|i| {
                let [r, g, b] = at(glow, i as f32 / (columns - 1) as f32).map(u32::from);
                b << 16 | g << 8 | r
            })
            .collect();
        rows.map_or_else(|| serde_json::json!(line), |rows| serde_json::json!(vec![line.clone(); rows]))
    }
}

impl Lit for Razer {
    fn name(&self) -> String {
        "Razer".into()
    }

    fn show(&mut self, glow: &Glow) -> std::io::Result<()> {
        // It forgets an app it hasn't heard from in a while. Colours that hardly change need not be sent.
        let still = glow.iter().flatten().zip(self.drawn.iter().flatten()).all(|(new, old)| (new - old).abs() < 0.008);
        if still {
            if self.spoke.elapsed() > Duration::from_secs(1) {
                self.spoke = Instant::now();
                ask(self.port, "PUT", &format!("{}/heartbeat", self.path), "")?;
            }
            return Ok(());
        }
        // It has to be asked for every device, so it is asked half as often.
        if self.spoke.elapsed() < PACE * 2 {
            return Ok(());
        }
        self.drawn = *glow;
        self.spoke = Instant::now();
        for (what, effect, rows, columns) in [
            ("keyboard", "CHROMA_CUSTOM", Some(6), 22),
            ("mouse", "CHROMA_CUSTOM2", Some(9), 7),
            ("mousepad", "CHROMA_CUSTOM", None, 15),
            ("headset", "CHROMA_CUSTOM", None, 5),
            ("keypad", "CHROMA_CUSTOM", Some(4), 5),
            ("chromalink", "CHROMA_CUSTOM", None, 5),
        ] {
            let body = serde_json::json!({ "effect": effect, "param": Self::grid(glow, rows, columns) });
            ask(self.port, "PUT", &format!("{}/{what}", self.path), &body.to_string())?;
        }
        Ok(())
    }

    fn leave(&mut self) {
        let _ = ask(self.port, "DELETE", &self.path, "");
    }
}

/// What one device of OpenRGB is: its number, its name, and the colours it had before.
#[derive(Debug, PartialEq)]
struct Device {
    id: u32,
    name: String,
    was: Vec<[u8; 4]>,
}

/// Everything OpenRGB looks after, when its server is on.
struct Open {
    line: TcpStream,
    devices: Vec<Device>,
}

/// Reads what OpenRGB says about a device, one piece after the other.
struct Pieces<'a>(&'a [u8]);

impl Pieces<'_> {
    fn skip(&mut self, count: usize) -> Option<&[u8]> {
        let (one, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(one)
    }
    fn two(&mut self) -> Option<usize> {
        self.skip(2).map(|two| usize::from(u16::from_le_bytes([two[0], two[1]])))
    }
    fn words(&mut self) -> Option<String> {
        let long = self.two()?;
        self.skip(long).map(|words| String::from_utf8_lossy(words).trim_end_matches('\0').to_string())
    }
}

/// In the oldest way it speaks, which every version still knows.
fn device(id: u32, said: &[u8]) -> Option<Device> {
    let mut said = Pieces(said);
    said.skip(4 + 4)?;
    let name = said.words()?;
    for _ in 0..4 {
        said.words()?;
    }
    let modes = said.two()?;
    said.skip(4)?;
    for _ in 0..modes {
        said.words()?;
        said.skip(9 * 4)?;
        let colours = said.two()?;
        said.skip(colours * 4)?;
    }
    for _ in 0..said.two()? {
        said.words()?;
        said.skip(4 * 4)?;
        let map = said.two()?;
        said.skip(map)?;
    }
    for _ in 0..said.two()? {
        said.words()?;
        said.skip(4)?;
    }
    let count = said.two()?;
    let was = said.skip(count * 4)?.chunks_exact(4).map(|one| [one[0], one[1], one[2], one[3]]).collect();
    Some(Device { id, name, was })
}

impl Open {
    const COUNT: u32 = 0;
    const ABOUT: u32 = 1;
    const NAME: u32 = 50;
    const LIGHTS: u32 = 1050;
    const BY_HAND: u32 = 1100;

    fn find() -> Option<Box<dyn Lit>> {
        let mut open = Self { line: call(port("WAVELINE_TEST_OPENRGB", 6742)?).ok()?, devices: vec![] };
        open.tell(0, Self::NAME, b"Waveline\0").ok()?;
        open.tell(0, Self::COUNT, &[]).ok()?;
        let count = u32::from_le_bytes(open.hear(Self::COUNT).ok()?.get(..4)?.try_into().ok()?);
        for id in 0..count.min(64) {
            open.tell(id, Self::ABOUT, &[]).ok()?;
            let said = open.hear(Self::ABOUT).ok()?;
            // One that can't be understood is left alone.
            if let Some(device) = device(id, &said).filter(|device| !device.was.is_empty()) {
                open.tell(id, Self::BY_HAND, &[]).ok()?;
                open.devices.push(device);
            }
        }
        (!open.devices.is_empty()).then(|| Box::new(open) as Box<dyn Lit>)
    }

    fn tell(&mut self, device: u32, what: u32, with: &[u8]) -> std::io::Result<()> {
        let mut letter = b"ORGB".to_vec();
        for number in [device, what, with.len() as u32] {
            letter.extend(number.to_le_bytes());
        }
        letter.extend(with);
        self.line.write_all(&letter)
    }

    /// Waits for one kind of answer. In between it may say that something was plugged in.
    fn hear(&mut self, what: u32) -> std::io::Result<Vec<u8>> {
        for _ in 0..16 {
            let mut head = [0; 16];
            self.line.read_exact(&mut head)?;
            let number = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
            if &head[..4] != b"ORGB" || number(12) > 1 << 20 {
                break;
            }
            let mut said = vec![0; number(12) as usize];
            self.line.read_exact(&mut said)?;
            if number(8) == what {
                return Ok(said);
            }
        }
        Err(std::io::ErrorKind::InvalidData.into())
    }

    fn paint(&mut self, id: u32, colours: &[[u8; 4]]) -> std::io::Result<()> {
        let mut with = ((colours.len() * 4 + 6) as u32).to_le_bytes().to_vec();
        with.extend((colours.len() as u16).to_le_bytes());
        with.extend(colours.iter().flatten());
        self.tell(id, Self::LIGHTS, &with)
    }
}

impl Lit for Open {
    fn name(&self) -> String {
        self.devices.iter().map(|device| device.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    fn show(&mut self, glow: &Glow) -> std::io::Result<()> {
        let all: Vec<_> = self.devices.iter().map(|device| (device.id, device.was.len())).collect();
        for (id, count) in all {
            let colours: Vec<_> = (0..count)
                .map(|i| {
                    let [r, g, b] = at(glow, i as f32 / (count - 1).max(1) as f32);
                    [r, g, b, 0]
                })
                .collect();
            self.paint(id, &colours)?;
        }
        Ok(())
    }

    fn leave(&mut self) {
        for device in std::mem::take(&mut self.devices) {
            let _ = self.paint(device.id, &device.was);
        }
    }
}

/// The lights Windows knows itself. It hands them to whichever app is in front.
#[cfg(windows)]
mod own {
    use super::{at, Glow, Lit};
    use windows::core::Result;
    use windows::Devices::Enumeration::DeviceInformation;
    use windows::Devices::Lights::LampArray;
    use windows::UI::Color;

    struct Own(Vec<Lamp>);

    struct Lamp {
        lamps: LampArray,
        name: String,
        numbers: Vec<i32>,
        /// Where each lies, from left to right.
        places: Vec<f32>,
    }

    pub fn find() -> Option<Box<dyn Lit>> {
        let all = look().ok().filter(|all| !all.is_empty())?;
        Some(Box::new(Own(all)))
    }

    fn look() -> Result<Vec<Lamp>> {
        let mut all = vec![];
        for one in DeviceInformation::FindAllAsyncAqsFilter(&LampArray::GetDeviceSelector()?)?.join()? {
            let lamps = LampArray::FromIdAsync(&one.Id()?)?.join()?;
            let wide = lamps.BoundingBox()?.X.max(0.001);
            let numbers: Vec<i32> = (0..lamps.LampCount()?).collect();
            let places = numbers.iter().map(|i| Ok(lamps.GetLampInfo(*i)?.Position()?.X / wide)).collect::<Result<_>>()?;
            all.push(Lamp { lamps, name: one.Name()?.to_string(), numbers, places });
        }
        Ok(all)
    }

    impl Lit for Own {
        fn name(&self) -> String {
            self.0.iter().map(|one| one.name.as_str()).collect::<Vec<_>>().join(", ")
        }

        fn show(&mut self, glow: &Glow) -> std::io::Result<()> {
            for one in &self.0 {
                let colours: Vec<Color> = one
                    .places
                    .iter()
                    .map(|place| {
                        let [r, g, b] = at(glow, *place);
                        Color { A: 255, R: r, G: g, B: b }
                    })
                    .collect();
                one.lamps.SetColorsForIndices(&colours, &one.numbers).map_err(std::io::Error::other)?;
            }
            Ok(())
        }

        /// Windows takes them back by itself.
        fn leave(&mut self) {}
    }
}

#[cfg(not(windows))]
mod own {
    pub fn find() -> Option<Box<dyn super::Lit>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_never_flashes() {
        // Black and white, ten times a second: the hardest there could be.
        let (mut now, mut least, mut most) = (Glow::default(), 1.0f32, 0.0f32);
        for i in 0..400 {
            let aim = [[if i % 2 == 0 { 1.0 } else { 0.0 }; 3]; COLUMNS];
            follow(&mut now, &aim, 0.05);
            if i > 100 {
                (least, most) = (least.min(now[0][0]), most.max(now[0][0]));
            }
        }
        assert!(most - least < 0.1, "{least} to {most}");
    }

    fn words(text: &str) -> Vec<u8> {
        let mut all = ((text.len() + 1) as u16).to_le_bytes().to_vec();
        all.extend(text.bytes());
        all.push(0);
        all
    }

    #[test]
    fn it_understands_what_openrgb_says_about_a_keyboard() {
        let mut said = vec![0; 8];
        for text in ["Razer Huntsman", "Razer", "1.0", "", "HID"] {
            said.extend(words(text));
        }
        said.extend(1u16.to_le_bytes());
        said.extend([0; 4]);
        said.extend(words("Direct"));
        said.extend([0; 36]);
        said.extend(2u16.to_le_bytes());
        said.extend([9; 8]);
        said.extend(1u16.to_le_bytes());
        said.extend(words("Keyboard"));
        said.extend([0; 16]);
        said.extend(12u16.to_le_bytes());
        said.extend([0; 12]);
        said.extend(2u16.to_le_bytes());
        for text in ["Key: A", "Key: B"] {
            said.extend(words(text));
            said.extend([0; 4]);
        }
        said.extend(2u16.to_le_bytes());
        said.extend([1, 2, 3, 0, 4, 5, 6, 0]);
        assert_eq!(device(3, &said), Some(Device { id: 3, name: "Razer Huntsman".into(), was: vec![[1, 2, 3, 0], [4, 5, 6, 0]] }));
        // Half of it means nothing, and breaks nothing.
        assert!((0..said.len()).all(|end| device(3, &said[..end]).is_none()));
    }
}
