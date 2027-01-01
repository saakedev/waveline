//! Which song is on, as Windows knows it: the same title, cover and buttons that show next to the volume slider,
//! whichever app plays it.

use crate::playing::{Press, Song};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

type Order = (Press, String);

/// Compare only within the same playback state. A paused song never hides a playing video.
fn music(program: &str, url: &str, artist: &str, album: &str, length: f64) -> u8 {
    let url = url.to_ascii_lowercase();
    let host = url.split_once("://").and_then(|(_, rest)| rest.split(['/', '?', '#']).next()).unwrap_or("");
    let domain = |name: &str| host == name || host.strip_suffix(name).is_some_and(|prefix| prefix.ends_with('.'));
    if domain("twitch.tv") || url.starts_with("spotify:episode:") || url.starts_with("https://open.spotify.com/episode/") {
        return 0;
    }
    let program = program.to_ascii_lowercase();
    let service = ["music.youtube.com", "music.apple.com", "open.spotify.com", "soundcloud.com", "bandcamp.com", "tidal.com", "deezer.com"]
        .iter()
        .any(|site| domain(site));
    let player = ["spotify", "applemusic", "tidal", "deezer", "rhythmbox", "strawberry", "audacious", "amarok", "lollypop"].iter().any(|p| program.contains(p));
    let short = (30.0..=900.0).contains(&length);
    let tags = !artist.is_empty() && !album.is_empty();
    if service || url.starts_with("spotify:track:") || player {
        return 10 + u8::from(short) + u8::from(tags);
    }
    if domain("youtube.com") || domain("youtu.be") {
        return u8::from(short && tags);
    }
    1 + u8::from(short) * 2 + u8::from(tags) * 3 + u8::from(!artist.is_empty())
}

const LOOK: Duration = Duration::from_millis(300);

/// Looks a few times a second for as long as it is kept.
pub struct Desk {
    orders: Sender<Order>,
    now: Arc<Mutex<Now>>,
}

/// The song, and the only app that was asked about.
#[derive(Default)]
struct Now {
    only: Option<String>,
    song: Option<Song>,
}

impl Now {
    /// What was on in the apps nobody asks about any more must not show for even a moment.
    fn ask(&mut self, only: Option<String>) {
        if self.only != only {
            *self = Self { only, song: None };
        }
    }

    /// A look that began before the question changed doesn't count.
    fn answer(&mut self, only: Option<&str>, song: Option<Song>) {
        if self.only.as_deref() == only {
            self.song = song;
        }
    }
}

impl Desk {
    pub fn new() -> Self {
        let (orders, inbox) = std::sync::mpsc::channel();
        let now = Arc::new(Mutex::new(Now::default()));
        let place = now.clone();
        let _ = std::thread::Builder::new().name("playing".into()).spawn(move || {
            platform::run(&inbox, |only, song| place.lock().unwrap_or_else(PoisonError::into_inner).answer(only, song));
        });
        Self { orders, now }
    }

    pub fn now(&self) -> Option<Song> {
        #[cfg(feature = "rehearsal")]
        if let Ok(words) = std::env::var("WAVELINE_TEST_SONG") {
            // Several are played one after the other, a second and a half each, and the last one stays.
            static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            let at = (BEGAN.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() / 1.5) as usize;
            let songs: Vec<_> = words.split(';').collect();
            return Song::made_up(songs[at.min(songs.len() - 1)]);
        }
        self.now.lock().unwrap_or_else(PoisonError::into_inner).song.clone()
    }

    pub fn press(&self, what: Press) {
        self.press_for(what, "");
    }

    pub fn press_for(&self, what: Press, id: &str) {
        // A test may look at what somebody is playing but never touch it.
        if cfg!(feature = "rehearsal") && !matches!(what, Press::Only(_)) {
            println!("pressed {what:?}");
            return;
        }
        if let Press::Only(only) = &what {
            self.now.lock().unwrap_or_else(PoisonError::into_inner).ask(only.clone());
        }
        let _ = self.orders.send((what, id.to_owned()));
    }
}

/// Waits for the next look, or for a button. None means the app is closing.
fn next_order(inbox: &Receiver<Order>) -> Option<Option<Order>> {
    next_order_within(inbox, LOOK)
}

fn next_order_within(inbox: &Receiver<Order>, wait: Duration) -> Option<Option<Order>> {
    match inbox.recv_timeout(wait) {
        Ok(order) => Some(Some(order)),
        Err(RecvTimeoutError::Timeout) => Some(None),
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

/// Whether what Windows calls an app (`Spotify.exe`, or `SpotifyAB.SpotifyMusic_zpd...`) is that program.
fn is(app: &str, program: &str) -> bool {
    app.to_lowercase().contains(program.trim_end_matches(".exe"))
}

#[cfg(windows)]
mod platform {
    use super::super::pictures;
    use super::{is, music, next_order, Order};
    use crate::playing::{Cover, Press, Song};
    use std::sync::mpsc::Receiver;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use windows::core::Result;
    use windows::Foundation::TimeSpan;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

    /// Windows counts in tenths of a microsecond.
    const TICKS: f64 = 1e7;

    #[derive(Default)]
    struct Art {
        song: String,
        bytes: Vec<u8>,
        cover: Option<Arc<Cover>>,
        looks: u32,
    }

    pub fn run(inbox: &Receiver<Order>, tell: impl Fn(Option<&str>, Option<Song>)) {
        // SAFETY: once, at the start of a thread that lives as long as the app.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Ok(manager) = Manager::RequestAsync().and_then(|asked| asked.join()) else { return };
        let (mut art, mut only) = (Art::default(), None);
        let mut shown: Option<(Session, Song)> = None;
        while let Some(order) = next_order(inbox) {
            if let Some((Press::Only(program), _)) = order {
                shown = None;
                only = program;
                continue;
            }
            if let (Some((order, id)), Some((session, song))) = (&order, &shown) {
                if song.id == *id {
                    let _ = pass_on(order, session);
                }
            }
            shown = choose(&manager, only.as_deref()).and_then(|session| Some((session.clone(), look(&session, &mut art).ok()??)));
            tell(only.as_deref(), shown.as_ref().map(|(_, song)| song.clone()));
        }
    }

    fn pass_on(order: &Press, session: &Session) -> Result<bool> {
        match order {
            Press::Toggle => {
                let can = session.GetPlaybackInfo()?.Controls()?;
                if can.IsPlayPauseToggleEnabled()? {
                    session.TryTogglePlayPauseAsync()
                } else if plays(session) && can.IsPauseEnabled()? {
                    session.TryPauseAsync()
                } else if !plays(session) && can.IsPlayEnabled()? {
                    session.TryPlayAsync()
                } else {
                    return Ok(false);
                }
            }
            Press::Next => session.TrySkipNextAsync(),
            Press::Previous => session.TrySkipPreviousAsync(),
            Press::Seek(to) => session.TryChangePlaybackPositionAsync((to * TICKS) as i64),
            Press::Play(true) => session.TryPlayAsync(),
            Press::Play(false) => session.TryPauseAsync(),
            Press::Raise => {
                if session.SourceAppUserModelId()?.to_string_lossy().to_ascii_lowercase().contains("spotify") {
                    crate::native::open("spotify:");
                    return Ok(true);
                }
                return Ok(false);
            }
            Press::Only(_) => return Ok(false),
        }?
        .join()
    }

    fn plays(session: &Session) -> bool {
        session.GetPlaybackInfo().and_then(|info| info.PlaybackStatus()).is_ok_and(|status| status == Status::Playing)
    }

    /// The one that plays; if several do or none does, the one Windows itself shows.
    fn choose(manager: &Manager, only: Option<&str>) -> Option<Session> {
        // Songs played in Waveline itself are known already.
        let fits = |session: &Session| {
            let app = session.SourceAppUserModelId().map(|id| id.to_string_lossy()).unwrap_or_default();
            !is(&app, "waveline") && only.is_none_or(|program| is(&app, program))
        };
        let shown = manager.GetCurrentSession().ok().filter(fits);
        let others: Vec<Session> = manager.GetSessions().map(|all| all.into_iter().filter(fits).collect()).unwrap_or_default();
        others
            .into_iter()
            .filter_map(|session| {
                let about = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
                if about.Title().ok()?.is_empty() {
                    return None;
                }
                let app = session.SourceAppUserModelId().ok()?.to_string_lossy();
                let length = session.GetTimelineProperties().ok().and_then(|t| Some(between(t.StartTime().ok()?, t.EndTime().ok()?))).unwrap_or_default();
                let rank =
                    music(&app, "", &about.Artist().unwrap_or_default().to_string_lossy(), &about.AlbumTitle().unwrap_or_default().to_string_lossy(), length);
                Some(((plays(&session), rank, shown.as_ref() == Some(&session)), session))
            })
            .max_by_key(|(key, _)| *key)
            .map(|(_, s)| s)
            .or(shown)
    }

    fn look(session: &Session, art: &mut Art) -> Result<Option<Song>> {
        let about = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = about.Title()?.to_string_lossy();
        if title.is_empty() {
            return Ok(None);
        }
        let app = session.SourceAppUserModelId()?.to_string_lossy();
        let artist = about.Artist().unwrap_or_default().to_string_lossy();
        let album = about.AlbumTitle().unwrap_or_default().to_string_lossy();
        let id = [app.as_str(), &title, &artist, &album].join("\n");
        if art.song != id {
            *art = Art { song: id.clone(), ..Art::default() };
        }
        // The cover often follows a moment after the name, and for that moment it is still the one before.
        art.looks = art.looks.saturating_add(1);
        if matches!(art.looks, 2 | 6) || (art.cover.is_none() && art.looks < 40) {
            let bytes = about.Thumbnail().and_then(|picture| read(&picture)).unwrap_or_default();
            if bytes != art.bytes {
                art.cover = pictures::cover(&bytes).map(Arc::new);
                art.bytes = bytes;
            }
        }
        let info = session.GetPlaybackInfo()?;
        let can = info.Controls()?;
        let line = session.GetTimelineProperties()?;
        let start = line.StartTime()?;
        // SAFETY: only asks what time it is.
        let now = unsafe { GetSystemTimeAsFileTime() };
        let now = i64::from(now.dwHighDateTime) << 32 | i64::from(now.dwLowDateTime);
        let ago = ((now - line.LastUpdatedTime()?.UniversalTime) as f64 / TICKS).clamp(0.0, 86_400.0);
        Ok(Some(Song {
            raise: is(&app, "spotify.exe").then(|| "Spotify".to_string()),
            id,
            title,
            artist,
            cover: art.cover.clone(),
            playing: plays(session),
            position: between(start, line.Position()?),
            since: Instant::now().checked_sub(Duration::from_secs_f64(ago)).unwrap_or_else(Instant::now),
            duration: between(start, line.EndTime()?),
            toggles: can.IsPlayPauseToggleEnabled()? || if plays(session) { can.IsPauseEnabled()? } else { can.IsPlayEnabled()? },
            next: can.IsNextEnabled()?,
            previous: can.IsPreviousEnabled()?,
            seeks: can.IsPlaybackPositionEnabled()?,
            own: false,
        }))
    }

    fn between(from: TimeSpan, to: TimeSpan) -> f64 {
        ((to.Duration - from.Duration) as f64 / TICKS).max(0.0)
    }

    fn read(picture: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
        let stream = picture.OpenReadAsync()?.join()?;
        let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
        if size == 0 || size > 4_000_000 {
            return Ok(vec![]);
        }
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }
}

#[cfg(target_os = "macos")]
#[path = "mac/desk.rs"]
mod platform;

#[cfg(any(target_os = "macos", target_os = "linux", test))]
#[path = "mac/art.rs"]
mod art;

#[cfg(target_os = "macos")]
pub use platform::{refused, showing};

#[cfg(target_os = "linux")]
pub(crate) use platform::is as matches_program;
#[cfg(target_os = "linux")]
pub use platform::showing;
#[cfg(target_os = "linux")]
#[path = "linux/desk.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::{next_order, Order};
    use crate::playing::{Press, Song};
    pub fn run(inbox: &std::sync::mpsc::Receiver<Order>, tell: impl Fn(Option<&str>, Option<Song>)) {
        tell(None, None);
        while next_order(inbox).is_some() {}
    }
}

#[cfg(test)]
mod tests {
    use super::{is, Now};
    use crate::playing::Song;

    #[test]
    fn knows_an_app_by_either_name() {
        assert!(is("Spotify.exe", "spotify.exe") && is("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "spotify.exe"));
        assert!(!is("Chrome", "spotify.exe"));
    }

    #[test]
    fn forgets_the_song_of_an_app_nobody_asks_about() {
        let song = || Some(Song::own(1, String::new(), String::new(), None, true, [0.0, 1.0], false));
        let mut now = Now::default();
        now.answer(None, song());
        now.ask(Some("spotify.exe".into()));
        assert!(now.song.is_none());
        now.answer(None, song());
        assert!(now.song.is_none(), "a look that had begun before");
        now.answer(Some("spotify.exe"), song());
        now.ask(Some("spotify.exe".into()));
        assert!(now.song.is_some());
    }
}
