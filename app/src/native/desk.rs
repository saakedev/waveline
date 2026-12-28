//! Which song is on, as Windows knows it: the same title, cover and buttons that show next to the volume slider,
//! whichever app plays it.

use crate::playing::{Press, Song};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(300);

/// Looks a few times a second for as long as it is kept.
pub struct Desk {
    orders: Sender<Press>,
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
            return Song::made_up(&words);
        }
        self.now.lock().unwrap_or_else(PoisonError::into_inner).song.clone()
    }

    pub fn press(&self, what: Press) {
        // A test may look at what somebody is playing but never touch it.
        if cfg!(feature = "rehearsal") && !matches!(what, Press::Only(_)) {
            println!("pressed {what:?}");
            return;
        }
        if let Press::Only(only) = &what {
            self.now.lock().unwrap_or_else(PoisonError::into_inner).ask(only.clone());
        }
        let _ = self.orders.send(what);
    }
}

/// Waits for the next look, or for a button. None means the app is closing.
fn next_order(inbox: &Receiver<Press>) -> Option<Option<Press>> {
    next_order_within(inbox, LOOK)
}

fn next_order_within(inbox: &Receiver<Press>, wait: Duration) -> Option<Option<Press>> {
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
    use super::{is, next_order};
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

    pub fn run(inbox: &Receiver<Press>, tell: impl Fn(Option<&str>, Option<Song>)) {
        // SAFETY: once, at the start of a thread that lives as long as the app.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Ok(manager) = Manager::RequestAsync().and_then(|asked| asked.join()) else { return };
        let (mut art, mut only) = (Art::default(), None);
        while let Some(order) = next_order(inbox) {
            if let Some(Press::Only(program)) = order {
                only = program;
                continue;
            }
            let session = choose(&manager, only.as_deref());
            if let (Some(order), Some(session)) = (&order, &session) {
                let _ = pass_on(order, session);
            }
            tell(only.as_deref(), session.and_then(|session| look(&session, &mut art).ok().flatten()));
        }
    }

    fn pass_on(order: &Press, session: &Session) -> Result<bool> {
        match order {
            Press::Toggle => session.TryTogglePlayPauseAsync(),
            Press::Next => session.TrySkipNextAsync(),
            Press::Previous => session.TrySkipPreviousAsync(),
            Press::Seek(to) => session.TryChangePlaybackPositionAsync((to * TICKS) as i64),
            Press::Play(true) => session.TryPlayAsync(),
            Press::Play(false) => session.TryPauseAsync(),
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
        if shown.as_ref().is_some_and(plays) {
            return shown;
        }
        let others: Vec<Session> = manager.GetSessions().map(|all| all.into_iter().filter(fits).collect()).unwrap_or_default();
        others.iter().find(|session| plays(session)).cloned().or(shown).or_else(|| others.into_iter().next())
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
            id,
            title,
            artist,
            cover: art.cover.clone(),
            playing: plays(session),
            position: between(start, line.Position()?),
            since: Instant::now().checked_sub(Duration::from_secs_f64(ago)).unwrap_or_else(Instant::now),
            duration: between(start, line.EndTime()?),
            toggles: can.IsPlayPauseToggleEnabled()? || can.IsPlayEnabled()? || can.IsPauseEnabled()?,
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

#[cfg(any(target_os = "macos", test))]
#[path = "mac/art.rs"]
mod art;

#[cfg(target_os = "macos")]
pub use platform::{refused, showing};

#[cfg(target_os = "linux")]
#[path = "linux/desk.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::next_order;
    use crate::playing::{Press, Song};
    pub fn run(inbox: &std::sync::mpsc::Receiver<Press>, tell: impl Fn(Option<&str>, Option<Song>)) {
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
