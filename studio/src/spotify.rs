//! What Spotify says, put in order: songs, lists, and what plays where. Nothing here asks Spotify anything.

use serde_json::Value;

/// A pause between two looks while something plays, while nothing does, and while nobody sees it, in milliseconds.
const PLAYING: f64 = 3_000.0;
const PAUSED: f64 = 10_000.0;
const HIDDEN: f64 = 15_000.0;
/// The longest pause after things went wrong.
const LONGEST: f64 = 60_000.0;
/// So long after the end of a song the next one can be seen.
const AFTER: f64 = 250.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub id: String,
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Where its cover is, large and small.
    pub art: String,
    pub small: String,
    /// Its page at Spotify.
    pub url: String,
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "context",
            Self::One => "track",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// What music comes out of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// From 0 to 1, if it can be set from here.
    pub volume: Option<f64>,
    restricted: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    pub toggle: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
    pub shuffle: bool,
    pub repeat: bool,
}

/// Something with songs in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Playlist,
    Album,
    /// The liked songs, which have no address of their own.
    Saved,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub kind: Kind,
    pub id: String,
    pub uri: String,
    pub title: String,
    pub by: String,
    pub art: String,
    pub count: u32,
}

/// Why something did not work, in the order in which it matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Cancelled,
    Mismatch,
    NotInvited,
    Premium,
    SignedOut,
    Quota,
    Offline,
    Busy,
    /// Only its player on this page has these.
    Unsupported,
    Song,
}

/// What an answer that was not a good one means. `known` says whether Spotify has ever answered this account.
pub fn judge(status: u16, reason: &str, known: bool) -> Option<Problem> {
    match status {
        _ if reason == "QUOTA_EXCEEDED" => Some(Problem::Quota),
        _ if reason == "invalid_grant" => Some(Problem::SignedOut),
        401 => Some(Problem::SignedOut),
        403 if known || reason == "PREMIUM_REQUIRED" => Some(Problem::Premium),
        403 => Some(Problem::NotInvited),
        429 => Some(Problem::Busy),
        0 | 500.. => Some(Problem::Offline),
        _ => None,
    }
}

fn text(from: &Value) -> String {
    from.as_str().unwrap_or_default().to_string()
}

fn items(from: &Value) -> &[Value] {
    from.as_array().map_or(&[], Vec::as_slice)
}

fn names(from: &Value) -> String {
    items(from).iter().filter_map(|one| one["name"].as_str()).filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", ")
}

/// Whether a picture lies where Spotify keeps its pictures. Nothing else is ever fetched.
pub fn trusted_picture(url: &str) -> bool {
    ["i.scdn.co", "mosaic.scdn.co", "image-cdn-ak.spotifycdn.com", "image-cdn-fa.spotifycdn.com"]
        .iter()
        .any(|host| url.strip_prefix("https://").and_then(|rest| rest.strip_prefix(host)).is_some_and(|rest| rest.starts_with('/')))
}

/// The smallest picture that is at least so wide, or else the largest there is.
fn art(images: &Value, wide: u64) -> String {
    let mut all: Vec<(u64, &str)> = items(images)
        .iter()
        .filter_map(|image| Some((image["width"].as_u64().unwrap_or(300), image["url"].as_str().filter(|url| trusted_picture(url))?)))
        .collect();
    all.sort_unstable();
    all.iter().find(|(width, _)| *width >= wide).or(all.last()).map_or_else(String::new, |(_, url)| (*url).to_string())
}

fn is_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|letter| letter.is_ascii_alphanumeric())
}

/// The page of a song or a list, if that is what an address leads to.
fn page(url: &str) -> String {
    let parts: Vec<&str> = url.strip_prefix("https://open.spotify.com/").unwrap_or_default().split(['/', '?']).collect();
    match parts.as_slice() {
        [kind @ ("track" | "episode" | "album" | "playlist"), id, ..] if is_id(id) => format!("https://open.spotify.com/{kind}/{id}"),
        _ => String::new(),
    }
}

/// The song somebody pasted a link of.
pub fn link(words: &str) -> Option<String> {
    let at = words.find("open.spotify.com/").map(|at| at + 17).or_else(|| words.find("spotify:").map(|at| at + 8))?;
    let mut parts = words[at..].split(['/', ':', '?', ' ', '\n']).filter(|part| !part.starts_with("intl-"));
    let (kind, id) = (parts.next()?, parts.next()?);
    (matches!(kind, "track" | "episode") && is_id(id)).then(|| format!("spotify:{kind}:{id}"))
}

impl Track {
    pub fn read(raw: &Value) -> Option<Self> {
        let (id, uri, title) = (text(&raw["id"]), text(&raw["uri"]), text(&raw["name"]));
        if id.is_empty() && uri.is_empty() && title.is_empty() {
            return None;
        }
        // An episode belongs to a show, a song to an album and to whoever sings it.
        let (artist, album) = if raw["type"] == "episode" {
            (text(&raw["show"]["name"]), text(&raw["show"]["name"]))
        } else {
            (names(&raw["artists"]), text(&raw["album"]["name"]))
        };
        let images = [&raw["album"]["images"], &raw["images"], &raw["show"]["images"]].into_iter().find(|images| images.is_array()).unwrap_or(&Value::Null);
        Some(Self {
            id,
            uri,
            title,
            artist,
            album,
            art: art(images, 300),
            small: art(images, 64),
            url: page(raw["external_urls"]["spotify"].as_str().unwrap_or_default()),
            seconds: raw["duration_ms"].as_f64().unwrap_or(0.0).max(0.0) / 1000.0,
        })
    }

    /// One out of a list, unless it can't be played.
    fn playable(raw: &Value) -> Option<Self> {
        let blocked = raw["is_playable"] == false || raw["is_local"] == true;
        Self::read(raw).filter(|track| !blocked && track.uri.starts_with("spotify:"))
    }

    fn key(&self) -> &str {
        [&self.uri, &self.id, &self.title].into_iter().find(|key| !key.is_empty()).map_or("", |key| key)
    }
}

impl Shelf {
    pub fn saved() -> Self {
        Self { kind: Kind::Saved, id: "saved".into(), uri: String::new(), title: "Liked Songs".into(), by: String::new(), art: String::new(), count: 0 }
    }

    pub fn read(raw: &Value, kind: Kind) -> Option<Self> {
        let (id, uri) = (raw["id"].as_str().filter(|id| is_id(id))?, raw["uri"].as_str()?);
        let count = [&raw["items"]["total"], &raw["tracks"]["total"], &raw["total_tracks"]].into_iter().find_map(Value::as_u64);
        Some(Self {
            kind,
            id: id.into(),
            uri: uri.into(),
            title: raw["name"].as_str().filter(|name| !name.is_empty()).unwrap_or("Untitled").into(),
            by: if kind == Kind::Album { names(&raw["artists"]) } else { text(&raw["owner"]["display_name"]) },
            art: art(&raw["images"], 160),
            count: count.unwrap_or(0) as u32,
        })
    }

    /// Where its songs are, starting with this one.
    pub fn path(&self, from: u32) -> String {
        match self.kind {
            Kind::Saved => format!("/me/tracks?limit=50&offset={from}"),
            Kind::Album => format!("/albums/{}/tracks?limit=50&offset={from}", self.id),
            Kind::Playlist => format!("/playlists/{}/items?limit=100&offset={from}", self.id),
        }
    }

    pub fn songs(&self, said: &Value, from: u32) -> Page<Track> {
        Page::read(said, from, |raw| match self.kind {
            // The songs of an album don't say which album that is.
            Kind::Album => Track::playable(raw).map(|track| Track { album: self.title.clone(), art: self.art.clone(), small: self.art.clone(), ..track }),
            _ => [&raw["item"], &raw["track"]].into_iter().find_map(Track::playable),
        })
    }
}

/// A part of a longer list, and where the next one starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<u32>,
}

impl<T> Page<T> {
    pub fn read(said: &Value, from: u32, read: impl Fn(&Value) -> Option<T>) -> Self {
        let all = items(&said["items"]);
        let next = (said["next"].is_string() && !all.is_empty()).then(|| from + all.len() as u32);
        Self { items: all.iter().filter_map(read).collect(), next }
    }
}

/// What a search found.
pub fn found(said: &Value) -> (Vec<Track>, Vec<Shelf>) {
    let shelves = |part: &str, kind| Page::read(&said[part], 0, |raw| Shelf::read(raw, kind)).items.into_iter().take(4);
    (Page::read(&said["tracks"], 0, Track::playable).items, shelves("albums", Kind::Album).chain(shelves("playlists", Kind::Playlist)).collect())
}

/// Spotify fills a short queue up by saying it again and again, and may begin with the song that is on.
fn unrepeated(mut queue: Vec<Track>, now: Option<&Track>) -> Vec<Track> {
    let keys: Vec<String> = queue.iter().map(|track| track.key().to_string()).collect();
    let now = now.map_or("", Track::key);
    let again = |start: usize, period: usize| (start + period..keys.len()).all(|i| !keys[i].is_empty() && keys[i] == keys[start + (i - start) % period]);
    'cut: for start in 0..keys.len() {
        let rest = keys.len() - start;
        for period in 1..rest {
            let whole = period <= rest / 2 && (period > 1 || rest >= 3);
            // The last round may be cut short, which only counts when it is likely to be one.
            let short =
                period >= 2 && rest - period >= 2 && (keys.len() >= 10 || (!now.is_empty() && keys[start..start + period].iter().any(|key| key == now)));
            if (whole || short) && again(start, period) {
                queue.truncate(start + period);
                break 'cut;
            }
        }
    }
    let is_now = |track: &Track| !now.is_empty() && track.key() == now;
    while queue.first().is_some_and(is_now) {
        queue.remove(0);
    }
    while queue.last().is_some_and(is_now) {
        queue.pop();
    }
    queue
}

/// How often each thing was changed from here. An answer that was asked for before such a change is out of date.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turns {
    play: u32,
    seek: u32,
    volume: u32,
    order: u32,
}

/// What plays, as far as Spotify said and as somebody has just asked for. Times are in milliseconds.
#[derive(Clone, Debug, Default)]
pub struct Playing {
    pub track: Option<Track>,
    pub on: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub device: Option<Device>,
    pub can: Can,
    pub queue: Vec<Track>,
    at: f64,
    since: f64,
    turns: Turns,
    /// The song whose end has been waited for.
    ended: String,
}

impl Playing {
    pub fn position(&self, now: f64) -> f64 {
        let Some(track) = &self.track else { return 0.0 };
        let at = self.at + if self.on { (now - self.since).max(0.0) / 1000.0 } else { 0.0 };
        if track.seconds > 0.0 {
            at.min(track.seconds)
        } else {
            at
        }
    }

    pub fn turns(&self) -> Turns {
        self.turns
    }

    /// Takes in what `/me/player` said to a question that was asked at `asked`. Says whether another song is on.
    pub fn look(&mut self, said: &Value, asked: Turns, now: f64) -> bool {
        if !said.is_object() {
            let same = asked.play == self.turns.play;
            *self = Self { turns: self.turns, on: self.on && !same, ..Self::default() };
            return false;
        }
        let device = &said["device"];
        let volume = device["volume_percent"].as_f64().filter(|_| device["supports_volume"] == true).map(|volume| (volume / 100.0).clamp(0.0, 1.0));
        let device = (device["is_active"] == true).then(|| Device {
            id: text(&device["id"]),
            name: text(&device["name"]),
            volume: if asked.volume == self.turns.volume { volume } else { self.device.as_ref().and_then(|device| device.volume) },
            restricted: device["is_restricted"] == true,
        });
        let may = |what: &str| said["actions"]["disallows"][what] != true;
        self.can = if device.as_ref().is_some_and(|device| !device.id.is_empty() && !device.restricted) {
            Can {
                toggle: may("resuming") || may("pausing"),
                next: may("skipping_next"),
                previous: may("skipping_prev"),
                seek: may("seeking"),
                shuffle: may("toggling_shuffle"),
                repeat: may("toggling_repeat_context") || may("toggling_repeat_track"),
            }
        } else {
            Can::default()
        };
        self.device = device;
        let here = self.position(now);
        if asked.play == self.turns.play {
            self.on = said["is_playing"] == true;
        }
        if asked.order == self.turns.order {
            self.shuffle = said["shuffle_state"] == true;
            self.repeat = match said["repeat_state"].as_str() {
                Some("track") => Repeat::One,
                Some("context") => Repeat::All,
                _ => Repeat::Off,
            };
        }
        let track = Track::read(&said["item"]);
        let other = track.as_ref().map(Track::key) != self.track.as_ref().map(Track::key);
        self.track = track;
        if asked.seek == self.turns.seek || other {
            let there = said["progress_ms"].as_f64().unwrap_or(0.0).max(0.0) / 1000.0;
            // The answer took a moment. A clock that runs on is better than one that jumps back a little.
            self.at = if !other && there < here && here - there < 1.0 { here } else { there };
            self.since = now;
        }
        if other {
            self.ended.clear();
        }
        other
    }

    pub fn line_up(&mut self, said: &Value) {
        let now = Track::read(&said["currently_playing"]).or_else(|| self.track.clone());
        self.queue = unrepeated(items(&said["queue"]).iter().filter_map(Track::read).collect(), now.as_ref());
    }

    // What somebody has just asked for shows at once. If Spotify refuses, the next look puts it right.

    pub fn play(&mut self, on: bool, now: f64) {
        (self.at, self.since) = (self.position(now), now);
        self.on = on;
        self.turns.play += 1;
    }

    pub fn seek(&mut self, to: f64, now: f64) {
        let end = self.track.as_ref().map_or(0.0, |track| track.seconds);
        (self.at, self.since) = (to.clamp(0.0, end), now);
        self.turns.seek += 1;
    }

    pub fn next(&mut self, now: f64) {
        if !self.queue.is_empty() {
            self.track = Some(self.queue.remove(0));
        }
        self.seek(0.0, now);
        self.turns.play += 1;
    }

    pub fn loud(&mut self, volume: f64) {
        if let Some(device) = &mut self.device {
            device.volume = device.volume.map(|_| volume);
        }
        self.turns.volume += 1;
    }

    pub fn order(&mut self, shuffle: bool, repeat: Repeat) {
        (self.shuffle, self.repeat) = (shuffle, repeat);
        self.turns.order += 1;
    }

    /// How long to wait before looking again. `failed` counts how often it went wrong in a row.
    pub fn pause(&mut self, now: f64, seen: bool, failed: u32) -> f64 {
        let usual = match () {
            () if !seen => HIDDEN,
            () if self.on => PLAYING,
            () => PAUSED,
        };
        if failed > 0 {
            return (usual * f64::from(1u32 << failed.min(6))).min(LONGEST);
        }
        let Some(track) = self.track.as_ref().filter(|track| seen && self.on && track.seconds > 0.0) else { return usual };
        let left = (track.seconds - self.position(now)) * 1000.0 + AFTER;
        // The next song shows as soon as it starts, but a song that doesn't end isn't asked about over and over.
        if left < usual && self.ended != track.key() {
            if left <= AFTER * 2.0 {
                self.ended = track.key().to_string();
            }
            return left.max(AFTER);
        }
        usual
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn song(name: &str) -> Value {
        json!({ "id": name, "uri": format!("spotify:track:{name}"), "name": name, "type": "track", "duration_ms": 200_000, "artists": [{ "name": "One" }, { "name": "Two" }],
            "album": { "name": "Record", "images": [{ "url": "https://i.scdn.co/image/big", "width": 640 }, { "url": "https://i.scdn.co/image/mid", "width": 300 }, { "url": "https://i.scdn.co/image/low", "width": 64 }] } })
    }

    fn player(name: &str, at: u32) -> Value {
        json!({ "device": { "id": "d", "is_active": true, "name": "Phone", "supports_volume": true, "volume_percent": 40 }, "is_playing": true, "progress_ms": at,
            "shuffle_state": false, "repeat_state": "context", "item": song(name), "actions": { "disallows": { "skipping_prev": true } } })
    }

    #[test]
    fn reads_a_song() {
        let track = Track::read(&song("a")).unwrap();
        assert_eq!((track.artist.as_str(), track.album.as_str(), track.seconds), ("One, Two", "Record", 200.0));
        assert_eq!((track.art.as_str(), track.small.as_str()), ("https://i.scdn.co/image/mid", "https://i.scdn.co/image/low"));
        assert_eq!(Track::read(&json!({})), None);
    }

    #[test]
    fn fetches_pictures_from_spotify_only() {
        assert!(trusted_picture("https://i.scdn.co/image/x"));
        for url in ["http://i.scdn.co/x", "https://i.scdn.co.evil.test/x", "https://evil.test/i.scdn.co/", "https://i.scdn.co@evil.test/"] {
            assert!(!trusted_picture(url), "{url}");
        }
    }

    #[test]
    fn understands_links() {
        let id = "4uLU6hMCjMI75M1A2tKUQC";
        let song = Some(format!("spotify:track:{id}"));
        assert_eq!(link(&format!("https://open.spotify.com/track/{id}?si=abc")), song);
        assert_eq!(link(&format!("https://open.spotify.com/intl-de/track/{id}")), song);
        assert_eq!(link(&format!("spotify:track:{id}")), song);
        assert_eq!(link(&format!("https://open.spotify.com/album/{id}")), None);
        assert_eq!(link("https://open.spotify.com/track/short"), None);
        assert_eq!(link("hello"), None);
    }

    #[test]
    fn the_clock_runs_on_between_two_looks() {
        let mut playing = Playing::default();
        assert!(playing.look(&player("a", 10_000), playing.turns(), 0.0));
        assert_eq!(playing.position(2_000.0), 12.0);
        // A little behind is only the way the answer took.
        assert!(!playing.look(&player("a", 11_500), playing.turns(), 2_000.0));
        assert_eq!(playing.position(2_000.0), 12.0);
        // A lot behind is somebody who went back.
        playing.look(&player("a", 3_000), playing.turns(), 3_000.0);
        assert_eq!(playing.position(3_000.0), 3.0);
        assert_eq!(playing.position(9e9), 200.0);
    }

    #[test]
    fn an_old_answer_changes_nothing_that_was_asked_for_since() {
        let mut playing = Playing::default();
        playing.look(&player("a", 10_000), playing.turns(), 0.0);
        let asked = playing.turns();
        playing.play(false, 1_000.0);
        playing.seek(90.0, 1_000.0);
        playing.loud(0.9);
        playing.order(true, Repeat::One);
        playing.look(&player("a", 11_000), asked, 1_200.0);
        assert!(!playing.on && playing.shuffle && playing.repeat == Repeat::One);
        assert_eq!((playing.position(5_000.0), playing.device.as_ref().unwrap().volume), (90.0, Some(0.9)));
        // The next one counts again.
        playing.look(&player("a", 95_000), playing.turns(), 6_000.0);
        assert!(playing.on && !playing.shuffle && playing.repeat == Repeat::All);
        assert_eq!((playing.position(6_000.0), playing.device.as_ref().unwrap().volume), (95.0, Some(0.4)));
    }

    #[test]
    fn knows_what_may_be_pressed() {
        let mut playing = Playing::default();
        playing.look(&player("a", 0), playing.turns(), 0.0);
        assert!(playing.can.next && !playing.can.previous && playing.can.seek && playing.can.toggle);
        playing.look(&Value::Null, playing.turns(), 1.0);
        assert_eq!((playing.can, playing.track.clone(), playing.on), (Can::default(), None, false));
    }

    #[test]
    fn cuts_a_queue_that_goes_round() {
        let line = |words: &str| -> Vec<Track> { words.chars().map(|name| Track { uri: name.to_string(), ..Track::default() }).collect() };
        let said = |queue: Vec<Track>| -> String { queue.into_iter().map(|track| track.uri).collect() };
        let now = |name: &str| Some(Track { uri: name.into(), ..Track::default() });
        for (from, on, to) in [
            ("abc", "x", "abc"),
            ("abcabcabc", "x", "abc"),
            ("aaaa", "a", ""),
            ("aabc", "x", "aabc"),
            ("aa", "x", "aa"),
            ("bcabcab", "a", "bc"),
            ("abcdeabcdeab", "x", "abcde"),
            ("xabcabc", "x", "abc"),
        ] {
            assert_eq!(said(unrepeated(line(from), now(on).as_ref())), to, "{from}");
        }
    }

    #[test]
    fn looks_again_when_a_song_ends_but_not_forever() {
        let mut playing = Playing::default();
        assert_eq!(playing.pause(0.0, true, 0), PAUSED);
        playing.look(&player("a", 10_000), playing.turns(), 0.0);
        assert_eq!(playing.pause(0.0, true, 0), PLAYING);
        assert_eq!(playing.pause(0.0, false, 0), HIDDEN);
        assert_eq!(playing.pause(0.0, true, 2), PLAYING * 4.0);
        assert_eq!(playing.pause(0.0, true, 30), LONGEST);
        assert_eq!(playing.pause(189_000.0, true, 0), 1_250.0);
        assert_eq!(playing.pause(190_000.0, true, 0), AFTER);
        assert_eq!(playing.pause(190_250.0, true, 0), PLAYING);
    }

    #[test]
    fn says_what_went_wrong() {
        assert_eq!(judge(403, "", false), Some(Problem::NotInvited));
        assert_eq!(judge(403, "", true), Some(Problem::Premium));
        assert_eq!(judge(400, "invalid_grant", true), Some(Problem::SignedOut));
        assert_eq!(judge(429, "QUOTA_EXCEEDED", true), Some(Problem::Quota));
        assert_eq!(
            (judge(429, "", true), judge(0, "", true), judge(503, "", true), judge(404, "", true)),
            (Some(Problem::Busy), Some(Problem::Offline), Some(Problem::Offline), None)
        );
    }

    #[test]
    fn reads_lists() {
        let id = "37i9dQZF1DXcBWIGoYBM5M";
        let said = json!({ "items": [{ "id": id, "uri": format!("spotify:playlist:{id}"), "name": "Mine", "owner": { "display_name": "Me" }, "tracks": { "total": 12 } }, null, { "id": "bad" }], "next": "more" });
        let page = Page::read(&said, 50, |raw| Shelf::read(raw, Kind::Playlist));
        assert_eq!((page.items.len(), page.next, page.items[0].count, page.items[0].by.as_str()), (1, Some(53), 12, "Me"));
        let songs = json!({ "items": [{ "track": song("a") }, { "item": song("b") }, { "track": null }], "next": null });
        assert_eq!(page.items[0].songs(&songs, 0).items.len(), 2);
        assert!(page.items[0].path(100).ends_with("items?limit=100&offset=100"));
    }
}
