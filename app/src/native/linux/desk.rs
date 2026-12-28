//! Which song is on, as the players of a Linux desktop tell each other. `playerctl` asks them and passes the keys on. Where
//! it is not installed, no song has a name.

use super::next_order_within;
use crate::playing::{Press, Song};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Between two words of an answer: nobody types it into a title.
const BETWEEN: char = '\x1f';
const ABOUT: &str = "{{status}}\x1f{{position}}\x1f{{mpris:length}}\x1f{{artist}}\x1f{{album}}\x1f{{title}}";
/// No song is longer than a week. Some radios say theirs is.
const WEEK: f64 = 7.0 * 86_400.0;
/// So many players are asked, no more.
const MOST: usize = 8;

/// `playerctl` is not there.
#[derive(Debug, PartialEq)]
struct Missing;

pub fn run(inbox: &Receiver<Press>, tell: impl Fn(Option<&str>, Option<Song>)) {
    let (mut only, mut player, mut due) = (None::<String>, None::<String>, Instant::now());
    // Orders and disconnection wake the receiver immediately, even when
    // playerctl is missing and the next check is twenty seconds away.
    while let Some(order) = next_order_within(inbox, due.saturating_duration_since(Instant::now())) {
        match order {
            Some(Press::Only(program)) => {
                (only, player, due) = (program, None, Instant::now());
                tell(only.as_deref(), None);
            }
            Some(press) => {
                if let Some(player) = &player {
                    let _ = ask(&to(player, &press));
                    // It takes a moment to do as it was told.
                    due = Instant::now() + Duration::from_millis(150);
                }
            }
            None if Instant::now() >= due => {
                let found = if has_bus() { look(only.as_deref(), player.as_deref(), ask) } else { Err(Missing) };
                let seconds = if let Ok(found) = &found { found.as_ref().map_or(3.0, |_| 1.5) } else { 20.0 };
                due = Instant::now() + Duration::from_secs_f64(seconds);
                let (name, song) = found.ok().flatten().unzip();
                player = name;
                tell(only.as_deref(), song);
            }
            None => {}
        }
    }
}

/// Without a bus nobody can answer, and `playerctl` would start one.
fn has_bus() -> bool {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    set("DBUS_SESSION_BUS_ADDRESS").is_some() || set("XDG_RUNTIME_DIR").is_some_and(|folder| Path::new(&folder).join("bus").exists())
}

/// What it says, or nothing when it has nothing to say or takes too long.
fn ask(words: &[String]) -> Result<String, Missing> {
    let said = Command::new("timeout").args(["1", "playerctl"]).args(words).stdin(Stdio::null()).stderr(Stdio::null()).output();
    match said {
        Ok(said) if said.status.success() => Ok(String::from_utf8_lossy(&said.stdout).into_owned()),
        Ok(said) if said.status.code() != Some(127) => Ok(String::new()),
        _ => Err(Missing),
    }
}

/// The first player that plays, or else the first that could go on. Whoever it was last time is asked first.
fn look(only: Option<&str>, last: Option<&str>, ask: impl Fn(&[String]) -> Result<String, Missing>) -> Result<Option<(String, Song)>, Missing> {
    let listed = ask(&["--list-all".into()])?;
    let mut players: Vec<&str> = listed.lines().map(str::trim).filter(|name| !name.is_empty() && !is(name, "waveline")).collect();
    players.retain(|name| only.is_none_or(|program| is(name, program)));
    players.sort_by_key(|name| Some(*name) != last);
    let mut waits = None;
    for name in players.into_iter().take(MOST) {
        let said = ask(&[format!("--player={name}"), "metadata".into(), "--format".into(), ABOUT.into()])?;
        match song(name, &said) {
            Some(song) if song.playing => return Ok(Some((name.into(), song))),
            Some(song) => waits = waits.or(Some((name.to_string(), song))),
            None => {}
        }
    }
    Ok(waits)
}

fn to(player: &str, press: &Press) -> Vec<String> {
    let word = match press {
        Press::Toggle => "play-pause",
        Press::Play(true) => "play",
        Press::Play(false) => "pause",
        Press::Next => "next",
        Press::Previous => "previous",
        Press::Seek(_) => "position",
        Press::Only(_) => "status",
    };
    let mut words = vec![format!("--player={player}"), word.to_string()];
    if let Press::Seek(place) = press {
        words.push(format!("{:.3}", place.clamp(0.0, WEEK)));
    }
    words
}

/// Whether a player is this program: `org.mpris.MediaPlayer2.vlc.instance12` is `vlc.exe`, as it is called elsewhere.
fn is(player: &str, program: &str) -> bool {
    let plain = |name: &str| name.trim().to_lowercase().trim_start_matches("org.mpris.mediaplayer2.").trim_end_matches(".exe").to_string();
    let (player, program) = (plain(player), plain(program));
    let kind = player.split(".instance").next().unwrap_or("");
    !program.is_empty() && (player == program || kind == program || kind.rsplit('.').next() == Some(&program))
}

fn song(player: &str, said: &str) -> Option<Song> {
    let mut words = said.splitn(6, BETWEEN).map(|word| word.split(|letter: char| letter.is_control()).collect::<Vec<_>>().join(" ").trim().to_string());
    let mut next = || words.next();
    let (status, place, long, artist, album, title) = (next()?, next()?, next()?, next()?, next()?, next()?);
    if title.is_empty() || !["Playing", "Paused"].contains(&status.as_str()) {
        return None;
    }
    let seconds = |word: &str| word.parse::<u64>().ok().map(|micros| micros as f64 / 1e6).filter(|seconds| *seconds <= WEEK);
    // Who does not say where the song is would only show a line that never moves.
    let place = seconds(&place);
    let duration = place.and(seconds(&long)).unwrap_or(0.0);
    let position = place.map_or(0.0, |place| if duration > 0.0 { place.min(duration) } else { place });
    Some(Song {
        id: [player, &title, &artist, &album].join("\n"),
        title,
        artist,
        cover: None,
        playing: status == "Playing",
        position,
        since: Instant::now(),
        duration,
        // It does not say what a player can do.
        toggles: true,
        next: true,
        previous: true,
        seeks: duration > 0.0,
        own: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_due_check_yields_to_a_key_and_stops_when_the_window_is_gone() {
        let (keys, inbox) = std::sync::mpsc::channel();
        keys.send(Press::Next).unwrap();
        assert_eq!(next_order_within(&inbox, Duration::ZERO), Some(Some(Press::Next)));
        assert_eq!(next_order_within(&inbox, Duration::ZERO), Some(None));
        drop(keys);
        assert_eq!(next_order_within(&inbox, Duration::from_secs(20)), None);
    }

    #[test]
    fn a_song_is_read_as_it_is_written() {
        let read = song("spotify", "Playing\x1f12500000\x1f212000000\x1fSome\tbody\x1fAn album\x1fCaf\u{e9}\nsong\n").expect("a song");
        assert_eq!(
            (read.title.as_str(), read.artist.as_str(), read.id.as_str()),
            ("Caf\u{e9} song", "Some body", "spotify\nCaf\u{e9} song\nSome body\nAn album")
        );
        assert!(read.playing && read.seeks && !read.own);
        assert_eq!((read.position, read.duration), (12.5, 212.0));
    }

    #[test]
    fn what_is_missing_or_wrong_is_left_out() {
        let times = |place: &str, long: &str| {
            song("mpv", &format!("Paused\x1f{place}\x1f{long}\x1f\x1f\x1fT\n")).map(|song| (song.position, song.duration, song.seeks))
        };
        assert_eq!(times("250000000", "212000000"), Some((212.0, 212.0, true)));
        assert_eq!(times("5000000", "?"), Some((5.0, 0.0, false)));
        for wrong in ["", "-500", "99999999999999999"] {
            assert_eq!(times(wrong, "100000000"), Some((0.0, 0.0, false)));
        }
        for said in ["", "Stopped\x1f0\x1f1\x1fA\x1fB\x1fC", "Playing\x1f0\x1f1\x1fA\x1fB\x1f \t\n", "Playing\x1f0\x1f1\x1fA"] {
            assert!(song("mpv", said).is_none(), "{said:?}");
        }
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

    #[test]
    fn keys_go_to_one_player() {
        assert_eq!(to("vlc", &Press::Toggle), ["--player=vlc", "play-pause"]);
        assert_eq!(to("vlc", &Press::Seek(-5.0)), ["--player=vlc", "position", "0.000"]);
        assert_eq!(to("vlc", &Press::Seek(1e9)), ["--player=vlc", "position", "604800.000"]);
    }

    #[test]
    fn who_plays_comes_before_who_waits_and_waveline_is_nobody() {
        let desk = |words: &[String]| {
            Ok(match words[0].as_str() {
                "--list-all" => "waveline\nvlc\ngone\nspotify\n".to_string(),
                "--player=vlc" => "Paused\x1f0\x1f1\x1fA\x1fB\x1fWaits\n".into(),
                "--player=spotify" => "Playing\x1f0\x1f1\x1fA\x1fB\x1fPlays\n".into(),
                "--player=gone" => String::new(),
                other => panic!("nobody asks {other}"),
            })
        };
        let title = |only, last| look(only, last, desk).expect("it is there").map(|(_, song)| song.title);
        assert_eq!(title(None, Some("vlc")).as_deref(), Some("Plays"));
        assert_eq!(title(Some("vlc.exe"), None).as_deref(), Some("Waits"));
        assert_eq!(title(Some("mpv"), None), None);
        assert!(look(None, None, |_| Err(Missing)).is_err());
    }
}
