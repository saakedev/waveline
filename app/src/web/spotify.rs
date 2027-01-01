//! Spotify on the page: logging in, what plays, choosing something, and its own player. Spotify keeps the sound of that
//! player to itself, so Waveline hears it the way it hears any tab: the browser is asked to share this one.
//!
//! Nobody has to log in. The login is kept in this browser, and goes to nobody but Spotify.

use super::js::{self, get, object};
use super::store;
use crate::playing::{Cover, Press, Song};
use js_sys::{Array, Function, Promise, Uint8Array};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use studio::spotify::{found, judge, link, Can, Page, Playing, Problem, Repeat, Shelf, Track, Turns};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{future_to_promise, spawn_local, JsFuture};
use web_sys::{Response, UrlSearchParams};
use web_time::Instant;

/// The Spotify app that signs people in. It is no secret: every login address shows it.
const APP: &str = "91fec693162a4e6e843e57affb2dc3b4";
/// Where that app sends people back to. Spotify turns them away anywhere else.
const HOMES: [&str; 2] = ["https://wavelineapp.com/", "https://studio.saake.dev/waveline/"];
const ACCOUNTS: &str = "https://accounts.spotify.com";
const API: &str = "https://api.spotify.com/v1";
const PLAYER: &str = "https://sdk.scdn.co/spotify-player.js";
/// What plays, and pressing its buttons; the player on this page, which also insists on seeing the account; and the
/// playlists and liked songs to choose from.
const SCOPES: &str = "user-read-playback-state user-modify-playback-state user-read-currently-playing streaming user-read-email user-read-private playlist-read-private user-library-read";
const LOGIN: &str = "waveline.spotify.pkce";
const TOKEN: &str = "spotify.refresh";
/// A login that took longer than this has to be started again, in milliseconds.
const LOGIN_ENDS: f64 = 600_000.0;
/// While a slider is dragged, Spotify hears about it only so often.
const EVERY: f64 = 250.0;
/// The queue is looked at only so often while the same song plays.
const QUEUE: f64 = 20_000.0;

/// What somebody chose.
#[derive(Clone)]
pub enum Pick {
    /// A list, beginning with one of its songs.
    Shelf(String, Option<String>),
    Songs(Vec<String>),
    /// What plays on another device, from where it is.
    Move,
}

#[derive(Default)]
struct State {
    on: bool,
    /// On the way to Spotify's own page.
    leaving: bool,
    problem: Option<Problem>,
    playing: Playing,
    token: Option<(String, f64)>,
    renewing: Option<Promise>,
    /// Counts the logins, so that an answer to an earlier one changes nothing.
    login: u32,
    /// Spotify has answered this account before.
    known: bool,
    /// Nothing is asked before then.
    rests: f64,
    failed: u32,
    looking: bool,
    looks: f64,
    lines_up: f64,
    /// What a slider was last dragged to.
    seek: Option<f64>,
    loud: Option<f64>,
    sending: bool,
    sent: f64,
    covers: HashMap<String, Option<Arc<Cover>>>,
    here: Here,
    pick: Option<Pick>,
    says: Vec<&'static str>,
    /// Goes up with everything that should be seen.
    news: u32,
}

/// Spotify's player on this page.
#[derive(Default)]
struct Here {
    player: Option<JsValue>,
    /// What Spotify calls it. Empty until it is ready.
    device: String,
    opening: Option<Promise>,
    volume: Option<f64>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<T>(run: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(run)
}

fn clock() -> f64 {
    js_sys::Date::now()
}

/// An answer that was not a good one.
struct Fault {
    status: u16,
    reason: String,
}

impl Fault {
    fn new(status: u16, reason: &str) -> Self {
        Self { status, reason: reason.into() }
    }
}

// ---------- Logging in ----------

/// This page's own address, which Spotify sends people back to.
pub fn home() -> String {
    let place = js::window().location();
    let whole = place.origin().unwrap_or_default() + &place.pathname().unwrap_or_default();
    whole[..=whole.rfind('/').unwrap_or(whole.len() - 1)].to_string()
}

fn is_app(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|letter| letter.is_ascii_hexdigit())
}

/// The Spotify app this browser was told to use, or the one Waveline has at its own address.
fn app() -> Option<String> {
    store::read("spotify.app").filter(|id| is_app(id)).or_else(|| HOMES.contains(&home().as_str()).then(|| APP.to_string()))
}

/// Takes another Spotify app, by its Client ID.
pub fn use_app(id: &str) -> bool {
    let good = is_app(id.trim());
    if good {
        store::write("spotify.app", id.trim());
        with(|state| state.news += 1);
    }
    good
}

/// Whether somebody can log in here.
pub fn ready() -> bool {
    app().is_some()
}

pub fn is_on() -> bool {
    with(|state| state.on)
}

pub fn problem() -> Option<Problem> {
    with(|state| state.problem)
}

pub fn news() -> u32 {
    with(|state| state.news)
}

/// What somebody should be told, once.
pub fn says() -> Vec<&'static str> {
    with(|state| std::mem::take(&mut state.says))
}

fn session() -> Option<web_sys::Storage> {
    js::window().session_storage().ok().flatten()
}

/// Text that can stand in an address.
fn plain(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let whole = three.iter().fold(0u32, |all, byte| (all << 8) | u32::from(*byte)) << (8 * (3 - three.len()));
        (0..=three.len()).for_each(|i| text.push(char::from(LETTERS[(whole >> (18 - 6 * i)) as usize & 63])));
    }
    text
}

fn secret() -> Result<String, JsValue> {
    let mut bytes = [0u8; 32];
    js::window().crypto()?.get_random_values_with_u8_array(&mut bytes)?;
    Ok(plain(&bytes))
}

/// Goes to Spotify's own page. The password is only ever typed there.
pub fn log_in() {
    with(|state| (state.leaving, state.problem, state.news) = (true, None, state.news + 1));
    spawn_local(async {
        if leave().await.is_err() {
            with(|state| (state.leaving, state.problem, state.news) = (false, Some(Problem::Offline), state.news + 1));
        }
    });
}

async fn leave() -> Result<(), JsValue> {
    let app = app().ok_or(JsValue::NULL)?;
    let (proof, name) = (secret()?, secret()?);
    let hash = JsFuture::from(js::window().crypto()?.subtle().digest_with_str_and_u8_array("SHA-256", proof.as_bytes())?).await?;
    let kept = json!({ "verifier": proof, "state": name, "clientId": app, "redirectUri": home(), "createdAt": clock() });
    session().ok_or(JsValue::NULL)?.set_item(LOGIN, &kept.to_string())?;
    let asks = words(&[
        ("client_id", &app),
        ("response_type", "code"),
        ("redirect_uri", &home()),
        ("scope", SCOPES),
        ("state", &name),
        ("code_challenge_method", "S256"),
        ("code_challenge", &plain(&Uint8Array::new(&hash).to_vec())),
    ])?;
    js::window().location().assign(&format!("{ACCOUNTS}/authorize?{}", asks.to_string().as_string().unwrap_or_default()))
}

fn words(pairs: &[(&str, &str)]) -> Result<UrlSearchParams, JsValue> {
    let words = UrlSearchParams::new()?;
    pairs.iter().for_each(|(name, value)| words.append(name, value));
    Ok(words)
}

/// Picks up where the last visit ended, or where Spotify's page sent somebody back. Says whether it did the latter.
pub fn start() -> bool {
    let kept = kept_login().is_some();
    with(|state| state.on = kept);
    let search = js::window().location().search().unwrap_or_default();
    let Ok(said) = UrlSearchParams::new_with_str(&search) else { return false };
    let Some(name) = said.get("state").filter(|_| said.get("code").or(said.get("error")).is_some()) else { return false };
    // What Spotify sent is used once, and does not stay in the address.
    if let Ok(history) = js::window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&home()));
    }
    spawn_local(async move {
        let done = finish(&name, said.get("code")).await;
        with(|state| {
            state.news += 1;
            match done {
                Ok(()) => (state.on, state.problem, state.known, state.login) = (true, None, false, state.login + 1),
                Err(problem) => state.problem = Some(problem),
            }
        });
    });
    true
}

async fn finish(name: &str, code: Option<String>) -> Result<(), Problem> {
    let session = session().ok_or(Problem::Mismatch)?;
    let kept = session.get_item(LOGIN).ok().flatten().unwrap_or_default();
    let kept: Value = serde_json::from_str(&kept).unwrap_or_default();
    let part = |name: &str| kept[name].as_str().unwrap_or_default().to_string();
    let age = clock() - kept["createdAt"].as_f64().unwrap_or(0.0);
    // A stray link can't end a login that is really going on, so what was kept stays.
    if part("state") != name || part("redirectUri") != home() || !(-5_000.0..LOGIN_ENDS).contains(&age) {
        return Err(Problem::Mismatch);
    }
    let _ = session.remove_item(LOGIN);
    let code = code.ok_or(Problem::Cancelled)?;
    let asks = [
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &part("redirectUri")),
        ("client_id", &part("clientId")),
        ("code_verifier", &part("verifier")),
    ];
    let said = token(&asks).await.map_err(|fault| if matches!(fault.status, 0 | 500..) { Problem::Offline } else { Problem::Cancelled })?;
    keep(&said, &part("clientId"));
    Ok(())
}

async fn token(asks: &[(&str, &str)]) -> Result<Value, Fault> {
    let body = words(asks).map_err(|_| Fault::new(0, "offline"))?;
    let (status, _, said) = send("POST", &format!("{ACCOUNTS}/api/token"), None, Some(body.into())).await?;
    if status >= 400 || !said["access_token"].is_string() {
        return Err(Fault::new(if status >= 400 { status } else { 500 }, said["error"].as_str().unwrap_or_default()));
    }
    Ok(said)
}

/// Keeps what lets this browser in again without another login.
fn keep(said: &Value, app: &str) {
    let until = clock() + said["expires_in"].as_f64().unwrap_or(0.0) * 1000.0;
    with(|state| state.token = said["access_token"].as_str().map(|token| (token.to_string(), until)));
    if let Some(refresh) = said["refresh_token"].as_str() {
        store::write(TOKEN, &json!({ "refreshToken": refresh, "clientId": app, "signedInAt": clock() }).to_string());
    }
}

fn kept_login() -> Option<(String, String)> {
    let kept: Value = serde_json::from_str(&store::read(TOKEN)?).ok()?;
    Some((kept["refreshToken"].as_str()?.to_string(), kept["clientId"].as_str()?.to_string()))
}

/// The pass that every question carries. It lasts an hour, and is renewed once for everybody who asks.
async fn pass(again: bool) -> Result<String, Fault> {
    let fresh = with(|state| state.token.clone().filter(|(_, until)| !again && *until > clock() + 15_000.0));
    if let Some((token, _)) = fresh {
        return Ok(token);
    }
    let renewing = with(|state| state.renewing.get_or_insert_with(|| future_to_promise(in_turn())).clone());
    let done = JsFuture::from(renewing).await;
    with(|state| state.renewing = None);
    done.map(|token| js::text(&token)).map_err(|fault| Fault::new(js::number(&get(&fault, "status")) as u16, &js::text(&get(&fault, "reason"))))
}

/// Two tabs of Waveline must not renew at once, or one of them is thrown out.
async fn in_turn() -> Result<JsValue, JsValue> {
    let locks = get(&js::window().navigator(), "locks");
    let Ok(request) = get(&locks, "request").dyn_into::<Function>() else { return renew().await };
    let run = Closure::once_into_js(|| future_to_promise(renew()));
    JsFuture::from(request.call2(&locks, &LOGIN.into(), &run)?.unchecked_into::<Promise>()).await
}

async fn renew() -> Result<JsValue, JsValue> {
    let fault = |fault: Fault| JsValue::from(object([("status", fault.status.into()), ("reason", fault.reason.into())]));
    let (refresh, app) = kept_login().ok_or_else(|| fault(Fault::new(401, "invalid_grant")))?;
    let asks = |refresh: String, app: String| async move {
        token(&[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", &app)]).await.map(|said| (said, app))
    };
    let done = match asks(refresh.clone(), app).await {
        // Another tab may just have been given a new one.
        Err(gone) if gone.reason == "invalid_grant" => match kept_login().filter(|(other, _)| *other != refresh) {
            Some((other, app)) => asks(other, app).await,
            None => Err(gone),
        },
        done => done,
    };
    let (said, app) = done.map_err(fault)?;
    // Somebody may have logged out in another tab meanwhile.
    if kept_login().is_none() {
        return Err(fault(Fault::new(401, "invalid_grant")));
    }
    keep(&said, &app);
    Ok(said["access_token"].as_str().unwrap_or_default().into())
}

pub fn log_out() {
    out(None);
}

fn out(problem: Option<Problem>) {
    store::forget(TOKEN);
    let old = with(|state| {
        let fresh = State { problem, login: state.login + 1, news: state.news + 1, says: std::mem::take(&mut state.says), ..State::default() };
        std::mem::replace(state, fresh)
    });
    call(old.here.player.as_ref(), "disconnect", &[]);
}

// ---------- Asking ----------

/// Sends something and waits for the answer: how it went, how long to leave Spotify alone, and what it said.
async fn send(method: &str, url: &str, pass: Option<&str>, body: Option<JsValue>) -> Result<(u16, Option<f64>, Value), Fault> {
    let how = object([("method", method.into()), ("credentials", "omit".into()), ("redirect", "error".into()), ("cache", "no-store".into())]);
    if let Some(pass) = pass {
        let heads = object([("Authorization", format!("Bearer {pass}").into())]);
        if body.is_some() {
            js::set(&heads, "Content-Type", "application/json");
        }
        js::set(&how, "headers", heads);
    }
    if let Some(body) = body {
        js::set(&how, "body", body);
    }
    let offline = |_| Fault::new(0, "offline");
    let answer: Response = JsFuture::from(js::window().fetch_with_str_and_init(url, how.unchecked_ref())).await.map_err(offline)?.unchecked_into();
    let rest = answer.headers().get("Retry-After").ok().flatten().and_then(|seconds| seconds.parse().ok());
    let said = match answer.text() {
        Ok(text) => JsFuture::from(text).await.ok().map(|text| js::text(&text)).unwrap_or_default(),
        Err(_) => String::new(),
    };
    Ok((answer.status(), rest, serde_json::from_str(&said).unwrap_or_default()))
}

async fn ask(method: &str, path: &str, body: Option<Value>) -> Result<Value, Fault> {
    let login = with(|state| state.on.then_some(state.login)).ok_or_else(|| Fault::new(499, ""))?;
    if with(|state| clock() < state.rests) {
        return Err(Fault::new(429, ""));
    }
    let body: Option<JsValue> = body.map(|body| body.to_string().into());
    let mut done = send(method, &format!("{API}{path}"), Some(&pass(false).await?), body.clone()).await?;
    if done.0 == 401 {
        done = send(method, &format!("{API}{path}"), Some(&pass(true).await?), body).await?;
    }
    let (status, rest, said) = done;
    with(|state| {
        if state.login != login {
            return Err(Fault::new(499, ""));
        }
        if status < 400 {
            (state.known, state.failed) = (true, 0);
            if matches!(state.problem, Some(Problem::Offline | Problem::Busy)) {
                (state.problem, state.news) = (None, state.news + 1);
            }
            return Ok(said);
        }
        let reason = [&said["error"]["reason"], &said["reason"]].into_iter().find_map(Value::as_str).unwrap_or_default();
        if status == 429 {
            // A share that is used up is there again tomorrow, not in a moment.
            state.rests = clock() + if reason == "QUOTA_EXCEEDED" { 3_600_000.0 } else { rest.unwrap_or(30.0).max(1.0) * 1000.0 };
        }
        Err(Fault::new(status, reason))
    })
}

fn blame(fault: &Fault) {
    let problem = with(|state| {
        let problem = judge(fault.status, &fault.reason, state.known);
        if problem == Some(Problem::Offline) {
            state.failed += 1;
        }
        if problem.is_some() && problem != state.problem {
            (state.problem, state.news) = (problem, state.news + 1);
        }
        problem
    });
    if problem == Some(Problem::SignedOut) {
        out(problem);
    }
}

/// Does something at Spotify, and looks soon after whether it did.
fn order(method: &'static str, path: String, body: Option<Value>) {
    spawn_local(async move {
        if let Err(fault) = ask(method, &path, body).await {
            blame(&fault);
        }
        look_in(350.0);
    });
}

fn look_in(milliseconds: f64) {
    with(|state| state.looks = state.looks.min(clock() + milliseconds));
}

/// The same place in every list: with the device something is meant for.
fn on_device(path: &str) -> String {
    let device = with(|state| state.playing.device.as_ref().map(|device| device.id.clone()).filter(|id| !id.is_empty()));
    match device {
        Some(id) => format!("{path}{}device_id={id}", if path.contains('?') { '&' } else { '?' }),
        None => path.to_string(),
    }
}

/// Called often. Looks what plays when it is time to.
pub fn tend(seen: bool) {
    let now = clock();
    let look = with(|state| {
        let due = state.on && !state.looking && now >= state.looks && now >= state.rests;
        if due {
            state.looking = true;
        }
        due.then(|| state.playing.turns())
    });
    if let Some(asked) = look {
        spawn_local(look_now(asked, seen));
    }
    // Of everything a slider was dragged over, only where it is now matters.
    let sent = with(|state| {
        if state.sending || now < state.sent + EVERY || (state.seek.is_none() && state.loud.is_none()) {
            return None;
        }
        (state.sending, state.sent) = (true, now);
        Some((state.seek.take(), state.loud.take()))
    });
    if let Some((seek, loud)) = sent {
        spawn_local(async move {
            let paths = [
                seek.map(|to| format!("/me/player/seek?position_ms={}", (to * 1000.0).round())),
                loud.map(|volume| format!("/me/player/volume?volume_percent={}", (volume * 100.0).round())),
            ];
            for path in paths.into_iter().flatten() {
                if let Err(fault) = ask("PUT", &on_device(&path), None).await {
                    blame(&fault);
                }
            }
            with(|state| state.sending = false);
            look_in(350.0);
        });
    }
}

async fn look_now(asked: Turns, seen: bool) {
    let said = ask("GET", "/me/player", None).await;
    let other = match &said {
        Ok(said) => with(|state| {
            let before = state.playing.track.clone();
            let other = state.playing.look(said, asked, clock());
            if before != state.playing.track {
                state.news += 1;
            }
            other
        }),
        Err(fault) => {
            blame(fault);
            false
        }
    };
    let lines_up = with(|state| {
        state.looking = false;
        let now = clock();
        state.looks = now + state.playing.pause(now, seen, state.failed);
        let due = said.is_ok() && state.playing.track.is_some() && (other || now >= state.lines_up);
        if due {
            state.lines_up = now + QUEUE;
        }
        due
    });
    if lines_up {
        if let Ok(said) = ask("GET", "/me/player/queue", None).await {
            with(|state| {
                state.playing.line_up(&said);
                state.news += 1;
            });
        }
    }
}

// ---------- What plays ----------

/// The song Spotify says is on, wherever it plays.
pub fn now() -> Option<Song> {
    let (track, playing, at, Can { toggle, next, previous, seek, .. }) = with(|state| {
        let track = state.playing.track.clone().filter(|_| state.on)?;
        Some((track, state.playing.on, state.playing.position(clock()), state.playing.can))
    })?;
    Some(Song {
        raise: None,
        cover: cover(&track.art),
        id: track.uri,
        title: track.title,
        artist: track.artist,
        playing,
        position: at,
        since: Instant::now(),
        duration: track.seconds,
        toggles: toggle,
        next,
        previous,
        seeks: seek,
        own: false,
    })
}

/// The cover at that address, once it has been fetched.
fn cover(url: &str) -> Option<Arc<Cover>> {
    if url.is_empty() {
        return None;
    }
    if let Some(cover) = with(|state| state.covers.get(url).cloned()) {
        return cover;
    }
    let url = url.to_string();
    with(|state| {
        // Those of songs that are long over are let go.
        if state.covers.len() > 24 {
            state.covers.clear();
        }
        state.covers.insert(url.clone(), None)
    });
    spawn_local(async move {
        if let Ok(bytes) = super::pictures::fetch(&url).await {
            let cover = super::pictures::cover(&bytes).await.map(Arc::new);
            with(|state| state.covers.insert(url, cover));
        }
    });
    None
}

pub fn up_next() -> Vec<Track> {
    with(|state| state.playing.queue.clone())
}

pub fn press(what: &Press) {
    let now = clock();
    let on = with(|state| state.playing.on);
    match what {
        Press::Toggle => press(&Press::Play(!on)),
        Press::Play(on) => {
            with(|state| state.playing.play(*on, now));
            order("PUT", on_device(if *on { "/me/player/play" } else { "/me/player/pause" }), None);
        }
        Press::Next => {
            with(|state| (state.playing.next(now), state.lines_up = 0.0));
            order("POST", on_device("/me/player/next"), None);
        }
        Press::Previous => {
            with(|state| (state.playing.seek(0.0, now), state.lines_up = 0.0));
            order("POST", on_device("/me/player/previous"), None);
        }
        Press::Seek(to) => with(|state| {
            state.playing.seek(*to, now);
            state.seek = Some(*to);
        }),
        Press::Raise | Press::Only(_) => {}
    }
}

/// How the songs follow each other, and which of that can be changed: in any order, and over again.
pub fn follows() -> (Option<bool>, Option<Repeat>) {
    with(|state| {
        let Playing { shuffle, repeat, can, .. } = &state.playing;
        (can.shuffle.then_some(*shuffle), can.repeat.then_some(*repeat))
    })
}

pub fn follow(shuffle: bool, repeat: Repeat) {
    let old = with(|state| {
        let old = (state.playing.shuffle, state.playing.repeat);
        state.playing.order(shuffle, repeat);
        (state.lines_up, state.news) = (0.0, state.news + 1);
        old
    });
    if old.0 != shuffle {
        order("PUT", on_device(&format!("/me/player/shuffle?state={shuffle}")), None);
    }
    if old.1 != repeat {
        order("PUT", on_device(&format!("/me/player/repeat?state={}", repeat.word())), None);
    }
}

/// Puts a song next.
pub fn add(track: &Track) {
    let uri = track.uri.clone();
    spawn_local(async move {
        match ask("POST", &on_device(&format!("/me/player/queue?uri={uri}")), None).await {
            Ok(_) => with(|state| {
                state.says.push("Added. It plays next.");
                state.lines_up = 0.0;
            }),
            Err(fault) if fault.status == 404 => with(|state| state.says.push("Play something first. Then a song can come next.")),
            Err(fault) => blame(&fault),
        }
        look_in(350.0);
    });
}

// ---------- Choosing ----------

/// Asks for a list. One that is closed says nothing about the account, because the others still open.
async fn list(path: &str) -> Option<Value> {
    match ask("GET", path, None).await {
        Ok(said) => Some(said),
        Err(fault) => {
            if fault.status != 403 || !with(|state| state.known) {
                blame(&fault);
            }
            None
        }
    }
}

pub async fn shelves(from: u32) -> Option<Page<Shelf>> {
    let said = list(&format!("/me/playlists?limit=50&offset={from}")).await?;
    Some(Page::read(&said, from, |raw| Shelf::read(raw, studio::spotify::Kind::Playlist)))
}

pub async fn songs(shelf: &Shelf, from: u32) -> Option<Page<Track>> {
    Some(shelf.songs(&list(&shelf.path(from)).await?, from))
}

pub async fn search(what: &str) -> (Vec<Track>, Vec<Shelf>) {
    if let Some(uri) = link(what) {
        let id = uri.rsplit(':').next().unwrap_or_default();
        let kind = if uri.contains(":episode:") { "episodes" } else { "tracks" };
        return (list(&format!("/{kind}/{id}")).await.as_ref().and_then(Track::read).into_iter().collect(), vec![]);
    }
    let Ok(asks) = words(&[("q", what), ("type", "track,album,playlist"), ("limit", "10")]) else { return Default::default() };
    let said = list(&format!("/search?{}", asks.to_string().as_string().unwrap_or_default())).await;
    said.map(|said| found(&said)).unwrap_or_default()
}

/// What this account plays on another device, and what that is called.
pub fn elsewhere() -> Option<(Track, String)> {
    with(|state| {
        let device = state.playing.device.clone().filter(|device| state.on && state.playing.on && device.id != state.here.device)?;
        Some((state.playing.track.clone()?, device.name))
    })
}

// ---------- Its player on this page ----------

fn call(on: Option<&JsValue>, name: &str, with: &[JsValue]) -> Option<JsValue> {
    let on = on?;
    let run = get(on, name).dyn_into::<Function>().ok()?;
    run.apply(on, &with.iter().collect::<Array>()).ok()
}

/// Has to run inside a press, or the browser keeps the first song silent.
fn touch() {
    let player = with(|state| state.here.player.clone());
    let _ = call(player.as_ref(), "activateElement", &[]);
}

/// Opens the player before it is needed, so that the first song starts at once.
pub fn warm() {
    if is_on() {
        spawn_local(async { drop(open().await) });
    }
}

/// Remembers what to play until this page can be heard.
pub fn wait_with(pick: Pick) {
    touch();
    with(|state| state.pick = Some(pick));
}

/// Plays what was chosen.
pub fn begin() {
    let Some(pick) = with(|state| state.pick.take()) else { return };
    touch();
    spawn_local(async move {
        let device = open().await;
        let done = if device.is_empty() { false } else { play_on(&device, &pick).await };
        if !done {
            with(|state| {
                state.says.push(match state.problem {
                    Some(Problem::Premium) => "Spotify only plays here for Premium accounts.",
                    Some(Problem::Unsupported) => "This browser can’t run Spotify’s player. Use Chrome or Edge on a computer.",
                    Some(Problem::Song) => "Spotify could not play that one.",
                    Some(Problem::Offline) => "Spotify’s player didn’t answer. Try again in a moment.",
                    _ => "Spotify could not start that. Try again.",
                });
            });
        }
    });
}

async fn play_on(device: &str, pick: &Pick) -> bool {
    let done = match pick {
        Pick::Move => ask("PUT", "/me/player", Some(json!({ "device_ids": [device], "play": true }))).await,
        Pick::Shelf(list, first) => {
            let mut body = json!({ "context_uri": list });
            if let Some(first) = first {
                body["offset"] = json!({ "uri": first });
            }
            ask("PUT", &format!("/me/player/play?device_id={device}"), Some(body)).await
        }
        Pick::Songs(songs) => ask("PUT", &format!("/me/player/play?device_id={device}"), Some(json!({ "uris": songs.get(..100).unwrap_or(songs) }))).await,
    };
    let ok = done.is_ok();
    with(|state| {
        state.playing.play(ok, clock());
        state.lines_up = 0.0;
    });
    if let Err(fault) = done {
        blame(&fault);
    }
    look_in(350.0);
    ok
}

/// Stops the music on this page, because something else is on.
pub fn hush() {
    let player = with(|state| state.here.player.clone().filter(|_| !state.here.device.is_empty()));
    let _ = call(player.as_ref(), "pause", &[]);
    look_in(350.0);
}

/// How loud it plays here.
pub fn loud(volume: f64) {
    let player = with(|state| if state.here.volume.replace(volume) == Some(volume) { None } else { state.here.player.clone() });
    let _ = call(player.as_ref(), "setVolume", &[volume.into()]);
}

/// Gives the name of the player, or nothing when it did not open.
async fn open() -> String {
    let device = with(|state| state.here.device.clone());
    if !device.is_empty() {
        return device;
    }
    let opening = with(|state| state.here.opening.get_or_insert_with(|| future_to_promise(async { Ok(open_now().await.into()) })).clone());
    let done = JsFuture::from(opening).await.map(|device| js::text(&device)).unwrap_or_default();
    with(|state| state.here.opening = None);
    done
}

async fn open_now() -> String {
    let stuck = |problem| {
        let old = with(|state| {
            (state.problem, state.news) = (Some(problem), state.news + 1);
            std::mem::take(&mut state.here)
        });
        call(old.player.as_ref(), "disconnect", &[]);
    };
    if load().await.is_err() {
        stuck(Problem::Offline);
        return String::new();
    }
    // One that lost its way does not come back twice.
    let old = with(|state| state.here.player.take());
    call(old.as_ref(), "disconnect", &[]);
    let Ok(kind) = get(&get(&js::window(), "Spotify"), "Player").dyn_into::<Function>() else { return String::new() };
    let pass_on = Closure::<dyn FnMut(Function)>::new(|give: Function| {
        spawn_local(async move {
            if let Ok(pass) = pass(false).await {
                let _ = give.call1(&JsValue::NULL, &pass.into());
            }
        });
    });
    let volume = with(|state| state.here.volume).unwrap_or(0.8);
    let how = object([("name", "Waveline".into()), ("volume", volume.into()), ("getOAuthToken", pass_on.into_js_value())]);
    let Ok(player) = js_sys::Reflect::construct(&kind, &js::list([how.into()])) else { return String::new() };
    with(|state| state.here.player = Some(player.clone()));

    let ready = Promise::new(&mut |done, _| {
        let hear = |name: &str, run: Box<dyn FnMut(JsValue)>| {
            call(Some(&player), "addListener", &[name.into(), Closure::wrap(run).into_js_value()]);
        };
        let give = done.clone();
        hear(
            "ready",
            Box::new(move |said| {
                let device = js::text(&get(&said, "device_id"));
                with(|state| (state.here.device, state.news) = (device.clone(), state.news + 1));
                let _ = give.call1(&JsValue::NULL, &device.into());
            }),
        );
        // It finds its way back by itself, and says so.
        hear("not_ready", Box::new(|_| with(|state| state.here.device.clear())));
        // It knows at once what changed; the address everything else comes from knows a moment later.
        hear("player_state_changed", Box::new(|_| look_in(250.0)));
        hear("playback_error", Box::new(|_| with(|state| state.says.push("Spotify could not play that one."))));
        for (name, problem) in
            [("initialization_error", Problem::Unsupported), ("authentication_error", Problem::SignedOut), ("account_error", Problem::Premium)]
        {
            let give = done.clone();
            hear(
                name,
                Box::new(move |_| {
                    with(|state| (state.problem, state.news) = (Some(problem), state.news + 1));
                    let _ = give.call1(&JsValue::NULL, &"".into());
                }),
            );
        }
        // Somebody waits, so it doesn't take forever.
        js::after(15_000, move || drop(done.call1(&JsValue::NULL, &"".into())));
    });
    call(Some(&player), "connect", &[]);
    let device = JsFuture::from(ready).await.map(|device| js::text(&device)).unwrap_or_default();
    if device.is_empty() {
        stuck(problem().filter(|problem| *problem != Problem::Busy).unwrap_or(Problem::Offline));
    }
    device
}

/// Fetches the player from Spotify. Nothing is fetched for people who never log in.
async fn load() -> Result<(), JsValue> {
    let window = js::window();
    if js::has(&window, "Spotify") {
        return Ok(());
    }
    let there = Promise::new(&mut |done, failed| {
        js::set(&js::window(), "onSpotifyWebPlaybackSDKReady", done);
        let add = || {
            let script = js::document().create_element("script").ok()?;
            script.set_attribute("src", PLAYER).ok()?;
            js::set(&script, "onerror", failed);
            js::document().head()?.append_child(&script).ok()
        };
        add();
    });
    JsFuture::from(there).await.map(drop)
}
