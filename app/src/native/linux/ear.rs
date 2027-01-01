//! Hears what a Linux computer plays, or what is plugged into it. PulseAudio and PipeWire both answer to `pactl`, which
//! says what there is, and to `parec`, which hands the sound over. What the computer plays comes from the monitor every
//! output has. If there is none, nothing is heard: a microphone is only ever opened by somebody who picked one.

use super::{Hearer, Player, Source, State};
use crate::sound::{Device, Trouble, Way, RATE};
use serde_json::Value;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often it asks whether it is still wanted, and how often whether another output is the usual one now.
const BEAT: Duration = Duration::from_millis(50);
const LOOK: Duration = Duration::from_secs(1);
/// So many times in a row it may go wrong at once.
const TRIES: usize = 3;

static TROUBLE: Mutex<Option<(Source, Trouble)>> = Mutex::new(None);

pub fn rate() -> f64 {
    f64::from(RATE)
}

/// Playback streams are selectable, separately from input devices.
pub fn can(source: &Source) -> bool {
    matches!(source, Source::Everything | Source::Mix | Source::Microphone | Source::Device(_) | Source::App(_))
}

/// What went wrong since it was last asked.
pub fn answer() -> Option<(Source, Trouble)> {
    TROUBLE.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Whether listening to this can begin when Waveline opens. A microphone never does.
pub fn unasked(source: &Source) -> bool {
    match source {
        Source::Everything | Source::Mix | Source::App(_) => true,
        Source::Device(device) => device.way != Way::Room,
        _ => false,
    }
}

pub fn players() -> Vec<Player> {
    let mut players: Vec<Player> = vec![];
    for input in inputs().unwrap_or_default() {
        let Some(player) = player(&input) else { continue };
        if let Some(other) = players.iter_mut().find(|p| p.program == player.program) {
            other.plays |= player.plays;
        } else {
            players.push(player);
        }
    }
    players.sort_by_key(|p| (!p.plays, p.name.to_lowercase()));
    players
}

fn inputs() -> Result<Vec<Value>, Trouble> {
    serde_json::from_str(&ask(&["-f", "json", "list", "sink-inputs"])?).map_err(|_| Trouble::Failed)
}

fn player(input: &Value) -> Option<Player> {
    let props = &input["properties"];
    let name = word(props, "application.name");
    let binary = word(props, "application.process.binary");
    let program = match name.to_lowercase().as_str() {
        "spotify" => "spotify",
        "google chrome" | "chromium" | "chrome" => "chromium",
        "firefox" => "firefox",
        _ if binary.is_empty() => name,
        _ => binary,
    };
    if program.is_empty() || program.contains('|') || program.eq_ignore_ascii_case("waveline") || name.eq_ignore_ascii_case("waveline") {
        return None;
    }
    Some(Player {
        program: program.to_lowercase(),
        name: if name.is_empty() { program } else { name }.into(),
        plays: input["corked"] != true && input["mute"] != true,
    })
}

#[derive(Debug, PartialEq)]
struct Place {
    device: String,
    stream: Option<u64>,
}

fn target(source: &Source) -> Result<Option<Place>, Trouble> {
    let sounds = Sounds::now()?;
    if let Source::App(program) = source {
        return Ok(sounds.stream(program, &inputs()?));
    }
    Ok(sounds.place(source)?.map(|device| Place { device, stream: None }))
}

pub fn devices() -> Vec<Device> {
    Sounds::now().map(|sounds| sounds.devices()).unwrap_or_default()
}

/// Listens until nobody wants it any more, and moves along when another output is picked or something is unplugged.
pub fn follow(source: &Source, hearer: &Hearer) {
    let mut wrong = 0;
    let mut worked = false;
    while (hearer.wanted)() {
        let heard = match target(source) {
            Ok(Some(place)) => listen(&place, source, hearer),
            // It is not there now, and may be soon.
            Ok(None) => Ok(false),
            Err(trouble) => Err(trouble),
        };
        wrong = if heard.is_ok() { 0 } else { wrong + 1 };
        worked |= heard.is_ok();
        if !(hearer.wanted)() {
            return;
        }
        // A sound server that has answered before is only starting again, or the computer slept. That passes.
        if matches!(heard, Err(Trouble::Missing)) || (wrong >= TRIES && !worked) || !can(source) {
            let trouble = heard.err().unwrap_or(Trouble::Failed);
            *TROUBLE.lock().unwrap_or_else(PoisonError::into_inner) = Some((source.clone(), trouble));
            return (hearer.tell)(State::Off);
        }
        (hearer.tell)(State::Waiting);
        if matches!(heard, Ok(true)) {
            continue;
        }
        let since = Instant::now();
        while (hearer.wanted)() && since.elapsed() < LOOK {
            std::thread::sleep(BEAT);
        }
    }
}

/// Hands on what is heard there until it ends, somebody stops it, or `source` is somewhere else by now, which it says.
fn listen(place: &Place, source: &Source, hearer: &Hearer) -> Result<bool, Trouble> {
    // A program that waits for sound does not notice when nobody wants it any more. So a small one sits beside it and
    // ends it once this side of the pipe is gone, for whatever reason.
    const BESIDE: &str = "exec 3<&0; { read -r _ <&3; kill $$; } > /dev/null 2>&1 & exec parec \"$@\" < /dev/null 3<&-";
    let mut parec = Command::new("sh");
    parec.args(["-c", BESIDE, "ear"]).args(wants(place)).stdin(Stdio::piped()).stdout(Stdio::piped());
    let Ok(mut parec) = parec.spawn() else { return Err(Trouble::Failed) };
    let (held, Some(mut sound)) = (parec.stdin.take(), parec.stdout.take()) else { return Err(Trouble::Failed) };
    let (heard, moved) = std::thread::scope(|both| {
        let reads = both.spawn(move || {
            let (mut bytes, mut kept, mut heard) = ([0u8; 8192], 0, false);
            while let Ok(count @ 1..) = sound.read(&mut bytes[kept..]) {
                let (whole, all) = ((kept + count) / 8 * 8, kept + count);
                let piece: Vec<f32> = bytes[..whole].as_chunks().0.iter().map(|four| sane(f32::from_le_bytes(*four))).collect();
                (hearer.hear)(&piece);
                // Half a moment stays for the next time, or left and right would change places.
                bytes.copy_within(whole..all, 0);
                (kept, heard) = (all - whole, true);
            }
            heard
        });
        let (mut looked, mut tells, mut moved) = (Instant::now(), true, false);
        while (hearer.wanted)() && !moved {
            std::thread::sleep(BEAT);
            if reads.is_finished() {
                break;
            }
            if std::mem::take(&mut tells) {
                (hearer.tell)(State::Hearing);
            }
            if looked.elapsed() > LOOK {
                // While the sound goes on, no answer is no reason to stop.
                moved = target(source).is_ok_and(|now| now.as_ref() != Some(place));
                looked = Instant::now();
            }
        }
        drop(held);
        (reads.join().unwrap_or(false), moved)
    });
    match parec.wait() {
        Ok(end) if end.code() == Some(127) => Err(Trouble::Missing),
        _ if heard || moved => Ok(moved),
        _ => Err(Trouble::Failed),
    }
}

fn sane(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn wants(place: &Place) -> Vec<String> {
    let mut args = vec![
        "--raw".into(),
        "--format=float32le".into(),
        format!("--rate={RATE}"),
        "--channels=2".into(),
        "--latency-msec=40".into(),
        "--client-name=Waveline".into(),
        // When speakers are unplugged, PipeWire would otherwise hand this over to whatever is left, a microphone too.
        "--property=node.dont-reconnect=true".into(),
        // In one word, so that no name is ever taken for a flag.
        format!("--device={}", place.device),
    ];
    if let Some(index) = place.stream {
        args.push(format!("--monitor-stream={index}"));
    }
    args
}

/// What `pactl` says. One that gives no answer is not waited for.
fn ask(words: &[&str]) -> Result<String, Trouble> {
    let said = Command::new("timeout").env("LC_ALL", "C").args(["2", "pactl"]).args(words).stdin(Stdio::null()).output();
    let said = said.map_err(|_| Trouble::Failed)?;
    match said.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&said.stdout).into_owned()),
        Some(127) => Err(Trouble::Missing),
        _ => {
            eprintln!("pactl {}: {}, {}", words.join(" "), said.status, String::from_utf8_lossy(&said.stderr).trim());
            Err(Trouble::Failed)
        }
    }
}

fn word<'a>(of: &'a Value, name: &str) -> &'a str {
    of[name].as_str().filter(|word| !word.eq_ignore_ascii_case("n/a")).unwrap_or("")
}

/// Everything sound goes into and comes from: PulseAudio calls them sinks and sources.
struct Sounds {
    /// The names of the usual two.
    out: String,
    room: String,
    sinks: Vec<Value>,
    sources: Vec<Value>,
}

impl Sounds {
    fn now() -> Result<Self, Trouble> {
        Self::read(&ask(&["info"])?, &ask(&["-f", "json", "list", "sinks"])?, &ask(&["-f", "json", "list", "sources"])?).ok_or(Trouble::Failed)
    }

    fn read(info: &str, sinks: &str, sources: &str) -> Option<Self> {
        let usual = |what: &str| info.lines().find_map(|line| line.trim().strip_prefix(what)).unwrap_or("").trim().to_string();
        let list = |text: &str| serde_json::from_str::<Vec<Value>>(text).ok();
        Some(Self { out: usual("Default Sink:"), room: usual("Default Source:"), sinks: list(sinks)?, sources: list(sources)? })
    }

    /// Whether this is what an output plays, and certainly no microphone.
    fn is_monitor(&self, source: &Value) -> bool {
        let class = &source["properties"]["device.class"];
        self.sinks.iter().any(|sink| word(source, "monitor_source") == word(sink, "name"))
            || class.as_str().is_some_and(|class| class.eq_ignore_ascii_case("monitor"))
    }

    fn monitor_of(&self, sink: &Value) -> Option<String> {
        let mut monitors = self.sources.iter().filter(|source| self.is_monitor(source));
        monitors.find(|source| word(source, "monitor_source") == word(sink, "name")).map(|source| word(source, "name").to_string())
    }

    /// Use the monitor on this stream's own output, even when it is not the default.
    /// Never substitute a full mix (or a microphone) for a missing app.
    fn stream(&self, program: &str, inputs: &[Value]) -> Option<Place> {
        inputs
            .iter()
            .filter_map(|input| {
                let p = player(input)?;
                if !crate::native::desk::matches_program(program, &p.program) {
                    return None;
                }
                let sink = self.sinks.iter().find(|sink| sink["index"].as_u64().is_some() && sink["index"] == input["sink"])?;
                let device = self.monitor_of(sink)?;
                Some((p.plays, Place { device, stream: Some(input["index"].as_u64()?) }))
            })
            .max_by_key(|(plays, place)| (*plays, std::cmp::Reverse(place.stream)))
            .map(|(_, place)| place)
    }

    /// What `parec` has to be pointed at to hear this. `None` while it is not there.
    fn place(&self, source: &Source) -> Result<Option<String>, Trouble> {
        let named = |list: &'static str, name: &str| {
            let list = if list == SINK { &self.sinks } else { &self.sources };
            list.iter().find(|one| !name.is_empty() && word(one, "name") == name)
        };
        Ok(match source {
            Source::Everything | Source::Mix => named(SINK, &self.out).and_then(|sink| self.monitor_of(sink)),
            Source::Microphone => named(SOURCE, &self.room).filter(|source| !self.is_monitor(source)).map(|source| word(source, "name").into()),
            Source::Device(device) => {
                let (list, name) = match device.id.split_once(':') {
                    Some(("sink", name)) if device.way == Way::Out => (SINK, name),
                    Some(("source", name)) if device.way != Way::Out => (SOURCE, name),
                    _ => return Err(Trouble::Failed),
                };
                // Plugged into another place it has another name, but it is still called the same.
                let known = self.devices().into_iter().filter(|other| other.name == device.name && (other.way == Way::Out) == (list == SINK));
                let known: Vec<String> = known.map(|other| other.id).collect();
                let again = if let [id] = &known[..] { id.split_once(':').and_then(|(_, name)| named(list, name)) } else { None };
                let found = named(list, name).or(again);
                match found {
                    Some(sink) if list == SINK => self.monitor_of(sink),
                    Some(source) if !self.is_monitor(source) => Some(word(source, "name").into()),
                    _ => None,
                }
            }
            _ => return Err(Trouble::Failed),
        })
    }

    fn devices(&self) -> Vec<Device> {
        let device = |list: &str, one: &Value, way: Way| {
            let (name, called) = (word(one, "name"), word(one, "description"));
            Device { id: format!("{list}:{name}"), name: if called.is_empty() { name } else { called }.into(), way }
        };
        let outs = self.sinks.iter().filter(|sink| self.monitor_of(sink).is_some()).map(|sink| device(SINK, sink, Way::Out));
        let ins = self.sources.iter().filter(|source| !self.is_monitor(source)).map(|source| device(SOURCE, source, way_of(source)));
        let mut all: Vec<Device> = outs.chain(ins).collect();
        all.sort_by_key(|device| (device.way == Way::Out, device.way == Way::Room, device.name.to_lowercase()));
        all
    }
}

const SINK: &str = "sink";
const SOURCE: &str = "source";

/// A cable, or a room with people in it. What nobody knows is a room, so that it never opens by itself.
fn way_of(source: &Value) -> Way {
    let ports = source["ports"].as_array().map_or(&[][..], |ports| ports);
    let port = ports.iter().find(|port| word(port, "name") == word(source, "active_port")).map_or("", |port| word(port, "type"));
    let cable = ["line", "spdif", "optical", "digital", "aux", "rca"].iter().any(|kind| port.eq_ignore_ascii_case(kind));
    let form = source["properties"]["device.form_factor"].as_str().unwrap_or("");
    if cable || port.is_empty() && form.eq_ignore_ascii_case("line") {
        Way::In
    } else {
        Way::Room
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two outputs whose names differ by one letter, a microphone and a cable, as `pactl` says it.
    fn desk() -> Sounds {
        let info = "Server Name: PulseAudio\nDefault Sink: out.Deck\nDefault Source: in.Mic\n";
        let sinks = r#"[{"name":"out.Deck","description":"Speakers","monitor_source":"out.Deck.monitor"},
            {"name":"out.deck","description":"Headphones","monitor_source":"out.deck.monitor"}]"#;
        let sources = r#"[{"name":"out.Deck.monitor","description":"Monitor of Speakers","monitor_source":"out.Deck","properties":{"device.class":"monitor"}},
            {"name":"out.deck.monitor","description":"Monitor of Headphones","monitor_source":"out.deck","properties":{"device.class":"monitor"}},
            {"name":"in.Mic","description":"Desk Mic","monitor_source":"n/a","active_port":"mic","ports":[{"name":"mic","type":"Mic"}],"properties":{"device.class":"sound"}},
            {"name":"in.Line","description":"Mixer","monitor_source":"","active_port":"line","ports":[{"name":"line","type":"Line"}],"properties":{"device.class":"sound"}}]"#;
        Sounds::read(info, sinks, sources).expect("it can be read")
    }

    fn device(id: &str, name: &str, way: Way) -> Source {
        Source::Device(Device { id: id.into(), name: name.into(), way })
    }

    fn place(sounds: &Sounds, source: &Source) -> Option<String> {
        sounds.place(source).expect("it can be asked for")
    }

    #[test]
    fn what_plays_is_never_a_microphone() {
        let mut desk = desk();
        assert_eq!(place(&desk, &Source::Everything).as_deref(), Some("out.Deck.monitor"));
        desk.sources.retain(|source| word(source, "name") != "out.Deck.monitor");
        assert_eq!(place(&desk, &Source::Everything), None);
        assert_eq!(place(&desk, &device("sink:out.Deck", "Speakers", Way::Out)), None);
        assert!(desk.place(&device("source:in.Mic", "Desk Mic", Way::Out)).is_err());
        assert!(desk.place(&device("sink:out.Deck", "Speakers", Way::In)).is_err());
        assert!(desk.place(&Source::App("spotify".into())).is_err() && can(&Source::App("spotify".into())));
    }

    #[test]
    fn only_the_selected_stream_on_its_own_output() {
        let mut sounds = desk();
        sounds.sinks[0]["index"] = 1.into();
        sounds.sinks[1]["index"] = 2.into();
        let inputs = [
            serde_json::json!({"index":8,"sink":1,"properties":{"application.name":"Chrome"}}),
            serde_json::json!({"index":9,"sink":1,"corked":true,"properties":{"application.name":"Spotify"}}),
            serde_json::json!({"index":11,"sink":2,"properties":{"application.name":"Spotify"}}),
        ];
        let place = sounds.stream("spotify", &inputs).unwrap();
        assert_eq!(place.device, "out.deck.monitor");
        assert!(wants(&place).contains(&"--monitor-stream=11".to_owned()));
        assert_eq!(sounds.stream("chromium.instance123", &inputs).unwrap().stream, Some(8));
        assert_eq!(sounds.stream("spotify", &inputs[..1]), None);
        sounds.sources.retain(|source| word(source, "name") != "out.deck.monitor");
        assert!(sounds.stream("spotify", &inputs[2..]).is_none());
    }

    #[test]
    fn a_microphone_is_never_what_plays() {
        let mut desk = desk();
        assert_eq!(place(&desk, &Source::Microphone).as_deref(), Some("in.Mic"));
        // Without one, PulseAudio calls the monitor of the speakers the usual input.
        desk.room = "out.Deck.monitor".into();
        assert_eq!(place(&desk, &Source::Microphone), None);
        assert_eq!(place(&desk, &device("source:out.Deck.monitor", "Monitor of Speakers", Way::Room)), None);
    }

    #[test]
    fn a_microphone_never_opens_by_itself() {
        assert!(unasked(&Source::Everything) && !unasked(&Source::Microphone) && unasked(&Source::App("spotify".into())));
        assert!(unasked(&device("sink:a", "A", Way::Out)) && unasked(&device("source:a", "A", Way::In)) && !unasked(&device("source:a", "A", Way::Room)));
    }

    #[test]
    fn a_device_is_found_by_its_name_and_then_by_what_it_is_called() {
        let mut desk = desk();
        assert_eq!(place(&desk, &device("sink:out.deck", "?", Way::Out)).as_deref(), Some("out.deck.monitor"));
        assert_eq!(place(&desk, &device("sink:out.DECK", "?", Way::Out)), None);
        assert_eq!(place(&desk, &device("source:in.Line.2", "Mixer", Way::In)).as_deref(), Some("in.Line"));
        // Two of the same are not told apart by guessing.
        desk.sources.push(serde_json::json!({"name": "in.Other", "description": "Mixer"}));
        assert_eq!(place(&desk, &device("source:in.Line.2", "Mixer", Way::In)), None);
    }

    #[test]
    fn every_output_and_input_is_listed_once() {
        let listed: Vec<(String, String, Way)> = desk().devices().into_iter().map(|device| (device.id, device.name, device.way)).collect();
        let expected = [
            ("source:in.Line", "Mixer", Way::In),
            ("source:in.Mic", "Desk Mic", Way::Room),
            ("sink:out.deck", "Headphones", Way::Out),
            ("sink:out.Deck", "Speakers", Way::Out),
        ];
        assert_eq!(listed, expected.map(|(id, name, way)| (id.to_string(), name.to_string(), way)));
    }
}
