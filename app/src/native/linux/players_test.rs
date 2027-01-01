//! A separate bus and a separate connection per player. Never ask the desktop for its players.
use super::*;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Sender};
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::Value;

struct Bus(Child, String);
impl Bus {
    fn new() -> Self {
        let mut daemon = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address=1"]).stdout(Stdio::piped()).spawn().unwrap();
        let address = BufReader::new(daemon.stdout.take().unwrap()).lines().next().unwrap().unwrap();
        Self(daemon, address)
    }
    fn add(&self, name: &'static str, url: &'static str, title: &'static str, keys: &Sender<&'static str>) -> Connection {
        Builder::address(self.1.as_str())
            .unwrap()
            .name(format!("org.mpris.MediaPlayer2.{name}"))
            .unwrap()
            .serve_at(PATH, Root(name, keys.clone()))
            .unwrap()
            .serve_at("/org/mpris/MediaPlayer2", Fake { name, url, title, keys: keys.clone() })
            .unwrap()
            .build()
            .unwrap()
    }
}
impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Root(&'static str, Sender<&'static str>);
#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        self.0 == "spotify"
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Spotify"
    }
    fn raise(&self) {
        self.1.send("raised").unwrap();
    }
}

struct Fake {
    name: &'static str,
    url: &'static str,
    title: &'static str,
    keys: Sender<&'static str>,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Fake {
    fn pause(&self) {
        self.keys.send(self.name).unwrap();
    }
    fn play_pause(&self) {
        self.pause();
    }
    fn next(&self) {
        self.pause();
    }
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        if self.title == "Closed" {
            "Stopped"
        } else {
            "Playing"
        }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<&'static str, Value<'static>> {
        HashMap::from([
            ("xesam:title", self.title.into()),
            ("xesam:url", self.url.into()),
            ("xesam:artist", vec!["Host"].into()),
            ("xesam:album", "Series".into()),
            ("mpris:length", if self.title == "Talk" { 3600000000i64 } else { 183000000i64 }.into()),
        ])
    }
    #[zbus(property)]
    fn position(&self) -> i64 {
        12500000
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        self.name != "plasma-browser-integration"
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.title != "Closed" && self.title != "Talk"
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.name == "spotify"
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        false
    }
}

#[test]
fn late_music_takes_over_from_a_mirrored_stream() {
    let bus = Bus::new();
    let (keys, pressed) = channel();
    let _stream = bus.add("chromium.instance1", "https://twitch.tv/channel", "Live", &keys);
    let _mirror = bus.add("plasma-browser-integration", "https://twitch.tv/channel", "Live", &keys);
    let _talk = bus.add("chromium.instance2", "https://www.youtube.com/watch?v=123", "Talk", &keys);
    let _closed = bus.add("chromium.instance3", "", "Closed", &keys);
    let _proxy = bus.add("playerctld", "spotify:track:copy", "Copy", &keys);
    let client = Builder::address(bus.1.as_str()).unwrap().build().unwrap();
    let all = sessions(&client, None).unwrap();
    assert_eq!(all.len(), 2);
    let talk = all.iter().find(|s| s.song.title == "Talk").unwrap();
    assert!(!talk.song.toggles && !talk.song.seeks);
    let before = choose(all, None).unwrap();
    let start = Instant::now();
    let _music = bus.add("spotify", "spotify:track:123", "Song", &keys);
    let after = choose(sessions(&client, None).unwrap(), Some(&before.name)).unwrap();
    assert_eq!(after.name, "spotify");
    assert!(start.elapsed() + POLL < Duration::from_secs(2));
    assert!(after.song.toggles && after.song.next && !after.song.previous && !after.song.seeks);
    assert_eq!((after.song.position, after.song.duration), (12.5, 183.0));
    after.press(&client, &before.song.id, &Press::Toggle);
    after.press(&client, &after.song.id, &Press::Previous);
    after.press(&client, &after.song.id, &Press::Toggle);
    after.press(&client, &after.song.id, &Press::Next);
    assert_eq!(after.song.raise.as_deref(), Some("Spotify"));
    assert!(before.song.raise.is_none());
    after.press(&client, &after.song.id, &Press::Raise);
    assert_eq!(pressed.try_iter().collect::<Vec<_>>(), ["spotify", "spotify", "raised"]);
    let manual = choose(sessions(&client, Some("chromium.instance1")).unwrap(), None).unwrap();
    assert_eq!(manual.song.title, "Live");
    let mirror = choose(sessions(&client, Some("plasma-browser-integration")).unwrap(), None).unwrap();
    assert!(!mirror.song.toggles);
}

#[test]
fn music_services_and_song_metadata_beat_video() {
    let stream = music("chromium", "https://twitch.tv/live", "Host", "Channel", 180.0);
    let talk = music("chromium", "https://youtube.com/watch?v=1", "Host", "", 3600.0);
    let track = music("vlc", "", "Artist", "Album", 207.0);
    assert!(track > stream && track > talk);
    assert!(music("chromium", "https://music.youtube.com/watch?v=1", "", "", 0.0) > track);
    assert!(music("spotify", "", "", "", 0.0) > talk);
    assert!(music("chromium", "https://music.youtube.com.example.org/", "", "", 0.0) < track);
}

#[test]
fn a_program_is_known_by_all_its_names() {
    for (player, program) in [
        ("spotify", "Spotify.exe"),
        ("org.mpris.MediaPlayer2.io.github.celluloid", "celluloid"),
        ("vlc.instance12", "vlc"),
        ("vlc.instance12", "vlc.instance12"),
    ] {
        assert!(is(player, program), "{player} {program}");
    }
    for (player, program) in [("vlc.instance99", "vlc.instance12"), ("mpv", "mp"), ("spotify", ""), ("spotify", ".exe"), ("spotify", "vlc")] {
        assert!(!is(player, program), "{player} {program}");
    }
}
