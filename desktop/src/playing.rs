//! Which song is on, as Windows knows it: the same title, cover and buttons that show next to the volume slider,
//! whichever app plays it.

use serde::Serialize;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

const LOOK: Duration = Duration::from_millis(300);

#[derive(Clone, Default, PartialEq, Serialize)]
pub struct Song {
    app: String,
    title: String,
    artist: String,
    album: String,
    /// The cover as a `data:` address.
    art: String,
    playing: bool,
    /// Where it was, in seconds, at the moment `at` (milliseconds since 1970).
    position: f64,
    duration: f64,
    at: i64,
    toggles: bool,
    next: bool,
    previous: bool,
    seeks: bool,
}

pub enum Press {
    Toggle,
    Next,
    Previous,
    Seek(f64),
}

#[derive(Default)]
pub struct Buttons {
    orders: Mutex<Option<Sender<Press>>>,
    now: Mutex<Option<Song>>,
}

/// Presses a button of the app that plays.
#[tauri::command]
pub fn press(what: String, seconds: Option<f64>, buttons: State<'_, Buttons>) {
    let order = match (what.as_str(), seconds) {
        ("toggle", _) => Press::Toggle,
        ("next", _) => Press::Next,
        ("previous", _) => Press::Previous,
        ("seek", Some(to)) if to.is_finite() && to >= 0.0 => Press::Seek(to),
        _ => return,
    };
    if let Some(orders) = buttons.orders.lock().ok().as_ref().and_then(|orders| orders.as_ref()) {
        let _ = orders.send(order);
    }
}

#[tauri::command]
pub fn now_playing(buttons: State<'_, Buttons>) -> Option<Song> {
    buttons.now.lock().ok()?.clone()
}

/// Looks a few times a second and tells the page when something changed.
pub fn watch(app: AppHandle) {
    let (orders, inbox) = std::sync::mpsc::channel();
    if let Ok(mut place) = app.state::<Buttons>().orders.lock() {
        *place = Some(orders);
    }
    let _ = std::thread::Builder::new().name("playing".into()).spawn(move || {
        platform::run(&inbox, |song| {
            let buttons = app.state::<Buttons>();
            let Ok(mut now) = buttons.now.lock() else { return };
            if *now != song {
                now.clone_from(&song);
                drop(now);
                let _ = app.emit_to("main", "playing", song);
            }
        });
    });
}

/// Waits for the next look, or for a button. None means the app is closing.
fn next_order(inbox: &Receiver<Press>) -> Option<Option<Press>> {
    match inbox.recv_timeout(LOOK) {
        Ok(order) => Some(Some(order)),
        Err(RecvTimeoutError::Timeout) => Some(None),
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

#[cfg(windows)]
mod platform {
    use super::{next_order, Press, Song};
    use base64::Engine;
    use std::sync::mpsc::Receiver;
    use windows::core::Result;
    use windows::Foundation::TimeSpan;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    /// Windows counts in tenths of a microsecond, and its dates from 1601.
    const TICKS: f64 = 1e7;
    const TO_1970: i64 = 116_444_736_000_000_000;

    #[derive(Default)]
    struct Cover {
        song: String,
        art: String,
        looks: u32,
    }

    pub fn run(inbox: &Receiver<Press>, tell: impl Fn(Option<Song>)) {
        // SAFETY: once, at the start of a thread that lives as long as the app.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Ok(manager) = Manager::RequestAsync().and_then(|asked| asked.join()) else { return };
        let mut cover = Cover::default();
        while let Some(order) = next_order(inbox) {
            let session = choose(&manager);
            if let (Some(order), Some(session)) = (&order, &session) {
                let _ = pass_on(order, session);
            }
            tell(session.and_then(|session| look(&session, &mut cover).ok().flatten()));
        }
    }

    fn pass_on(order: &Press, session: &Session) -> Result<bool> {
        match order {
            Press::Toggle => session.TryTogglePlayPauseAsync(),
            Press::Next => session.TrySkipNextAsync(),
            Press::Previous => session.TrySkipPreviousAsync(),
            Press::Seek(to) => session.TryChangePlaybackPositionAsync((to * TICKS) as i64),
        }?
        .join()
    }

    fn plays(session: &Session) -> bool {
        session.GetPlaybackInfo().and_then(|info| info.PlaybackStatus()).is_ok_and(|status| status == Status::Playing)
    }

    /// Songs played in Waveline itself are known already.
    fn is_own(session: &Session) -> bool {
        session.SourceAppUserModelId().is_ok_and(|id| id.to_string_lossy().to_lowercase().contains("waveline"))
    }

    /// The one that plays; if several do or none does, the one Windows itself shows.
    fn choose(manager: &Manager) -> Option<Session> {
        let shown = manager.GetCurrentSession().ok().filter(|session| !is_own(session));
        if shown.as_ref().is_some_and(plays) {
            return shown;
        }
        let others: Vec<Session> = manager.GetSessions().map(|all| all.into_iter().filter(|session| !is_own(session)).collect()).unwrap_or_default();
        others.iter().find(|session| plays(session)).cloned().or(shown).or_else(|| others.into_iter().next())
    }

    fn look(session: &Session, cover: &mut Cover) -> Result<Option<Song>> {
        let about = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = about.Title()?.to_string_lossy();
        if title.is_empty() {
            return Ok(None);
        }
        let app = session.SourceAppUserModelId()?.to_string_lossy();
        let artist = about.Artist().unwrap_or_default().to_string_lossy();
        let album = about.AlbumTitle().unwrap_or_default().to_string_lossy();
        let song = [app.as_str(), &title, &artist, &album].join("\n");
        if cover.song != song {
            *cover = Cover { song, ..Cover::default() };
        }
        // The cover often follows a moment after the name, and for that moment it is still the one before.
        cover.looks = cover.looks.saturating_add(1);
        if matches!(cover.looks, 2 | 6) || (cover.art.is_empty() && cover.looks < 40) {
            if let Ok(picture) = about.Thumbnail() {
                cover.art = read(&picture).unwrap_or_default();
            }
        }
        let info = session.GetPlaybackInfo()?;
        let can = info.Controls()?;
        let line = session.GetTimelineProperties()?;
        let start = line.StartTime()?;
        Ok(Some(Song {
            app,
            title,
            artist,
            album,
            art: cover.art.clone(),
            playing: plays(session),
            position: between(start, line.Position()?),
            duration: between(start, line.EndTime()?),
            at: (line.LastUpdatedTime()?.UniversalTime - TO_1970) / 10_000,
            toggles: can.IsPlayPauseToggleEnabled()? || can.IsPlayEnabled()? || can.IsPauseEnabled()?,
            next: can.IsNextEnabled()?,
            previous: can.IsPreviousEnabled()?,
            seeks: can.IsPlaybackPositionEnabled()?,
        }))
    }

    fn between(from: TimeSpan, to: TimeSpan) -> f64 {
        ((to.Duration - from.Duration) as f64 / TICKS).max(0.0)
    }

    fn read(picture: &IRandomAccessStreamReference) -> Result<String> {
        let stream = picture.OpenReadAsync()?.join()?;
        let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
        if size == 0 || size > 4_000_000 {
            return Ok(String::new());
        }
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        let kind = match bytes[0] {
            0x89 => "png",
            0x47 => "gif",
            0x42 => "bmp",
            0x52 => "webp",
            _ => "jpeg",
        };
        Ok(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{next_order, Press, Song};
    pub fn run(inbox: &std::sync::mpsc::Receiver<Press>, tell: impl Fn(Option<Song>)) {
        tell(None);
        while next_order(inbox).is_some() {}
    }
}
