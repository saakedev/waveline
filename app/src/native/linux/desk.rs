//! Ask the desktop players directly. One GetAll per player gives us a consistent
//! snapshot, including the buttons that work for this track.
use super::{music, next_order_within, Order};
use crate::playing::{Press, Song};
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use zbus::blocking::{connection::Builder, fdo::DBusProxy, Connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PREFIX: &str = "org.mpris.MediaPlayer2.";
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const POLL: Duration = Duration::from_millis(550);
type Properties = HashMap<String, OwnedValue>;

struct Session {
    name: String,
    owner: String,
    track: Option<OwnedObjectPath>,
    score: u8,
    artwork: String,
    song: Song,
}

pub fn run(inbox: &Receiver<Order>, tell: impl Fn(Option<&str>, Option<Song>)) {
    let mut only = None;
    let mut due = Instant::now();
    let mut shown: Option<Session> = None;
    let mut connection = None;
    while let Some(order) = next_order_within(inbox, due.saturating_duration_since(Instant::now())) {
        match order {
            Some((Press::Only(program), _)) => {
                only = program;
                shown = None;
                due = Instant::now();
                tell(only.as_deref(), None);
            }
            Some((key, id)) => {
                if let (Some(bus), Some(target)) = (&connection, &shown) {
                    target.press(bus, &id, &key);
                    due = Instant::now() + Duration::from_millis(100);
                }
            }
            None => {
                if connection.is_none() {
                    connection = Builder::session().and_then(|b| b.method_timeout(Duration::from_millis(350)).build()).ok();
                }
                let last = shown.as_ref().map(|s| s.name.as_str());
                shown = match connection.as_ref().and_then(|bus| sessions(bus, only.as_deref()).ok()) {
                    Some(all) => choose(all, last),
                    None => {
                        connection = None;
                        None
                    }
                };
                if let Some(session) = &mut shown {
                    cover(session);
                }
                tell(only.as_deref(), shown.as_ref().map(|s| s.song.clone()));
                due = Instant::now() + POLL;
            }
        }
    }
}

fn sessions(bus: &Connection, only: Option<&str>) -> zbus::Result<Vec<Session>> {
    let names = DBusProxy::new(bus)?.list_names()?;
    let mut names: Vec<_> = names
        .iter()
        .filter_map(|name| name.as_str().strip_prefix(PREFIX))
        .filter(|name| !is(name, "waveline") && !is(name, "playerctld") && only.is_none_or(|p| is(name, p)))
        .collect();
    names.sort_unstable_by_key(|name| (std::cmp::Reverse(music(name, "", "", "", 0.0)), *name));
    // A sleeping tab should not hold up the other players. Bound concurrent requests.
    let mut all: Vec<_> = std::thread::scope(|scope| {
        let jobs: Vec<_> = names.into_iter().take(16).map(|name| scope.spawn(move || read(bus, name))).collect();
        jobs.into_iter().filter_map(|job| job.join().ok().flatten()).collect()
    });
    // Plasma repeats the active tab. Prefer the native session unless only the bridge can control it.
    all.sort_by_key(|s| (!s.song.playing, !s.song.toggles, bridge(&s.name)));
    let mut unique: Vec<Session> = vec![];
    for s in all {
        if !unique.iter().any(|a| {
            (bridge(&a.name) || bridge(&s.name))
                && a.song.title == s.song.title
                && (a.song.artist == s.song.artist || a.song.artist.is_empty() || s.song.artist.is_empty())
        }) {
            unique.push(s);
        }
    }
    Ok(unique)
}

fn bridge(name: &str) -> bool {
    name.starts_with("plasma-browser-integration")
}

fn choose(all: Vec<Session>, last: Option<&str>) -> Option<Session> {
    all.into_iter().max_by_key(|s| (s.song.playing, s.score, s.song.toggles, Some(s.name.as_str()) == last))
}

fn read(bus: &Connection, name: &str) -> Option<Session> {
    let destination = format!("{PREFIX}{name}");
    let reply = bus.call_method(Some(destination.as_str()), PATH, Some("org.freedesktop.DBus.Properties"), "GetAll", &(PLAYER,)).ok()?;
    let owner = reply.header().sender()?.to_string();
    let mut props: Properties = reply.body().deserialize().ok()?;
    let playing = match <&str>::try_from(props.get("PlaybackStatus")?).ok()? {
        "Playing" => true,
        "Paused" => false,
        _ => return None,
    };
    let mut meta = Properties::try_from(props.remove("Metadata")?).ok()?;
    let clean = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = |key: &str| meta.get(key).and_then(|v| <&str>::try_from(v).ok()).map(|s| clean(s.into())).unwrap_or_default();
    let title = text("xesam:title");
    if title.is_empty() {
        return None;
    }
    let album = text("xesam:album");
    let artwork = text("mpris:artUrl");
    let url = text("xesam:url");
    let artist = meta.remove("xesam:artist").and_then(|v| Vec::<String>::try_from(v).ok()).map(|v| clean(v.join(", "))).unwrap_or_default();
    let seconds = |value: Option<&OwnedValue>| {
        let micros = i64::try_from(value?).ok()?;
        (0..=604_800_000_000).contains(&micros).then_some(micros as f64 / 1e6)
    };
    let length = seconds(meta.get("mpris:length")).unwrap_or_default();
    let position = seconds(props.get("Position"));
    let duration = position.map_or(0.0, |_| length);
    let position = position.unwrap_or(0.0);
    let track = meta.remove("mpris:trackid").and_then(|v| OwnedObjectPath::try_from(v).ok());
    let yes = |key: &str| props.get(key).and_then(|v| bool::try_from(v).ok()) == Some(true);
    let can = |key| yes("CanControl") && yes(key);
    let score = music(name, &url, &artist, &album, length);
    let root: Option<Properties> =
        bus.call_method(Some(owner.as_str()), PATH, Some("org.freedesktop.DBus.Properties"), "GetAll", &(ROOT,)).ok().and_then(|m| m.body().deserialize().ok());
    let raise = root.and_then(|mut r| {
        if !bool::try_from(r.get("CanRaise")?).ok()? {
            return None;
        }
        let name = clean(String::try_from(r.remove("Identity")?).ok()?);
        (!name.is_empty()).then(|| name.chars().take(22).collect())
    });
    let song = Song {
        raise,
        id: [name, &owner, &title, &artist, &album].join("\n"),
        title,
        artist,
        cover: None,
        playing,
        position: if duration > 0.0 { position.min(duration) } else { position },
        duration,
        since: Instant::now(),
        toggles: can(if playing { "CanPause" } else { "CanPlay" }),
        next: can("CanGoNext"),
        previous: can("CanGoPrevious"),
        seeks: can("CanSeek") && duration > 0.0 && track.is_some(),
        own: false,
    };
    Some(Session { name: name.into(), owner, track, score, artwork, song })
}

impl Session {
    fn press(&self, bus: &Connection, id: &str, key: &Press) {
        if self.song.id != id {
            return;
        }
        let to = Some(self.owner.as_str());
        let method = match key {
            Press::Raise if self.song.raise.is_some() => {
                let _ = bus.call_method(to, PATH, Some(ROOT), "Raise", &());
                return;
            }
            Press::Toggle if self.song.toggles => {
                if self.song.playing {
                    "Pause"
                } else {
                    "Play"
                }
            }
            Press::Play(on) if self.song.toggles && *on != self.song.playing => {
                if *on {
                    "Play"
                } else {
                    "Pause"
                }
            }
            Press::Next if self.song.next => "Next",
            Press::Previous if self.song.previous => "Previous",
            Press::Seek(at) if self.song.seeks && at.is_finite() => {
                if let Some(track) = &self.track {
                    let micros = (at.clamp(0.0, self.song.duration) * 1e6) as i64;
                    let _ = bus.call_method(to, PATH, Some(PLAYER), "SetPosition", &(track, micros));
                }
                return;
            }
            _ => return,
        };
        let _ = bus.call_method(to, PATH, Some(PLAYER), method, &());
    }
}
/// Whether a player is this program: `org.mpris.MediaPlayer2.vlc.instance12` is `vlc.exe`, as it is called elsewhere.
pub(crate) fn is(player: &str, program: &str) -> bool {
    let plain = |name: &str| name.trim().to_lowercase().trim_start_matches("org.mpris.mediaplayer2.").trim_end_matches(".exe").to_string();
    let (player, program) = (plain(player), plain(program));
    let kind = player.split(".instance").next().unwrap_or("");
    !program.is_empty() && (player == program || kind == program || kind.rsplit('.').next() == Some(&program))
}

#[cfg(test)]
#[path = "players_test.rs"]
mod players_test;

static ART: std::sync::Mutex<Option<super::art::Art>> = std::sync::Mutex::new(None);

pub fn showing(id: Option<&str>) {
    ART.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_default().show(id);
}

fn cover(session: &mut Session) {
    let id = session.song.id.clone();
    let mut guard = ART.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(art) = guard.as_mut() else { return };
    session.song.cover = art.for_song(&id);
    let address = session.artwork.clone();
    if address.is_empty() || !art.ask(&id) {
        return;
    }
    let spotify = is(&session.name, "spotify");
    let _ = std::thread::Builder::new().name("player cover".into()).spawn(move || {
        if let Some(cover) = picture(&address, spotify).and_then(|bytes| crate::native::pictures::cover(&bytes)) {
            if let Some(art) = ART.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
                art.finish(&id, cover);
            }
        }
    });
}

fn picture(url: &str, spotify: bool) -> Option<Vec<u8>> {
    if let Some(path) = url.strip_prefix("file://").filter(|p| p.starts_with('/')) {
        use std::io::Read;
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > 4_000_000 {
            return None;
        }
        let mut bytes = vec![];
        std::fs::File::open(path).ok()?.take(4_000_000).read_to_end(&mut bytes).ok()?;
        return Some(bytes);
    }
    if !spotify || !studio::spotify::trusted_picture(url) {
        return None;
    }
    let got = std::process::Command::new("/usr/bin/curl")
        .env_clear()
        .args(["-q", "-gsf", "--proto", "=https", "--max-time", "6", "--max-filesize", "4000000", "--", url])
        .output()
        .ok()?;
    got.status.success().then_some(got.stdout)
}
