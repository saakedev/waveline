//! Hears Linux desktop audio through PulseAudio or PipeWire-Pulse using `pactl` and `parec`.
//! System audio always comes from a sink `.monitor` source and never falls back to a microphone.
//! Microphones and other inputs are only opened after explicit user selection.

use super::{Hearer, Player, Source, State};
use crate::sound::{Device, Trouble, Way, RATE};
use serde_json::Value;
use std::io::{ErrorKind, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const SINK_PREFIX: &str = "sink:";
const SOURCE_PREFIX: &str = "source:";
const PACTL_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_PACTL_BYTES: usize = 4 * 1024 * 1024;
const MAX_STDERR_BYTES: usize = 4096;
const LOOK: Duration = Duration::from_secs(1);
const RETRY_WAIT: Duration = Duration::from_millis(750);
const SLEEP_SLICE: Duration = Duration::from_millis(50);
const STARTUP_CHECK: Duration = Duration::from_millis(50);
const READ_BYTES: usize = 8192;
const MAX_IMMEDIATE_FAILURES: u32 = 3;

fn open<T>(place: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn rate() -> f64 {
    f64::from(RATE)
}

/// Only whole-system monitor capture, explicit microphone selection, and explicit devices are supported on Linux.
/// Single-app capture (`Source::App`) is disabled because PulseAudio/PipeWire-Pulse sink-input indices are
/// transient and cannot isolate an app reliably without risking capturing everything.
pub fn can(source: &Source) -> bool {
    matches!(source, Source::Everything | Source::Microphone | Source::Device(_))
}

/// A microphone or room input never starts automatically on launch.
pub fn unasked(source: &Source) -> bool {
    match source {
        Source::Everything => true,
        Source::Device(device) => device.way != Way::Room,
        Source::Microphone | Source::App(_) | Source::Tab | Source::Here => false,
    }
}

/// Tracks the active `parec` child and last failure for a single `Ear` without blocking the GUI thread.
#[derive(Default)]
pub struct Control {
    inner: Mutex<ControlState>,
}

#[derive(Default)]
struct ControlState {
    generation: u64,
    child: Option<Arc<Mutex<Option<Child>>>>,
    trouble: Option<(Source, Trouble)>,
}

impl Control {
    /// Marks a new capture generation, kills any leftover child from an older generation, and clears stale trouble.
    pub fn arm(&self, generation: u64) {
        let old = {
            let mut inner = open(&self.inner);
            inner.generation = generation;
            inner.trouble = None;
            inner.child.take()
        };
        kill_slot(old.as_deref());
    }

    /// Invalidates the current generation and sends `SIGKILL` to the active `parec` child without blocking on `wait`.
    pub fn stop(&self) {
        let old = {
            let mut inner = open(&self.inner);
            inner.generation = inner.generation.wrapping_add(1);
            inner.trouble = None;
            inner.child.take()
        };
        kill_slot(old.as_deref());
    }

    pub fn answer(&self) -> Option<(Source, Trouble)> {
        open(&self.inner).trouble.take()
    }

    fn is_active(&self, generation: u64) -> bool {
        open(&self.inner).generation == generation
    }

    fn attach(&self, generation: u64, slot: Arc<Mutex<Option<Child>>>) -> bool {
        let mut inner = open(&self.inner);
        if inner.generation != generation {
            return false;
        }
        let previous = inner.child.replace(slot);
        drop(inner);
        kill_slot(previous.as_deref());
        true
    }

    fn clear_child(&self, generation: u64, slot: &Arc<Mutex<Option<Child>>>) {
        let mut inner = open(&self.inner);
        if inner.generation == generation && inner.child.as_ref().is_some_and(|current| Arc::ptr_eq(current, slot)) {
            inner.child = None;
        }
    }

    fn fail(&self, generation: u64, source: &Source, trouble: Trouble) {
        let mut inner = open(&self.inner);
        if inner.generation == generation {
            inner.trouble = Some((source.clone(), trouble));
        }
    }
}

fn kill_slot(slot: Option<&Mutex<Option<Child>>>) {
    if let Some(slot) = slot {
        if let Some(child) = open(slot).as_mut() {
            let _ = child.kill();
        }
    }
}

/// Snapshot of PulseAudio/PipeWire-Pulse defaults, sinks, and sources.
/// All device IDs and names preserve their exact original case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub default_sink: Option<String>,
    pub default_source: Option<String>,
    pub sinks: Vec<SinkInfo>,
    pub sources: Vec<SourceInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SinkInfo {
    pub name: String,
    pub description: String,
    pub monitor_source: Option<String>,
    pub state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceInfo {
    pub name: String,
    pub description: String,
    pub monitor_of_sink: Option<String>,
    pub device_class: Option<String>,
    pub form_factor: Option<String>,
    pub active_port_type: Option<String>,
    pub state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Json(String),
    Shape(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// Requested source type cannot be captured reliably on Linux (e.g. `Source::App`).
    Unsupported,
    /// The requested sink, monitor, or source is not currently available.
    Missing,
    /// Default source is missing or points at a sink monitor rather than a real microphone.
    NoMicrophone,
    /// A `Way::Out` request pointed at a non-monitor source.
    NotMonitor,
    /// Device ID prefix disagrees with the requested direction.
    DirectionMismatch,
}

#[derive(Debug)]
enum CommandError {
    NotFound,
    Timeout,
    Aborted,
    /// And what it said about it.
    Failed(String),
    TooLarge,
}

enum CaptureOutcome {
    Stopped,
    SourceChanged,
    NotFound,
    Exited { ok: bool, had_audio: bool, stderr: String },
}

pub fn follow(source: &Source, hearer: &Hearer, control: &Control, generation: u64) {
    if !can(source) {
        if (hearer.wanted)() && control.is_active(generation) {
            eprintln!("linux ear: unsupported source {source:?}; refusing to fall back to all audio or a microphone");
            control.fail(generation, source, Trouble::Failed);
            (hearer.tell)(State::Off);
        }
        return;
    }

    let mut immediate_failures: u32 = 0;
    let mut logged_wait = false;

    while (hearer.wanted)() && control.is_active(generation) {
        let abort = || !(hearer.wanted)() || !control.is_active(generation);
        let snapshot = match query_snapshot(Some(&abort)) {
            Ok(snapshot) => {
                logged_wait = false;
                snapshot
            }
            Err(CommandError::Aborted) => return,
            Err(CommandError::NotFound) => {
                if (hearer.wanted)() && control.is_active(generation) {
                    eprintln!("linux ear: pactl was not found; install pulseaudio-utils or pipewire-pulse tools");
                    control.fail(generation, source, Trouble::Missing);
                    (hearer.tell)(State::Off);
                }
                return;
            }
            Err(error) => {
                if !logged_wait {
                    let why = if let CommandError::Failed(why) = &error { why.clone() } else { format!("{error:?}") };
                    eprintln!("linux ear: pactl query failed ({why}); waiting for audio server");
                    logged_wait = true;
                }
                immediate_failures = immediate_failures.saturating_add(1);
                if immediate_failures >= MAX_IMMEDIATE_FAILURES {
                    if (hearer.wanted)() && control.is_active(generation) {
                        control.fail(generation, source, Trouble::Failed);
                        (hearer.tell)(State::Off);
                    }
                    return;
                }
                (hearer.tell)(State::Waiting);
                sleep_while_wanted(RETRY_WAIT, hearer, control, generation);
                continue;
            }
        };

        let target = match resolve_source(source, &snapshot) {
            Ok(target) => target,
            Err(ResolveError::Unsupported) => {
                if (hearer.wanted)() && control.is_active(generation) {
                    control.fail(generation, source, Trouble::Failed);
                    (hearer.tell)(State::Off);
                }
                return;
            }
            Err(ResolveError::NotMonitor | ResolveError::DirectionMismatch) => {
                if (hearer.wanted)() && control.is_active(generation) {
                    eprintln!("linux ear: refusing mismatched capture target for {source:?}");
                    control.fail(generation, source, Trouble::Failed);
                    (hearer.tell)(State::Off);
                }
                return;
            }
            Err(ResolveError::Missing | ResolveError::NoMicrophone) => {
                immediate_failures = 0;
                (hearer.tell)(State::Waiting);
                sleep_while_wanted(RETRY_WAIT, hearer, control, generation);
                continue;
            }
        };

        match capture_once(source, &target, hearer, control, generation) {
            CaptureOutcome::Stopped => return,
            CaptureOutcome::SourceChanged => {
                immediate_failures = 0;
                (hearer.tell)(State::Waiting);
            }
            CaptureOutcome::NotFound => {
                if (hearer.wanted)() && control.is_active(generation) {
                    eprintln!("linux ear: parec was not found; install pulseaudio-utils or pipewire-pulse tools");
                    control.fail(generation, source, Trouble::Missing);
                    (hearer.tell)(State::Off);
                }
                return;
            }
            CaptureOutcome::Exited { ok, had_audio, stderr } => {
                if had_audio {
                    immediate_failures = 0;
                } else {
                    immediate_failures = immediate_failures.saturating_add(1);
                }
                if !should_retry_after_exit(had_audio, immediate_failures, ok) {
                    if (hearer.wanted)() && control.is_active(generation) {
                        let detail = stderr.trim();
                        if detail.is_empty() {
                            eprintln!("linux ear: parec exited repeatedly for {target}");
                        } else {
                            eprintln!("linux ear: parec exited repeatedly for {target}: {detail}");
                        }
                        control.fail(generation, source, Trouble::Failed);
                        (hearer.tell)(State::Off);
                    }
                    return;
                }
                (hearer.tell)(State::Waiting);
                sleep_while_wanted(RETRY_WAIT, hearer, control, generation);
            }
        }
    }
}

/// Per-app listing is omitted because `can(&Source::App(_))` is false on Linux.
pub fn players() -> Vec<Player> {
    vec![]
}

/// Enumerates active sinks (outputs, captured via monitor) and sources (explicit inputs/microphones).
pub fn devices() -> Vec<Device> {
    query_snapshot(None).map(|snapshot| devices_from_snapshot(&snapshot)).unwrap_or_default()
}

fn capture_once(source: &Source, target: &str, hearer: &Hearer, control: &Control, generation: u64) -> CaptureOutcome {
    let args = parec_args(target);
    let mut child = match Command::new("parec").env("LC_ALL", "C").args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == ErrorKind::NotFound => return CaptureOutcome::NotFound,
        Err(error) => {
            return CaptureOutcome::Exited { ok: false, had_audio: false, stderr: error.to_string() };
        }
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return CaptureOutcome::Exited { ok: false, had_audio: false, stderr: "missing parec stdout pipe".into() };
    };
    let stderr_handle = child.stderr.take().map(spawn_bounded_stderr_reader);

    let slot = Arc::new(Mutex::new(Some(child)));
    if !(hearer.wanted)() || !control.attach(generation, slot.clone()) {
        reap_slot(&slot);
        join_stderr(stderr_handle);
        return CaptureOutcome::Stopped;
    }

    // Brief startup check avoids flipping to Hearing when parec fails immediately (bad server / entity).
    std::thread::sleep(STARTUP_CHECK);
    if !(hearer.wanted)() || !control.is_active(generation) {
        control.clear_child(generation, &slot);
        reap_slot(&slot);
        join_stderr(stderr_handle);
        return CaptureOutcome::Stopped;
    }
    if let Some(status) = try_wait_slot(&slot) {
        control.clear_child(generation, &slot);
        let stderr = join_stderr(stderr_handle);
        return CaptureOutcome::Exited { ok: status.success(), had_audio: false, stderr };
    }

    (hearer.tell)(State::Hearing);

    // Watch for default sink/source changes or device unplug even when the stream is idle and read() is waiting.
    let done = Arc::new(AtomicBool::new(false));
    let changed = Arc::new(AtomicBool::new(false));
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let watcher = spawn_watcher(source.clone(), target.to_string(), slot.clone(), done.clone(), changed.clone(), done_rx);

    let mut had_audio = false;
    let mut buf = [0u8; READ_BYTES];
    let mut leftover = Vec::with_capacity(8);
    let mut samples = Vec::with_capacity(READ_BYTES / 4);

    while (hearer.wanted)() && control.is_active(generation) {
        match stdout.read(&mut buf) {
            Ok(0) => break,
            Ok(read) => {
                samples.clear();
                decode_stereo_f32le(&buf[..read], &mut leftover, &mut samples);
                if !samples.is_empty() && (hearer.wanted)() && control.is_active(generation) {
                    had_audio = true;
                    (hearer.hear)(&samples);
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }

    done.store(true, Ordering::Release);
    let _ = done_tx.send(());
    let _ = watcher.join();

    control.clear_child(generation, &slot);
    let status = reap_slot(&slot);
    let stderr = join_stderr(stderr_handle);

    if !(hearer.wanted)() || !control.is_active(generation) {
        return CaptureOutcome::Stopped;
    }
    if changed.load(Ordering::Acquire) {
        return CaptureOutcome::SourceChanged;
    }
    CaptureOutcome::Exited { ok: status.is_some_and(|status| status.success()), had_audio, stderr }
}

fn spawn_watcher(
    source: Source,
    target: String,
    slot: Arc<Mutex<Option<Child>>>,
    done: Arc<AtomicBool>,
    changed: Arc<AtomicBool>,
    done_rx: mpsc::Receiver<()>,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("ear-watch".into())
        .spawn(move || {
            let abort = || done.load(Ordering::Acquire);
            while !done.load(Ordering::Acquire) {
                match done_rx.recv_timeout(LOOK) {
                    Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if done.load(Ordering::Acquire) {
                    break;
                }
                match query_snapshot(Some(&abort)) {
                    Ok(snapshot) => {
                        let still_same = matches!(resolve_source(&source, &snapshot), Ok(now) if now == target);
                        if !still_same {
                            changed.store(true, Ordering::Release);
                            kill_slot(Some(&slot));
                            break;
                        }
                    }
                    Err(CommandError::NotFound) => {
                        changed.store(true, Ordering::Release);
                        kill_slot(Some(&slot));
                        break;
                    }
                    // Ignore transient pactl timeouts/hiccups while parec continues streaming cleanly.
                    Err(CommandError::Aborted | CommandError::Timeout | CommandError::Failed(_) | CommandError::TooLarge) => {}
                }
            }
        })
        .unwrap_or_else(|_| std::thread::spawn(|| {}))
}

fn try_wait_slot(slot: &Mutex<Option<Child>>) -> Option<std::process::ExitStatus> {
    let mut guard = open(slot);
    let child = guard.as_mut()?;
    match child.try_wait() {
        Ok(Some(status)) => {
            *guard = None;
            Some(status)
        }
        Ok(None) | Err(_) => None,
    }
}

fn reap_slot(slot: &Mutex<Option<Child>>) -> Option<std::process::ExitStatus> {
    let mut child = open(slot).take()?;
    let _ = child.kill();
    child.wait().ok()
}

fn spawn_bounded_stderr_reader(mut stderr: std::process::ChildStderr) -> std::thread::JoinHandle<String> {
    std::thread::Builder::new()
        .name("ear-stderr".into())
        .spawn(move || read_bounded_and_drain(&mut stderr, MAX_STDERR_BYTES))
        .unwrap_or_else(|_| std::thread::spawn(String::new))
}

fn join_stderr(handle: Option<std::thread::JoinHandle<String>>) -> String {
    handle.and_then(|handle| handle.join().ok()).unwrap_or_default()
}

fn read_bounded_and_drain<R: Read>(reader: &mut R, limit: usize) -> String {
    let mut kept = Vec::with_capacity(limit.min(512));
    let mut buf = [0u8; 512];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(read) => {
                if kept.len() < limit {
                    let take = (limit - kept.len()).min(read);
                    kept.extend_from_slice(&buf[..take]);
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&kept).into_owned()
}

fn sleep_while_wanted(total: Duration, hearer: &Hearer, control: &Control, generation: u64) {
    let end = Instant::now() + total;
    while (hearer.wanted)() && control.is_active(generation) {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(SLEEP_SLICE));
    }
}

fn query_snapshot(abort: Option<&dyn Fn() -> bool>) -> Result<Snapshot, CommandError> {
    let (default_sink, default_source) = match run_command_timeout("pactl", &["-f", "json", "info"], PACTL_TIMEOUT, MAX_PACTL_BYTES, abort) {
        Ok(bytes) => match parse_info_json(&bytes) {
            Ok(defaults) => defaults,
            Err(_) => {
                let text = run_command_timeout("pactl", &["info"], PACTL_TIMEOUT, MAX_PACTL_BYTES, abort)?;
                parse_info_text(&String::from_utf8_lossy(&text))
            }
        },
        Err(error @ (CommandError::NotFound | CommandError::Aborted | CommandError::Timeout | CommandError::TooLarge)) => {
            return Err(error);
        }
        Err(CommandError::Failed(_)) => {
            let text = run_command_timeout("pactl", &["info"], PACTL_TIMEOUT, MAX_PACTL_BYTES, abort)?;
            parse_info_text(&String::from_utf8_lossy(&text))
        }
    };

    let sinks_bytes = run_command_timeout("pactl", &["-f", "json", "list", "sinks"], PACTL_TIMEOUT, MAX_PACTL_BYTES, abort)?;
    let sinks = parse_sinks_json(&sinks_bytes).map_err(|error| CommandError::Failed(format!("the sinks: {error:?}")))?;

    let sources_bytes = run_command_timeout("pactl", &["-f", "json", "list", "sources"], PACTL_TIMEOUT, MAX_PACTL_BYTES, abort)?;
    let sources = parse_sources_json(&sources_bytes).map_err(|error| CommandError::Failed(format!("the sources: {error:?}")))?;

    Ok(Snapshot { default_sink, default_source, sinks, sources })
}

fn run_command_timeout(program: &str, args: &[&str], timeout: Duration, max_bytes: usize, abort: Option<&dyn Fn() -> bool>) -> Result<Vec<u8>, CommandError> {
    let mut child = Command::new(program)
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| if error.kind() == ErrorKind::NotFound { CommandError::NotFound } else { CommandError::Failed(error.to_string()) })?;

    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(CommandError::Failed("it has no output".into()));
    };
    let said = child.stderr.take().map(spawn_bounded_stderr_reader);

    let (out_tx, out_rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("pactl-out".into())
        .spawn(move || {
            let _ = out_tx.send(read_to_limit(stdout, max_bytes));
        })
        .map_err(|_| {
            let _ = child.kill();
            let _ = child.wait();
            CommandError::Failed("no thread for its output".into())
        })?;

    let deadline = Instant::now() + timeout;
    let status = loop {
        if abort.is_some_and(|check| check()) {
            let _ = child.kill();
            let _ = child.wait();

            return Err(CommandError::Aborted);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();

                    return Err(CommandError::Timeout);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();

                return Err(CommandError::Failed(error.to_string()));
            }
        }
    };

    let remaining = deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(100));
    let output = match out_rx.recv_timeout(remaining) {
        Ok(result) => result?,
        Err(_) => return Err(CommandError::Timeout),
    };

    if status.success() {
        Ok(output)
    } else {
        Err(CommandError::Failed(format!("{program} {}: {status}, {}", args.join(" "), join_stderr(said).trim())))
    }
}

fn read_to_limit<R: Read>(mut reader: R, limit: usize) -> Result<Vec<u8>, CommandError> {
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => return Ok(out),
            Ok(read) => {
                if out.len().saturating_add(read) > limit {
                    return Err(CommandError::TooLarge);
                }
                out.extend_from_slice(&buf[..read]);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(CommandError::Failed(error.to_string())),
        }
    }
}

pub fn parec_args(target_source: &str) -> Vec<String> {
    vec![
        "--raw".into(),
        "--format=float32le".into(),
        format!("--rate={RATE}"),
        "--channels=2".into(),
        "--latency-msec=40".into(),
        "--client-name=Waveline".into(),
        "--stream-name=Waveline capture".into(),
        // When speakers are unplugged, PipeWire would otherwise hand this over to whatever is left, a microphone too.
        "--property=node.dont-reconnect=true".into(),
        // Use `--device=` so names starting with `-` are never misinterpreted as flags.
        format!("--device={target_source}"),
    ]
}

pub fn parse_info_json(bytes: &[u8]) -> Result<(Option<String>, Option<String>), ParseError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| ParseError::Json(error.to_string()))?;
    let object = value.as_object().ok_or(ParseError::Shape("info root must be an object"))?;
    let sink = object.get("default_sink_name").and_then(clean_default_name);
    let source = object.get("default_source_name").and_then(clean_default_name);
    Ok((sink, source))
}

pub fn parse_info_text(text: &str) -> (Option<String>, Option<String>) {
    let mut default_sink = None;
    let mut default_source = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Default Sink:") {
            default_sink = clean_default_str(rest);
        } else if let Some(rest) = trimmed.strip_prefix("Default Source:") {
            default_source = clean_default_str(rest);
        }
    }
    (default_sink, default_source)
}

pub fn parse_sinks_json(bytes: &[u8]) -> Result<Vec<SinkInfo>, ParseError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| ParseError::Json(error.to_string()))?;
    let items = value.as_array().ok_or(ParseError::Shape("sinks root must be an array"))?;
    let mut sinks = Vec::with_capacity(items.len());
    for item in items {
        let Some(object) = item.as_object() else { continue };
        let Some(name) = exact_non_empty(object.get("name")) else { continue };
        if sinks.iter().any(|existing: &SinkInfo| existing.name == name) {
            continue;
        }
        let description = exact_non_empty(object.get("description")).unwrap_or_else(|| name.clone());
        let monitor_source = object.get("monitor_source").and_then(non_na_string);
        let state = exact_non_empty(object.get("state"));
        sinks.push(SinkInfo { name, description, monitor_source, state });
    }
    Ok(sinks)
}

pub fn parse_sources_json(bytes: &[u8]) -> Result<Vec<SourceInfo>, ParseError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| ParseError::Json(error.to_string()))?;
    let items = value.as_array().ok_or(ParseError::Shape("sources root must be an array"))?;
    let mut sources = Vec::with_capacity(items.len());
    for item in items {
        let Some(object) = item.as_object() else { continue };
        let Some(name) = exact_non_empty(object.get("name")) else { continue };
        if sources.iter().any(|existing: &SourceInfo| existing.name == name) {
            continue;
        }
        let description = exact_non_empty(object.get("description")).unwrap_or_else(|| name.clone());
        let monitor_of_sink = exact_non_empty(object.get("monitor_of_sink"));
        let properties = object.get("properties").and_then(Value::as_object);
        let device_class = properties.and_then(|props| exact_non_empty(props.get("device.class")));
        let form_factor = properties.and_then(|props| exact_non_empty(props.get("device.form_factor")));
        let active_port_type = active_port_type(object);
        let state = exact_non_empty(object.get("state"));
        sources.push(SourceInfo { name, description, monitor_of_sink, device_class, form_factor, active_port_type, state });
    }
    Ok(sources)
}

fn exact_non_empty(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).filter(|text| !text.trim().is_empty()).map(str::to_string)
}

fn non_na_string(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("n/a") {
        None
    } else {
        Some(text.to_string())
    }
}

fn clean_default_name(value: &Value) -> Option<String> {
    clean_default_str(value.as_str()?)
}

fn clean_default_str(raw: &str) -> Option<String> {
    let text = raw.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("n/a") || text.eq_ignore_ascii_case("@DEFAULT_SINK@") || text.eq_ignore_ascii_case("@DEFAULT_SOURCE@") {
        None
    } else {
        Some(text.to_string())
    }
}

fn active_port_type(object: &serde_json::Map<String, Value>) -> Option<String> {
    let active = exact_non_empty(object.get("active_port"))?;
    let ports = object.get("ports")?.as_array()?;
    ports.iter().find_map(|port| {
        let port = port.as_object()?;
        if port.get("name").and_then(Value::as_str)? == active {
            exact_non_empty(port.get("type"))
        } else {
            None
        }
    })
}

/// Returns true only when `source` is provably a sink monitor, never a real microphone.
/// Sink-name matching is strictly case-sensitive.
pub fn is_monitor_source(source: &SourceInfo, sinks: &[SinkInfo]) -> bool {
    if let Some(sink_name) = source.monitor_of_sink.as_deref() {
        let trimmed = sink_name.trim();
        if !trimmed.is_empty() {
            if trimmed.eq_ignore_ascii_case("n/a") {
                return source.device_class.as_deref().is_some_and(|class| class.eq_ignore_ascii_case("monitor"));
            }
            return true;
        }
    }
    if source.device_class.as_deref().is_some_and(|class| class.eq_ignore_ascii_case("monitor")) {
        return true;
    }
    source.name.strip_suffix(".monitor").is_some_and(|sink_name| sinks.iter().any(|sink| sink.name == sink_name))
}

/// Classifies a non-monitor source. Unknown devices default to `Way::Room` so they never auto-open as non-mic inputs.
pub fn classify_source_way(source: &SourceInfo) -> Way {
    if let Some(port_type) = source.active_port_type.as_deref() {
        let lower = port_type.to_ascii_lowercase();
        if matches!(lower.as_str(), "line" | "spdif" | "optical" | "digital" | "aux" | "rca") {
            return Way::In;
        }
        if matches!(lower.as_str(), "mic" | "headset" | "handset" | "handsfree" | "bluetooth" | "portable") {
            return Way::Room;
        }
    }
    if source.form_factor.as_deref().is_some_and(|factor| factor.eq_ignore_ascii_case("line")) {
        return Way::In;
    }
    Way::Room
}

/// Finds the verified monitor source belonging to `sink` using exact case-sensitive matching.
pub fn monitor_for_sink<'a>(sink: &SinkInfo, sources: &'a [SourceInfo]) -> Option<&'a str> {
    let single = std::slice::from_ref(sink);
    if let Some(source) =
        sources.iter().find(|source| is_monitor_source(source, single) && source.monitor_of_sink.as_deref().is_some_and(|owner| owner == sink.name))
    {
        return Some(source.name.as_str());
    }
    if let Some(monitor_name) = sink.monitor_source.as_deref() {
        if let Some(source) = sources.iter().find(|source| source.name == monitor_name && is_monitor_source(source, single)) {
            return Some(source.name.as_str());
        }
    }
    let expected = format!("{}.monitor", sink.name);
    sources.iter().find(|source| source.name == expected && is_monitor_source(source, single)).map(|source| source.name.as_str())
}

/// Builds Waveline's device list without duplicating monitor sources whose parent sink is already listed.
pub fn devices_from_snapshot(snapshot: &Snapshot) -> Vec<Device> {
    let mut found = Vec::new();
    let mut covered_monitors: Vec<&str> = Vec::new();

    for sink in &snapshot.sinks {
        if let Some(monitor_name) = monitor_for_sink(sink, &snapshot.sources) {
            covered_monitors.push(monitor_name);
            found.push(Device { id: format!("{SINK_PREFIX}{}", sink.name), name: sink.description.clone(), way: Way::Out });
        }
    }

    for source in &snapshot.sources {
        if is_monitor_source(source, &snapshot.sinks) {
            if covered_monitors.iter().any(|covered| *covered == source.name) {
                continue;
            }
            // Orphan verified monitor source still behaves as an output monitor.
            found.push(Device { id: format!("{SOURCE_PREFIX}{}", source.name), name: source.description.clone(), way: Way::Out });
        } else {
            found.push(Device { id: format!("{SOURCE_PREFIX}{}", source.name), name: source.description.clone(), way: classify_source_way(source) });
        }
    }

    found.sort_by_key(|device| (device.way == Way::Out, device.way == Way::Room, device.name.to_lowercase()));
    found
}

/// Resolves a Waveline `Source` into an exact PulseAudio/PipeWire-Pulse source name for `parec --device=...`.
pub fn resolve_source(source: &Source, snapshot: &Snapshot) -> Result<String, ResolveError> {
    match source {
        Source::Everything => resolve_default_monitor(snapshot),
        Source::Microphone => resolve_default_microphone(snapshot),
        Source::Device(device) => resolve_device_source(device, snapshot),
        Source::App(_) | Source::Tab | Source::Here => Err(ResolveError::Unsupported),
    }
}

fn resolve_default_monitor(snapshot: &Snapshot) -> Result<String, ResolveError> {
    let default_sink = snapshot.default_sink.as_deref().ok_or(ResolveError::Missing)?;
    let sink = snapshot.sinks.iter().find(|sink| sink.name == default_sink).ok_or(ResolveError::Missing)?;
    monitor_for_sink(sink, &snapshot.sources).map(str::to_string).ok_or(ResolveError::Missing)
}

fn resolve_default_microphone(snapshot: &Snapshot) -> Result<String, ResolveError> {
    let default_source = snapshot.default_source.as_deref().ok_or(ResolveError::NoMicrophone)?;
    let source = snapshot.sources.iter().find(|source| source.name == default_source).ok_or(ResolveError::NoMicrophone)?;
    if is_monitor_source(source, &snapshot.sinks) {
        return Err(ResolveError::NoMicrophone);
    }
    Ok(source.name.clone())
}

fn resolve_device_source(wanted: &Device, snapshot: &Snapshot) -> Result<String, ResolveError> {
    if wanted.way == Way::Out {
        if let Some(sink_name) = wanted.id.strip_prefix(SINK_PREFIX) {
            if let Some(sink) = snapshot.sinks.iter().find(|sink| sink.name == sink_name) {
                return monitor_for_sink(sink, &snapshot.sources).map(str::to_string).ok_or(ResolveError::Missing);
            }
            return unique_sink_by_name(&wanted.name, snapshot);
        }
        if let Some(source_name) = wanted.id.strip_prefix(SOURCE_PREFIX) {
            let source = snapshot.sources.iter().find(|source| source.name == source_name).ok_or(ResolveError::Missing)?;
            if !is_monitor_source(source, &snapshot.sinks) {
                return Err(ResolveError::NotMonitor);
            }
            return Ok(source.name.clone());
        }
        if let Some(sink) = snapshot.sinks.iter().find(|sink| sink.name == wanted.id) {
            return monitor_for_sink(sink, &snapshot.sources).map(str::to_string).ok_or(ResolveError::Missing);
        }
        if let Some(source) = snapshot.sources.iter().find(|source| source.name == wanted.id) {
            return if is_monitor_source(source, &snapshot.sinks) { Ok(source.name.clone()) } else { Err(ResolveError::NotMonitor) };
        }
        return unique_sink_by_name(&wanted.name, snapshot);
    }

    if let Some(source_name) = wanted.id.strip_prefix(SOURCE_PREFIX) {
        if let Some(source) = snapshot.sources.iter().find(|source| source.name == source_name) {
            return Ok(source.name.clone());
        }
        return unique_input_by_name(&wanted.name, snapshot);
    }
    if wanted.id.starts_with(SINK_PREFIX) {
        return Err(ResolveError::DirectionMismatch);
    }
    if let Some(source) = snapshot.sources.iter().find(|source| source.name == wanted.id && !is_monitor_source(source, &snapshot.sinks)) {
        return Ok(source.name.clone());
    }
    unique_input_by_name(&wanted.name, snapshot)
}

fn unique_sink_by_name(name: &str, snapshot: &Snapshot) -> Result<String, ResolveError> {
    let mut matches = snapshot.sinks.iter().filter(|sink| sink.description == name);
    let first = matches.next().ok_or(ResolveError::Missing)?;
    if matches.next().is_some() {
        return Err(ResolveError::Missing);
    }
    monitor_for_sink(first, &snapshot.sources).map(str::to_string).ok_or(ResolveError::Missing)
}

fn unique_input_by_name(name: &str, snapshot: &Snapshot) -> Result<String, ResolveError> {
    let mut matches = snapshot.sources.iter().filter(|source| !is_monitor_source(source, &snapshot.sinks) && source.description == name);
    let first = matches.next().ok_or(ResolveError::Missing)?;
    if matches.next().is_some() {
        return Err(ResolveError::Missing);
    }
    Ok(first.name.clone())
}

pub fn normalize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Decodes raw little-endian stereo `f32` PCM while carrying partial bytes across reads so channels never swap.
pub fn decode_stereo_f32le(bytes: &[u8], leftover: &mut Vec<u8>, out: &mut Vec<f32>) {
    const FRAME_BYTES: usize = 8;

    let mut slice = bytes;
    if !leftover.is_empty() {
        let need = FRAME_BYTES - leftover.len();
        if slice.len() < need {
            leftover.extend_from_slice(slice);
            return;
        }
        leftover.extend_from_slice(&slice[..need]);
        let left = f32::from_le_bytes([leftover[0], leftover[1], leftover[2], leftover[3]]);
        let right = f32::from_le_bytes([leftover[4], leftover[5], leftover[6], leftover[7]]);
        out.push(normalize_sample(left));
        out.push(normalize_sample(right));
        leftover.clear();
        slice = &slice[need..];
    }

    let complete = slice.chunks_exact(FRAME_BYTES);
    let remainder = complete.remainder();
    for frame in complete {
        let left = f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
        let right = f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
        out.push(normalize_sample(left));
        out.push(normalize_sample(right));
    }
    if !remainder.is_empty() {
        leftover.extend_from_slice(remainder);
    }
}

pub fn should_retry_after_exit(had_audio: bool, immediate_failures: u32, _exit_ok: bool) -> bool {
    had_audio || immediate_failures < MAX_IMMEDIATE_FAILURES
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot() -> Snapshot {
        let info = parse_info_json(
            br#"{
                "default_sink_name": "alsa_output.Main_Deck",
                "default_source_name": "alsa_input.USB_Mic"
            }"#,
        )
        .unwrap();
        let sinks = parse_sinks_json(
            br#"[
                {
                    "name": "alsa_output.Main_Deck",
                    "description": "Main Deck Speakers",
                    "monitor_source": "alsa_output.Main_Deck.monitor",
                    "state": "RUNNING"
                },
                {
                    "name": "alsa_output.main_deck",
                    "description": "Lowercase Sink",
                    "monitor_source": "alsa_output.main_deck.monitor",
                    "state": "IDLE"
                }
            ]"#,
        )
        .unwrap();
        let sources = parse_sources_json(
            br#"[
                {
                    "name": "alsa_output.Main_Deck.monitor",
                    "description": "Monitor of Main Deck Speakers",
                    "monitor_of_sink": "alsa_output.Main_Deck",
                    "properties": { "device.class": "monitor" }
                },
                {
                    "name": "alsa_output.main_deck.monitor",
                    "description": "Monitor of Lowercase Sink",
                    "monitor_of_sink": "alsa_output.main_deck",
                    "properties": { "device.class": "monitor" }
                },
                {
                    "name": "alsa_input.USB_Mic",
                    "description": "USB Condenser Mic",
                    "monitor_of_sink": "n/a",
                    "active_port": "analog-input-mic",
                    "ports": [{ "name": "analog-input-mic", "type": "Mic" }],
                    "properties": { "device.class": "sound" }
                },
                {
                    "name": "alsa_input.Line_Box",
                    "description": "Line In (USB Box)",
                    "monitor_of_sink": "n/a",
                    "active_port": "analog-input-linein",
                    "ports": [{ "name": "analog-input-linein", "type": "Line" }],
                    "properties": { "device.class": "sound" }
                }
            ]"#,
        )
        .unwrap();
        Snapshot { default_sink: info.0, default_source: info.1, sinks, sources }
    }

    #[test]
    fn parses_info_json_and_text_fallbacks() {
        assert_eq!(parse_info_json(br#"{"default_sink_name":"SinkA","default_source_name":"@DEFAULT_SOURCE@"}"#).unwrap(), (Some("SinkA".into()), None));
        assert_eq!(parse_info_text("Server Name: PulseAudio\nDefault Sink: My_Sink\nDefault Source: n/a\n"), (Some("My_Sink".into()), None));
        assert!(parse_info_json(b"not json").is_err());
        assert!(parse_info_json(br#"[]"#).is_err());
    }

    #[test]
    fn parses_sinks_and_sources_preserving_case_and_rejecting_bad_roots() {
        assert!(parse_sinks_json(br#"{}"#).is_err());
        assert!(parse_sources_json(br#"{}"#).is_err());

        let snap = sample_snapshot();
        assert_eq!(snap.sinks.len(), 2);
        assert_eq!(snap.sinks[0].name, "alsa_output.Main_Deck");
        assert_eq!(snap.sinks[1].name, "alsa_output.main_deck");
        assert_eq!(snap.sources[2].active_port_type.as_deref(), Some("Mic"));
        assert_eq!(snap.sources[3].active_port_type.as_deref(), Some("Line"));
    }

    #[test]
    fn system_audio_uses_monitor_only_and_never_falls_back_to_mic() {
        let mut snap = sample_snapshot();
        assert_eq!(resolve_source(&Source::Everything, &snap), Ok("alsa_output.Main_Deck.monitor".into()));

        // Removing the monitor must fail cleanly instead of picking USB_Mic.
        snap.sources.retain(|source| source.name != "alsa_output.Main_Deck.monitor");
        assert_eq!(resolve_source(&Source::Everything, &snap), Err(ResolveError::Missing));

        // Asking for a real mic source with Way::Out must be refused.
        let mic_as_out = Device { id: "source:alsa_input.USB_Mic".into(), name: "USB Condenser Mic".into(), way: Way::Out };
        assert_eq!(resolve_source(&Source::Device(mic_as_out), &snap), Err(ResolveError::NotMonitor));

        // A fake `.monitor` suffix without a matching sink or monitor metadata is not accepted.
        let fake = SourceInfo {
            name: "alsa_input.Fake.monitor".into(),
            description: "Fake Mic".into(),
            monitor_of_sink: Some("n/a".into()),
            device_class: Some("sound".into()),
            form_factor: None,
            active_port_type: None,
            state: None,
        };
        assert!(!is_monitor_source(&fake, &snap.sinks));
    }

    #[test]
    fn device_ids_are_case_sensitive() {
        let snap = sample_snapshot();
        let upper = Device { id: "sink:alsa_output.Main_Deck".into(), name: "Other".into(), way: Way::Out };
        let lower = Device { id: "sink:alsa_output.main_deck".into(), name: "Other".into(), way: Way::Out };
        assert_eq!(resolve_source(&Source::Device(upper), &snap), Ok("alsa_output.Main_Deck.monitor".into()));
        assert_eq!(resolve_source(&Source::Device(lower), &snap), Ok("alsa_output.main_deck.monitor".into()));

        // Case mismatch with a non-matching fallback name must not grab the wrong sink.
        let wrong_case = Device { id: "sink:alsa_output.MAIN_DECK".into(), name: "Nonexistent".into(), way: Way::Out };
        assert_eq!(resolve_source(&Source::Device(wrong_case), &snap), Err(ResolveError::Missing));

        // Suffix fallback requires exact sink-name case.
        let monitor_wrong_case = SourceInfo {
            name: "alsa_output.MAIN_DECK.monitor".into(),
            description: "Wrong Case".into(),
            monitor_of_sink: None,
            device_class: None,
            form_factor: None,
            active_port_type: None,
            state: None,
        };
        assert!(!is_monitor_source(&monitor_wrong_case, &snap.sinks));
    }

    #[test]
    fn microphone_and_unasked_respect_explicit_selection() {
        let mut snap = sample_snapshot();
        assert_eq!(resolve_source(&Source::Microphone, &snap), Ok("alsa_input.USB_Mic".into()));

        // If default_source points at a sink monitor, Microphone refuses to pretend it is a mic.
        snap.default_source = Some("alsa_output.Main_Deck.monitor".into());
        assert_eq!(resolve_source(&Source::Microphone, &snap), Err(ResolveError::NoMicrophone));

        assert!(unasked(&Source::Everything));
        assert!(!unasked(&Source::Microphone));
        assert!(!unasked(&Source::App("spotify".into())));
        assert!(unasked(&Source::Device(Device { id: "sink:a".into(), name: "A".into(), way: Way::Out })));
        assert!(unasked(&Source::Device(Device { id: "source:a".into(), name: "A".into(), way: Way::In })));
        assert!(!unasked(&Source::Device(Device { id: "source:a".into(), name: "A".into(), way: Way::Room })));
    }

    #[test]
    fn app_and_browser_sources_are_rejected_without_fallback() {
        let snap = sample_snapshot();
        assert!(!can(&Source::App("spotify".into())));
        assert!(!can(&Source::Tab));
        assert!(!can(&Source::Here));
        assert_eq!(resolve_source(&Source::App("spotify".into()), &snap), Err(ResolveError::Unsupported));
        assert_eq!(resolve_source(&Source::Tab, &snap), Err(ResolveError::Unsupported));
        assert_eq!(resolve_source(&Source::Here, &snap), Err(ResolveError::Unsupported));
    }

    #[test]
    fn lists_outputs_and_inputs_without_duplicate_monitors() {
        let snap = sample_snapshot();
        let devices = devices_from_snapshot(&snap);
        assert_eq!(devices.len(), 4);
        assert_eq!(devices[0], Device { id: "source:alsa_input.Line_Box".into(), name: "Line In (USB Box)".into(), way: Way::In });
        assert_eq!(devices[1], Device { id: "source:alsa_input.USB_Mic".into(), name: "USB Condenser Mic".into(), way: Way::Room });
        assert_eq!(devices[2], Device { id: "sink:alsa_output.main_deck".into(), name: "Lowercase Sink".into(), way: Way::Out });
        assert_eq!(devices[3], Device { id: "sink:alsa_output.Main_Deck".into(), name: "Main Deck Speakers".into(), way: Way::Out });

        let mismatched = Device { id: "sink:alsa_output.Main_Deck".into(), name: "Main Deck Speakers".into(), way: Way::In };
        assert_eq!(resolve_source(&Source::Device(mismatched), &snap), Err(ResolveError::DirectionMismatch));
    }

    #[test]
    fn decodes_and_normalizes_split_stereo_f32le_frames() {
        let mut bytes = Vec::new();
        for sample in [0.5f32, -0.5, 2.5, -3.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25] {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let mut leftover = Vec::new();
        let mut out = Vec::new();
        decode_stereo_f32le(&bytes[..5], &mut leftover, &mut out);
        assert!(out.is_empty());
        assert_eq!(leftover.len(), 5);
        decode_stereo_f32le(&bytes[5..19], &mut leftover, &mut out);
        decode_stereo_f32le(&bytes[19..], &mut leftover, &mut out);
        assert!(leftover.is_empty());
        assert_eq!(out, vec![0.5, -0.5, 1.0, -1.0, 0.0, 0.0, 0.0, 0.25]);
    }

    #[test]
    fn parec_args_keep_device_names_safe_and_raw_float32le() {
        let args = parec_args("-weird.sink.monitor");
        assert!(args.contains(&"--raw".to_string()));
        assert!(args.contains(&"--format=float32le".to_string()));
        assert!(args.contains(&format!("--rate={RATE}")));
        assert!(args.contains(&"--channels=2".to_string()));
        assert!(args.contains(&"--device=-weird.sink.monitor".to_string()));
    }

    #[test]
    fn retry_policy_stops_immediate_failure_loops() {
        assert!(should_retry_after_exit(false, 1, false));
        assert!(should_retry_after_exit(false, 2, false));
        assert!(!should_retry_after_exit(false, 3, false));
        assert!(should_retry_after_exit(true, 99, false));
    }
}
