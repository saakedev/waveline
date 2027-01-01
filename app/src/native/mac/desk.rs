//! Which song is on, as its app says it to every other app on a Mac. Spotify and Music call out whenever the song
//! changes, stops or goes on, and nobody has to allow listening to that. The cover of a song in Spotify comes from
//! the address Spotify gives out for it. The buttons ask the app itself, and before the first of them the Mac asks
//! whoever sits in front of it.

use super::super::pictures;
use super::art::{picture, Art};
use super::{next_order, Order};
use crate::playing::{Press, Song};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, AnyThread};
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::{
    NSDictionary, NSDistributedNotificationCenter, NSNotification, NSNotificationSuspensionBehavior, NSNumber, NSObject, NSObjectProtocol, NSString,
};
use std::process::Command;
use std::sync::mpsc::Receiver;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// An app that says what it plays: the name people and the ear know it by, the one the Mac knows it by, and what it
/// calls out.
struct App {
    name: &'static str,
    id: &'static str,
    calls: &'static str,
}

const APPS: [App; 2] = [
    App { name: "Spotify", id: "com.spotify.client", calls: "com.spotify.client.PlaybackStateChanged" },
    App { name: "Music", id: "com.apple.Music", calls: "com.apple.Music.playerInfo" },
];

/// How often it is looked whether an app that said something is still there. One that is closed says nothing more.
const THERE: Duration = Duration::from_secs(3);

/// What an app last said.
#[derive(Clone)]
struct Said {
    title: String,
    artist: String,
    album: String,
    /// What Spotify calls the song, such as `spotify:track:…`.
    track: String,
    playing: bool,
    /// Where in the song it was, in seconds. Music never says.
    position: Option<f64>,
    duration: f64,
    when: Instant,
}

static SAID: Mutex<[Option<Said>; 2]> = Mutex::new([None, None]);
static ART: LazyLock<Mutex<Art>> = LazyLock::new(Mutex::default);

fn art() -> MutexGuard<'static, Art> {
    ART.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The player decides this, even when Spotify keeps announcing songs in the background.
pub fn showing(id: Option<&str>) {
    art().show(id);
}

/// The app whose buttons the Mac did not let Waveline press.
static REFUSED: Mutex<Option<&'static str>> = Mutex::new(None);

/// The app that would not be asked, once.
pub fn refused() -> Option<&'static str> {
    REFUSED.lock().unwrap_or_else(PoisonError::into_inner).take()
}

pub fn run(inbox: &Receiver<Order>, tell: impl Fn(Option<&str>, Option<Song>)) {
    listen();
    let mut shown: Option<(&'static App, String)> = None;
    let (mut only, mut looked) = (None, Instant::now());
    while let Some(order) = next_order(inbox) {
        if let Some((Press::Only(program), _)) = order {
            only = program;
            shown = None;
            continue;
        }
        if looked.elapsed() > THERE {
            looked = Instant::now();
            forget_the_closed();
        }
        let now = choose(only.as_deref());
        if let (Some((order, id)), Some((app, last))) = (&order, shown.take()) {
            if *id == last {
                pass_on(order, app);
            }
        }
        shown = None;
        tell(
            only.as_deref(),
            now.map(|(app, said)| {
                let id = [app.name, &said.track, &said.title, &said.artist, &said.album].join("\n");
                if app.id == "com.spotify.client" && art().ask(&id) {
                    fetch(&id, &said.track);
                }
                let cover = art().for_song(&id);
                shown = Some((app, id.clone()));
                Song {
                    raise: Some(app.name.into()),
                    id,
                    title: said.title,
                    artist: said.artist,
                    cover,
                    playing: said.playing,
                    position: said.position.unwrap_or(0.0),
                    since: said.when,
                    // Without a place in the song none is shown, rather than a wrong one.
                    duration: if said.position.is_some() { said.duration } else { 0.0 },
                    toggles: true,
                    next: true,
                    previous: true,
                    seeks: said.position.is_some(),
                    own: false,
                }
            }),
        );
    }
}

define_class!(
    // SAFETY: an object without anything of its own has nothing that could go wrong when it is made or let go.
    #[unsafe(super(NSObject))]
    #[name = "WavelineListens"]
    struct Listens;

    impl Listens {
        /// An app called out what it plays. Only what the note says is read, and kept where any thread may look.
        #[unsafe(method(said:))]
        fn said(&self, note: &NSNotification) {
            let name = note.name().to_string();
            let Some(which) = APPS.iter().position(|app| app.calls == name) else { return };
            let said = note.userInfo().and_then(|about| read(&about));
            SAID.lock().unwrap_or_else(PoisonError::into_inner)[which] = said;
        }
    }

    unsafe impl NSObjectProtocol for Listens {}
);

/// From now on what the apps call out is kept. The Mac brings it where the windows are looked after, whoever asked.
fn listen() {
    let center = NSDistributedNotificationCenter::defaultCenter();
    // SAFETY: made the way every such object is.
    let listens: Retained<Listens> = unsafe { msg_send![Listens::alloc(), init] };
    for app in &APPS {
        // A Mac keeps such calls back from an app that is not in front, until it is in front again. Waveline is
        // looked at while the next song is picked somewhere else, so it asks for every call at once.
        // SAFETY: the one who listens has what is called, and is never let go.
        unsafe {
            center.addObserver_selector_name_object_suspensionBehavior(
                &listens,
                sel!(said:),
                Some(&NSString::from_str(app.calls)),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
        }
    }
    // It listens for as long as Waveline runs.
    std::mem::forget(listens);
}

/// What an app said, in its own words: `Name`, `Artist`, `Player State` and so on. Nothing when it has stopped.
fn read(about: &NSDictionary) -> Option<Said> {
    let of = |key: &str| -> Option<objc2::rc::Retained<AnyObject>> {
        let key = NSString::from_str(key);
        let key: &AnyObject = &key;
        about.objectForKey(key)
    };
    let text = |key: &str| of(key).and_then(|value| value.downcast_ref::<NSString>().map(ToString::to_string)).unwrap_or_default();
    let number = |key: &str| {
        let value = of(key)?;
        value.downcast_ref::<NSNumber>().map(NSNumber::doubleValue).or_else(|| value.downcast_ref::<NSString>()?.to_string().parse().ok())
    };
    let (state, title) = (text("Player State"), text("Name"));
    if state == "Stopped" || title.is_empty() {
        return None;
    }
    Some(Said {
        title,
        artist: text("Artist"),
        album: text("Album"),
        track: text("Track ID"),
        playing: state == "Playing",
        position: number("Playback Position"),
        // Both count in thousandths of a second, under different names.
        duration: number("Duration").or_else(|| number("Total Time")).unwrap_or(0.0) / 1000.0,
        when: Instant::now(),
    })
}

/// An app that was closed without a word plays nothing any more.
fn forget_the_closed() {
    let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    for (app, said) in APPS.iter().zip(said.iter_mut()) {
        if said.is_some() && NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(app.id)).is_empty() {
            *said = None;
        }
    }
}

/// The one that plays; of two, the one that spoke last.
fn choose(only: Option<&str>) -> Option<(&'static App, Said)> {
    let said = SAID.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let all = APPS.iter().zip(said).filter_map(|(app, said)| Some((app, said?)));
    all.filter(|(app, _)| only.is_none_or(|only| only == app.name))
        .max_by_key(|(_, said)| (said.playing, !said.track.starts_with("spotify:episode:"), said.when))
}

/// A button for the other app. The Mac may first ask whether Waveline may press it, and waits for the answer; the
/// songs go on meanwhile.
fn pass_on(order: &Press, app: &'static App) {
    let ask = match order {
        Press::Raise => "activate".into(),
        Press::Toggle => "playpause".to_string(),
        Press::Next => "next track".into(),
        Press::Previous => "previous track".into(),
        Press::Seek(to) => format!("set player position to {to:.1}"),
        Press::Play(true) => "play".into(),
        Press::Play(false) => "pause".into(),
        Press::Only(_) => return,
    };
    let script = format!("tell application id \"{}\" to {ask}", app.id);
    let _ = std::thread::Builder::new().name("asking".into()).spawn(move || {
        let answer = Command::new("/usr/bin/osascript").args(["-e", &script]).output();
        // That number is the Mac's word for: its owner said no.
        if answer.is_ok_and(|answer| String::from_utf8_lossy(&answer.stderr).contains("-1743")) {
            *REFUSED.lock().unwrap_or_else(PoisonError::into_inner) = Some(app.name);
        }
    });
}

/// Looks for the cover of a song away from everything else, because the answer takes a moment. Only Spotify gives an
/// address to ask at; the cover of a song in Music stays with Music.
fn fetch(id: &str, track: &str) {
    let (id, track) = (id.to_string(), track.to_string());
    let _ = std::thread::Builder::new().name("cover".into()).spawn(move || {
        let cover = picture(&track, |address| {
            if !art().showing(&id) {
                return None;
            }
            // Ignore local curl settings and URL expansion. Never follow a redirect off the checked address.
            let got = Command::new("/usr/bin/curl")
                .args(["-q", "-gsf", "--proto", "=https", "--max-time", "8", "--max-filesize", "4000000", "--", address])
                .output()
                .ok()?;
            got.status.success().then_some(got.stdout)
        })
        .and_then(|bytes| pictures::cover(&bytes));
        #[cfg(feature = "rehearsal")]
        println!("the cover of {track}: {}", cover.as_ref().map_or("none".to_string(), |cover| format!("{} bytes", cover.dots.len())));
        if let Some(cover) = cover {
            art().finish(&id, cover);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::art::known;
    use super::{read, Said};
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString};

    enum Is<'a> {
        Words(&'a str),
        Number(f64),
    }

    /// What comes of an app calling this out.
    fn hear(about: &[(&str, Is)]) -> Option<Said> {
        let keys: Vec<Retained<NSString>> = about.iter().map(|(key, _)| NSString::from_str(key)).collect();
        let values = about.iter().map(|(_, value)| match value {
            // SAFETY: both are things, which is all that is said of them from here on.
            Is::Words(words) => unsafe { Retained::cast_unchecked::<AnyObject>(NSString::from_str(words)) },
            Is::Number(number) => unsafe { Retained::cast_unchecked::<AnyObject>(NSNumber::new_f64(*number)) },
        });
        let values: Vec<Retained<AnyObject>> = values.collect();
        let keys: Vec<&NSString> = keys.iter().map(|key| &**key).collect();
        let values: Vec<&AnyObject> = values.iter().map(|value| &**value).collect();
        let all = NSDictionary::from_slices(&keys, &values);
        // SAFETY: the same list, read without saying what its names are made of.
        read(unsafe { &*(&raw const *all).cast::<NSDictionary>() })
    }

    #[test]
    fn reads_what_spotify_calls_out() {
        let said = hear(&[
            ("Player State", Is::Words("Playing")),
            ("Name", Is::Words("A song")),
            ("Artist", Is::Words("Somebody")),
            ("Album", Is::Words("An album")),
            ("Track ID", Is::Words("spotify:track:11dFghVXANMlKmJXsNCbNl")),
            ("Duration", Is::Number(212_000.0)),
            ("Playback Position", Is::Number(12.5)),
        ])
        .expect("a song");
        assert_eq!((said.title.as_str(), said.artist.as_str(), said.album.as_str()), ("A song", "Somebody", "An album"));
        assert!(said.playing && known(&said.track));
        assert_eq!((said.position, said.duration), (Some(12.5), 212.0));
    }

    #[test]
    fn reads_what_music_calls_out() {
        let said = hear(&[
            ("Player State", Is::Words("Paused")),
            ("Name", Is::Words("A song")),
            ("Artist", Is::Words("Somebody")),
            ("Total Time", Is::Number(215_000.0)),
        ]);
        let said = said.expect("a song");
        // Music does not say where in the song it is.
        assert!(!said.playing && said.position.is_none() && said.track.is_empty());
        assert_eq!(said.duration, 215.0);
    }

    #[test]
    fn a_place_written_as_words_counts_too() {
        let said = hear(&[("Player State", Is::Words("Playing")), ("Name", Is::Words("A song")), ("Playback Position", Is::Words("3.25"))]);
        assert_eq!(said.expect("a song").position, Some(3.25));
    }

    #[test]
    fn nothing_is_on_once_an_app_has_stopped() {
        assert!(hear(&[("Player State", Is::Words("Stopped")), ("Name", Is::Words("A song"))]).is_none());
        assert!(hear(&[("Player State", Is::Words("Playing"))]).is_none());
    }

    #[test]
    fn only_asks_about_songs_spotify_named() {
        assert!(known("spotify:track:6rqhFgbbKwnb9MLmUQDhG6") && known("spotify:episode:512ojhOuo1ktJprKbVcKyQ"));
        assert!(!known("spotify:local:Somebody:Some+album:A+song:215"));
        assert!(!known("spotify:track:") && !known("spotify:track:abc&url=elsewhere") && !known(""));
    }
}
