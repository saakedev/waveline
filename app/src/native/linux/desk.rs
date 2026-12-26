//! Which song is on, as Linux desktop players share it over MPRIS via an optional installed `playerctl`.
//! Uses safe `Command` argument APIs only, with no shell, no cover fetching, no metadata logging, and no background service.

use super::next_order;
use crate::playing::{Press, Song};
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const PLAYERCTL: &str = "playerctl";
const MPRIS_PREFIX: &str = "org.mpris.mediaplayer2.";
const FIELD_SEP: char = '\x1f';
const METADATA_FORMAT: &str = "{{status}}\x1f{{position}}\x1f{{mpris:length}}\x1f{{artist}}\x1f{{album}}\x1f{{title}}";

const MAX_PLAYERS: usize = 8;
const MAX_LIST_BYTES: usize = 16 * 1024;
const MAX_METADATA_BYTES: usize = 32 * 1024;
const MAX_DURATION_SECS: f64 = 7.0 * 86_400.0;

const COMMAND_TIMEOUT: Duration = Duration::from_millis(750);
const POLL_ACTIVE: Duration = Duration::from_millis(1500);
const REFRESH_AFTER_PRESS: Duration = Duration::from_millis(150);
const BACKOFF_EMPTY: Duration = Duration::from_secs(3);
const BACKOFF_ERROR: Duration = Duration::from_secs(5);
const BACKOFF_NO_BUS: Duration = Duration::from_secs(10);
const BACKOFF_MISSING: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CallError {
    Missing,
    Timeout,
    Failed,
}

enum PollResult {
    Found { player: String, song: Song },
    NoPlayers,
    Error,
    Missing,
}

pub fn run(inbox: &Receiver<Press>, tell: impl Fn(Option<&str>, Option<Song>)) {
    let mut only: Option<String> = None;
    let mut active_player: Option<String> = None;
    let mut next_poll = Instant::now();
    let mut missing_playerctl = false;
    let mut no_bus = false;

    while let Some(order) = next_order(inbox) {
        if let Some(order) = order {
            match order {
                Press::Only(program) => {
                    only = program;
                    active_player = None;
                    tell(only.as_deref(), None);
                    if !missing_playerctl && !no_bus {
                        next_poll = Instant::now();
                    }
                }
                control => {
                    if !missing_playerctl && !no_bus && has_session_bus() {
                        if let Some(player) = active_player.as_deref() {
                            if let Some(args) = control_args(player, &control) {
                                match run_playerctl(&args, COMMAND_TIMEOUT, None) {
                                    Ok(_) => next_poll = Instant::now() + REFRESH_AFTER_PRESS,
                                    Err(CallError::Missing) => {
                                        missing_playerctl = true;
                                        active_player = None;
                                        tell(only.as_deref(), None);
                                        next_poll = Instant::now() + BACKOFF_MISSING;
                                    }
                                    Err(CallError::Failed | CallError::Timeout) => {
                                        next_poll = Instant::now();
                                    }
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }

        let now = Instant::now();
        if now < next_poll {
            continue;
        }

        if !has_session_bus() {
            no_bus = true;
            active_player = None;
            tell(only.as_deref(), None);
            next_poll = now + BACKOFF_NO_BUS;
            continue;
        }
        no_bus = false;

        match poll_players(only.as_deref(), active_player.as_deref(), |args, max_bytes| run_playerctl(args, COMMAND_TIMEOUT, Some(max_bytes))) {
            PollResult::Found { player, song } => {
                missing_playerctl = false;
                active_player = Some(player);
                tell(only.as_deref(), Some(song));
                next_poll = Instant::now() + POLL_ACTIVE;
            }
            PollResult::NoPlayers => {
                missing_playerctl = false;
                active_player = None;
                tell(only.as_deref(), None);
                next_poll = Instant::now() + BACKOFF_EMPTY;
            }
            PollResult::Error => {
                missing_playerctl = false;
                active_player = None;
                tell(only.as_deref(), None);
                next_poll = Instant::now() + BACKOFF_ERROR;
            }
            PollResult::Missing => {
                missing_playerctl = true;
                active_player = None;
                tell(only.as_deref(), None);
                next_poll = Instant::now() + BACKOFF_MISSING;
            }
        }
    }
}

fn poll_players(only: Option<&str>, preferred: Option<&str>, mut fetch: impl FnMut(&[String], usize) -> Result<String, CallError>) -> PollResult {
    let list_output = match fetch(&list_args(), MAX_LIST_BYTES) {
        Ok(output) => output,
        Err(CallError::Missing) => return PollResult::Missing,
        Err(CallError::Timeout) => return PollResult::Error,
        // `playerctl --list-all` exits non-zero on some versions when no players are active or D-Bus is unavailable.
        Err(CallError::Failed) => return PollResult::NoPlayers,
    };

    let candidates = parse_player_list(&list_output, only, preferred);
    if candidates.is_empty() {
        return PollResult::NoPlayers;
    }

    let mut paused: Option<(String, Song)> = None;
    for player in candidates {
        let Some(args) = metadata_args(&player) else { continue };
        let raw = match fetch(&args, MAX_METADATA_BYTES) {
            Ok(output) => output,
            Err(CallError::Missing) => return PollResult::Missing,
            Err(CallError::Timeout) => return PollResult::Error,
            Err(CallError::Failed) => continue,
        };
        let Some(song) = parse_metadata(&player, &raw) else { continue };
        if song.playing {
            return PollResult::Found { player, song };
        }
        if paused.is_none() {
            paused = Some((player, song));
        }
    }

    match paused {
        Some((player, song)) => PollResult::Found { player, song },
        None => PollResult::NoPlayers,
    }
}

fn list_args() -> [String; 1] {
    ["--list-all".to_string()]
}

fn metadata_args(player: &str) -> Option<[String; 4]> {
    if !is_valid_player_name(player) || is_waveline_player(player) {
        return None;
    }
    Some([format!("--player={player}"), "metadata".to_string(), "--format".to_string(), METADATA_FORMAT.to_string()])
}

fn control_args(player: &str, order: &Press) -> Option<Vec<String>> {
    if !is_valid_player_name(player) || is_waveline_player(player) {
        return None;
    }
    let target = format!("--player={player}");
    match order {
        Press::Toggle => Some(vec![target, "play-pause".to_string()]),
        Press::Play(true) => Some(vec![target, "play".to_string()]),
        Press::Play(false) => Some(vec![target, "pause".to_string()]),
        Press::Next => Some(vec![target, "next".to_string()]),
        Press::Previous => Some(vec![target, "previous".to_string()]),
        Press::Seek(to) => {
            if !to.is_finite() {
                return None;
            }
            let clamped = to.clamp(0.0, MAX_DURATION_SECS);
            Some(vec![target, "position".to_string(), format!("{clamped:.3}")])
        }
        Press::Only(_) => None,
    }
}

fn has_session_bus() -> bool {
    has_session_bus_with(std::env::var_os("DBUS_SESSION_BUS_ADDRESS").as_deref(), std::env::var_os("XDG_RUNTIME_DIR").as_deref())
}

fn has_session_bus_with(dbus_addr: Option<&OsStr>, xdg_runtime: Option<&OsStr>) -> bool {
    if dbus_addr.is_some_and(|addr| addr.to_str().map_or(!addr.is_empty(), |text| !text.trim().is_empty())) {
        return true;
    }
    xdg_runtime.filter(|dir| !dir.is_empty()).is_some_and(|dir| Path::new(dir).join("bus").exists())
}

fn run_playerctl(args: &[String], timeout: Duration, max_bytes: Option<usize>) -> Result<String, CallError> {
    let mut cmd = Command::new(PLAYERCTL);
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    if max_bytes.is_some() {
        cmd.stdout(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null());
    }

    let mut child = cmd.spawn().map_err(|err| if err.kind() == io::ErrorKind::NotFound { CallError::Missing } else { CallError::Failed })?;

    let deadline = Instant::now() + timeout;
    let mut wait_step = Duration::from_millis(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let now = Instant::now();
                if now >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CallError::Timeout);
                }
                std::thread::sleep(wait_step.min(deadline - now));
                wait_step = (wait_step * 2).min(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CallError::Failed);
            }
        }
    };

    if !status.success() {
        return Err(CallError::Failed);
    }

    let Some(max_bytes) = max_bytes else {
        return Ok(String::new());
    };
    let Some(stdout) = child.stdout.take() else {
        return Err(CallError::Failed);
    };

    let mut buf = Vec::new();
    let limit = u64::try_from(max_bytes).unwrap_or(u64::MAX).saturating_add(1);
    if stdout.take(limit).read_to_end(&mut buf).is_err() || buf.len() > max_bytes {
        return Err(CallError::Failed);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn parse_player_list(raw: &str, only: Option<&str>, preferred: Option<&str>) -> Vec<String> {
    let mut players: Vec<String> = Vec::new();
    for line in raw.lines() {
        let name = line.trim();
        if !is_valid_player_name(name) || is_waveline_player(name) {
            continue;
        }
        if only.is_some_and(|program| !matches_player(name, program)) {
            continue;
        }
        if players.iter().any(|seen| seen.as_str() == name) {
            continue;
        }
        players.push(name.to_string());
    }

    if let Some(pos) = preferred.and_then(|wanted| players.iter().position(|name| name.as_str() == wanted)).filter(|&pos| pos > 0) {
        let found = players.remove(pos);
        players.insert(0, found);
    }

    players.truncate(MAX_PLAYERS);
    players
}

fn is_valid_player_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 255 {
        return false;
    }
    if !(bytes[0].is_ascii_alphanumeric() || bytes[0] == b'_') {
        return false;
    }
    if name.contains("..") || name.ends_with('.') {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn normalize_player_name(name: &str) -> String {
    let name = name.trim().to_ascii_lowercase();
    let name = name.strip_prefix(MPRIS_PREFIX).unwrap_or(&name);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    name.to_string()
}

fn strip_instance(name: &str) -> &str {
    if let Some(pos) = name.rfind(".instance") {
        let suffix = &name[pos + ".instance".len()..];
        if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) {
            return &name[..pos];
        }
    }
    name
}

fn is_waveline_player(player: &str) -> bool {
    let norm = normalize_player_name(player);
    let base = strip_instance(&norm);
    base == "waveline" || base.ends_with(".waveline")
}

fn matches_player(player: &str, program: &str) -> bool {
    let want = normalize_player_name(program);
    if want.is_empty() {
        return false;
    }
    let got = normalize_player_name(player);
    if got == want {
        return true;
    }
    // If a specific player instance was requested (e.g. `vlc.instance1234`), require exact match.
    if strip_instance(&want) != want {
        return false;
    }
    let base = strip_instance(&got);
    base == want || base.rsplit('.').next() == Some(want.as_str())
}

fn parse_metadata(player: &str, raw: &str) -> Option<Song> {
    if !is_valid_player_name(player) || is_waveline_player(player) {
        return None;
    }
    let trimmed = raw.trim_end_matches(['\n', '\r']);
    let mut parts = trimmed.splitn(6, FIELD_SEP);
    let status = parts.next()?.trim();
    let raw_position = parts.next()?;
    let raw_length = parts.next()?;
    let raw_artist = parts.next()?;
    let raw_album = parts.next()?;
    let raw_title = parts.next()?;

    let playing = match status {
        "Playing" => true,
        "Paused" => false,
        _ => return None,
    };

    let title = clean_text(raw_title);
    if title.is_empty() {
        return None;
    }
    let artist = clean_text(raw_artist);
    let album = clean_text(raw_album);

    let raw_pos = parse_micros(raw_position);
    let raw_len = parse_micros(raw_length).unwrap_or(0.0);
    // Without a reported position, omit duration so the UI does not show a misleading progress bar.
    let duration = if raw_pos.is_some() { raw_len } else { 0.0 };
    let position = raw_pos.map_or(0.0, |pos| if duration > 0.0 { pos.min(duration) } else { pos });
    let seeks = raw_pos.is_some() && duration > 0.0;

    Some(Song {
        id: [player, &title, &artist, &album].join("\n"),
        title,
        artist,
        cover: None,
        playing,
        position,
        since: Instant::now(),
        duration,
        // `playerctl metadata` does not expose CanPlay/CanGoNext/CanGoPrevious/CanSeek.
        toggles: true,
        next: true,
        previous: true,
        seeks,
        own: false,
    })
}

fn parse_micros(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let micros = raw.parse::<i64>().ok()?;
    if micros < 0 {
        return None;
    }
    let secs = micros as f64 / 1_000_000.0;
    (secs.is_finite() && secs <= MAX_DURATION_SECS).then_some(secs)
}

fn clean_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        if ch.is_control() {
            if !out.is_empty() && !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            prev_space = ch.is_whitespace();
            out.push(ch);
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        control_args, has_session_bus_with, is_valid_player_name, is_waveline_player, matches_player, metadata_args, parse_metadata, parse_player_list,
        poll_players, CallError, PollResult, MAX_DURATION_SECS, MAX_PLAYERS,
    };
    use crate::playing::Press;
    use std::ffi::OsStr;

    #[test]
    fn parses_playing_metadata_fixture() {
        let raw = "Playing\x1f12500000\x1f212000000\x1fSomebody\x1fAn album\x1fA song\n";
        let song = parse_metadata("spotify", raw).expect("a song");
        assert_eq!(song.id, "spotify\nA song\nSomebody\nAn album");
        assert_eq!(song.title, "A song");
        assert_eq!(song.artist, "Somebody");
        assert!(song.cover.is_none());
        assert!(song.playing && !song.own);
        assert_eq!(song.position, 12.5);
        assert_eq!(song.duration, 212.0);
        assert!(song.toggles && song.next && song.previous && song.seeks);
    }

    #[test]
    fn parses_paused_and_missing_optional_fields() {
        let raw = "Paused\x1f\x1f180000000\x1f\x1f\x1fQuiet Track\r\n";
        let song = parse_metadata("vlc.instance1234", raw).expect("a song");
        assert_eq!(song.title, "Quiet Track");
        assert!(song.artist.is_empty());
        assert!(!song.playing);
        assert_eq!(song.position, 0.0);
        assert_eq!(song.duration, 0.0);
        assert!(!song.seeks);
    }

    #[test]
    fn rejects_stopped_empty_title_and_invalid_metadata() {
        assert!(parse_metadata("spotify", "Stopped\x1f0\x1f1000000\x1fA\x1fB\x1fC\n").is_none());
        assert!(parse_metadata("spotify", "Playing\x1f0\x1f1000000\x1fA\x1fB\x1f\n").is_none());
        assert!(parse_metadata("spotify", "Playing\x1f0\x1f1000000\x1fA\x1fB\x1f \t\r\n").is_none());
        assert!(parse_metadata("spotify", "Playing\x1f0\x1f1000000\x1fA").is_none());
        assert!(parse_metadata("spotify", "Unknown\x1f0\x1f1000000\x1fA\x1fB\x1fC\n").is_none());
        assert!(parse_metadata("spotify", "{{status}}\x1f\x1f\x1f\x1f\x1fTitle\n").is_none());
        assert!(parse_metadata("spotify", "").is_none());
        assert!(parse_metadata("--bad", "Playing\x1f0\x1f1000000\x1fA\x1fB\x1fC\n").is_none());
        assert!(parse_metadata("waveline", "Playing\x1f0\x1f1000000\x1fA\x1fB\x1fC\n").is_none());
    }

    #[test]
    fn handles_invalid_numbers_and_clamps_position() {
        let clamped = parse_metadata("mpv", "Playing\x1f250000000\x1f212000000\x1fA\x1fB\x1fT\n").expect("a song");
        assert_eq!((clamped.position, clamped.duration, clamped.seeks), (212.0, 212.0, true));

        let no_len = parse_metadata("mpv", "Playing\x1f5000000\x1fnotanumber\x1fA\x1fB\x1fLive\n").expect("a song");
        assert_eq!((no_len.position, no_len.duration, no_len.seeks), (5.0, 0.0, false));

        let bad_pos = parse_metadata("mpv", "Playing\x1f-500\x1f100000000\x1fA\x1fB\x1fT\n").expect("a song");
        assert_eq!((bad_pos.position, bad_pos.duration, bad_pos.seeks), (0.0, 0.0, false));

        let huge_pos = parse_metadata("mpv", "Playing\x1f99999999999999999\x1f100000000\x1fA\x1fB\x1fT\n").expect("a song");
        assert_eq!((huge_pos.position, huge_pos.duration, huge_pos.seeks), (0.0, 0.0, false));
    }

    #[test]
    fn sanitizes_control_characters_and_preserves_unicode() {
        let raw = "Playing\x1f1000000\x1f2000000\x1fArt\tist\nOne\x1fAl\rbum\x1fCaf\u{00e9}\x1fPart\nTwo\n";
        let song = parse_metadata("spotify", raw).expect("a song");
        assert_eq!(song.artist, "Art ist One");
        assert_eq!(song.title, "Caf\u{00e9} Part Two");
        assert_eq!(song.id, "spotify\nCaf\u{00e9} Part Two\nArt ist One\nAl bum");
    }

    #[test]
    fn filters_deduplicates_orders_and_caps_player_list() {
        let raw = "vlc\n--evil\nwaveline\norg.mpris.MediaPlayer2.waveline.instance_1_2\nbad name\nfoo..bar\nfoo.\nspotify\nvlc\nchromium.instance12\np1\np2\np3\np4\np5\np6\np7\n";
        let list = parse_player_list(raw, None, Some("spotify"));
        assert_eq!(list[0], "spotify");
        assert_eq!(list[1], "vlc");
        assert_eq!(list[2], "chromium.instance12");
        assert_eq!(list.len(), MAX_PLAYERS);
        assert!(list.iter().all(|name| is_valid_player_name(name) && !is_waveline_player(name)));

        let only_vlc = parse_player_list(raw, Some("vlc.exe"), None);
        assert_eq!(only_vlc, vec!["vlc".to_string()]);
    }

    #[test]
    fn matches_program_names_safely() {
        assert!(matches_player("spotify", "spotify.exe"));
        assert!(matches_player("spotify", "Spotify"));
        assert!(matches_player("org.mpris.MediaPlayer2.spotify", "spotify.exe"));
        assert!(matches_player("vlc.instance1234", "vlc.exe"));
        assert!(matches_player("vlc.instance1234", "vlc.instance1234"));
        assert!(!matches_player("vlc.instance9999", "vlc.instance1234"));
        assert!(matches_player("org.mpris.MediaPlayer2.io.github.celluloid", "celluloid"));
        assert!(!matches_player("mpv", "mp"));
        assert!(!matches_player("spotify", ""));
        assert!(!matches_player("spotify", ".exe"));
        assert!(!matches_player("spotify", "org.mpris.MediaPlayer2."));
        assert!(!matches_player("spotify", "vlc"));
    }

    #[test]
    fn builds_safe_control_args_and_rejects_bad_inputs() {
        assert_eq!(control_args("spotify", &Press::Toggle), Some(vec!["--player=spotify".into(), "play-pause".into()]));
        assert_eq!(control_args("spotify", &Press::Play(true)), Some(vec!["--player=spotify".into(), "play".into()]));
        assert_eq!(control_args("spotify", &Press::Play(false)), Some(vec!["--player=spotify".into(), "pause".into()]));
        assert_eq!(control_args("spotify", &Press::Next), Some(vec!["--player=spotify".into(), "next".into()]));
        assert_eq!(control_args("spotify", &Press::Previous), Some(vec!["--player=spotify".into(), "previous".into()]));
        assert_eq!(control_args("spotify", &Press::Seek(-5.0)), Some(vec!["--player=spotify".into(), "position".into(), "0.000".into()]));
        assert_eq!(
            control_args("spotify", &Press::Seek(MAX_DURATION_SECS + 50.0)),
            Some(vec!["--player=spotify".into(), "position".into(), format!("{MAX_DURATION_SECS:.3}")])
        );
        assert!(control_args("spotify", &Press::Seek(f64::NAN)).is_none());
        assert!(control_args("spotify", &Press::Seek(f64::INFINITY)).is_none());
        assert!(control_args("spotify", &Press::Only(None)).is_none());
        assert!(control_args("--flag", &Press::Toggle).is_none());
        assert!(control_args("waveline.instance9", &Press::Toggle).is_none());
        assert!(metadata_args("--flag").is_none());
        assert!(metadata_args("waveline").is_none());
        assert!(metadata_args("spotify").is_some());
    }

    #[test]
    fn detects_session_bus_presence() {
        assert!(has_session_bus_with(Some(OsStr::new("unix:path=/run/user/1000/bus")), None));
        assert!(!has_session_bus_with(None, None));
        assert!(!has_session_bus_with(Some(OsStr::new("")), None));
        assert!(!has_session_bus_with(Some(OsStr::new("   ")), None));
        assert!(!has_session_bus_with(None, Some(OsStr::new("/nonexistent/waveline-test-runtime-dir"))));
    }

    #[test]
    fn chooses_playing_over_paused_and_handles_player_exit() {
        let result = poll_players(None, Some("vlc"), |args, _| match args {
            [flag] if flag.as_str() == "--list-all" => Ok("vlc\ngone\nspotify\n".into()),
            [target, ..] if target.as_str() == "--player=vlc" => Ok("Paused\x1f1000000\x1f200000000\x1fA\x1fB\x1fPaused Song\n".into()),
            [target, ..] if target.as_str() == "--player=gone" => Err(CallError::Failed),
            [target, ..] if target.as_str() == "--player=spotify" => Ok("Playing\x1f3000000\x1f200000000\x1fC\x1fD\x1fLive Song\n".into()),
            _ => Err(CallError::Failed),
        });
        assert!(matches!(result, PollResult::Found { player, song } if player == "spotify" && song.title == "Live Song" && song.playing));

        let paused_only = poll_players(None, None, |args, _| match args {
            [flag] if flag.as_str() == "--list-all" => Ok("vlc\n".into()),
            _ => Ok("Paused\x1f0\x1f100000000\x1fA\x1fB\x1fStill Here\n".into()),
        });
        assert!(matches!(paused_only, PollResult::Found { player, song } if player == "vlc" && !song.playing));

        let missing = poll_players(None, None, |_, _| Err(CallError::Missing));
        assert!(matches!(missing, PollResult::Missing));

        let timed_out = poll_players(None, None, |args, _| match args {
            [flag] if flag.as_str() == "--list-all" => Ok("vlc\nspotify\n".into()),
            _ => Err(CallError::Timeout),
        });
        assert!(matches!(timed_out, PollResult::Error));

        let empty = poll_players(None, None, |_, _| Ok(String::new()));
        assert!(matches!(empty, PollResult::NoPlayers));

        let failed_list = poll_players(None, None, |_, _| Err(CallError::Failed));
        assert!(matches!(failed_list, PollResult::NoPlayers));
    }
}
