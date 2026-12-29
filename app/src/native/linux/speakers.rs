//! The speakers of a Linux machine: PulseAudio or PipeWire-Pulse through `libpulse-simple.so.0`, loaded at runtime so
//! Waveline stays silent and keeps playing even when no audio server or library is installed.

use super::{open, play, wanted, Desk, Nothing, Speakers};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use studio::tail::Tail;

/// Runtime soname for PulseAudio's simple playback library (also provided by PipeWire-Pulse).
const PULSE_SIMPLE_SONAME: &CStr = c"libpulse-simple.so.0";

const RTLD_NOW: c_int = 2;
const RTLD_LOCAL: c_int = 0;

/// `pa_sample_format_t` native-endian 32-bit float.
#[cfg(target_endian = "little")]
const PA_SAMPLE_FLOAT32NE: c_int = 5;
#[cfg(target_endian = "big")]
const PA_SAMPLE_FLOAT32NE: c_int = 6;

/// `pa_stream_direction_t::PA_STREAM_PLAYBACK`.
const PA_STREAM_PLAYBACK: c_int = 1;
/// `pa_error_code_t::PA_ERR_NODATA` (timing info not ready yet right after open/flush).
const PA_ERR_NODATA: c_int = 16;

/// So many times in a row it asks again soon, and after that less often.
const SOON: u32 = 5;
/// A stream that breaks sooner than this never really worked.
const HEALTHY_AFTER: Duration = Duration::from_secs(1);
/// If no audio has been written for this long (well past the 60 ms target buffer), treat residual latency as idle.
const IDLE_CUTOFF: Duration = Duration::from_millis(250);

#[link(name = "dl")]
extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Opaque `pa_simple` handle.
#[repr(C)]
struct PaSimple {
    _private: [u8; 0],
}

/// Matches `pa_sample_spec` in `<pulse/sample.h>`.
#[repr(C)]
struct PaSampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

/// Matches `pa_buffer_attr` in `<pulse/def.h>`.
#[repr(C)]
struct PaBufferAttr {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

type PaSimpleNewFn = unsafe extern "C" fn(
    server: *const c_char,
    name: *const c_char,
    dir: c_int,
    dev: *const c_char,
    stream_name: *const c_char,
    ss: *const PaSampleSpec,
    map: *const c_void,
    attr: *const PaBufferAttr,
    error: *mut c_int,
) -> *mut PaSimple;
type PaSimpleFreeFn = unsafe extern "C" fn(s: *mut PaSimple);
type PaSimpleWriteFn = unsafe extern "C" fn(s: *mut PaSimple, data: *const c_void, bytes: usize, error: *mut c_int) -> c_int;
type PaSimpleGetLatencyFn = unsafe extern "C" fn(s: *mut PaSimple, error: *mut c_int) -> u64;
type PaSimpleFlushFn = unsafe extern "C" fn(s: *mut PaSimple, error: *mut c_int) -> c_int;

struct PulseLib {
    new: PaSimpleNewFn,
    free: PaSimpleFreeFn,
    write: PaSimpleWriteFn,
    get_latency: PaSimpleGetLatencyFn,
    flush: PaSimpleFlushFn,
}

static PULSE_LIB: OnceLock<Option<PulseLib>> = OnceLock::new();

fn load_pulse() -> Option<&'static PulseLib> {
    PULSE_LIB
        .get_or_init(|| {
            // SAFETY: `PULSE_SIMPLE_SONAME` is a static NUL-terminated string. The library stays mapped for the process
            // lifetime so function pointers remain valid and TLS-heavy PulseAudio globals are never dlclosed mid-run.
            unsafe {
                let handle = dlopen(PULSE_SIMPLE_SONAME.as_ptr(), RTLD_NOW | RTLD_LOCAL);
                if handle.is_null() {
                    return None;
                }
                let sym = |name: &CStr| {
                    let ptr = dlsym(handle, name.as_ptr());
                    (!ptr.is_null()).then_some(ptr)
                };
                // SAFETY: each symbol name matches the exact documented ABI in `<pulse/simple.h>`.
                Some(PulseLib {
                    new: std::mem::transmute::<*mut c_void, PaSimpleNewFn>(sym(c"pa_simple_new")?),
                    free: std::mem::transmute::<*mut c_void, PaSimpleFreeFn>(sym(c"pa_simple_free")?),
                    write: std::mem::transmute::<*mut c_void, PaSimpleWriteFn>(sym(c"pa_simple_write")?),
                    get_latency: std::mem::transmute::<*mut c_void, PaSimpleGetLatencyFn>(sym(c"pa_simple_get_latency")?),
                    flush: std::mem::transmute::<*mut c_void, PaSimpleFlushFn>(sym(c"pa_simple_flush")?),
                })
            }
        })
        .as_ref()
}

fn buffer_attr(rate: u32) -> PaBufferAttr {
    let frame_bytes = size_of::<[f32; 2]>() as u32;
    // Target 60 ms to match `room` in `player.rs`, with 120 ms headroom so writes stay smooth.
    let target_bytes = ((f64::from(rate) * 0.06) as u32).max(1).saturating_mul(frame_bytes);
    PaBufferAttr {
        maxlength: target_bytes.saturating_mul(2),
        tlength: target_bytes,
        // Start immediately on the first written frames and output silence on underrun rather than stalling.
        prebuf: 0,
        minreq: u32::MAX,
        fragsize: u32::MAX,
    }
}

/// How long it plays to nobody before it asks for speakers again: soon at first, and never not at all. A sound server that
/// was started again, or a computer that slept, must not leave Waveline silent until somebody opens it anew.
fn pause(failures: u32) -> Duration {
    if failures < SOON {
        Duration::from_secs(3)
    } else {
        Duration::from_secs(10)
    }
}

pub fn run(desk: &(Mutex<Desk>, Condvar), tail: &Mutex<Tail>) {
    let lib = load_pulse();
    let mut failures = 0u32;
    // Speakers that open and break at once are left alone for a moment as well.
    let mut rests = false;
    while let Some(supply) = wanted(desk) {
        let device = lib.filter(|_| !std::mem::take(&mut rests)).and_then(|lib| Device::open(lib, supply.rate));
        open(&desk.0).mute = device.is_none();
        let Some(device) = device else {
            failures = failures.saturating_add(1);
            let nothing = Nothing { rate: f64::from(supply.rate), wrote: 0.into(), began: Instant::now() };
            play(&Silent(nothing, lib.map(|_| pause(failures))), desk, tail, &supply);
            continue;
        };
        let opened_at = Instant::now();
        play(&device, desk, tail, &supply);
        rests = device.failed.get() && opened_at.elapsed() < HEALTHY_AFTER;
        failures = if rests { failures.saturating_add(1) } else { 0 };
    }
}

/// Keeps the time without speakers, and says after a while that it is worth asking for some again.
struct Silent(Nothing, Option<Duration>);

impl Speakers for Silent {
    fn waiting(&self) -> Result<usize, ()> {
        self.0.waiting()
    }

    fn write(&self, frames: &[[f32; 2]]) -> Result<(), ()> {
        self.0.write(frames)
    }

    fn flush(&self) {
        self.0.flush();
    }

    fn moved(&self) -> bool {
        self.1.is_some_and(|pause| self.0.began.elapsed() >= pause)
    }
}

struct Device {
    lib: &'static PulseLib,
    handle: *mut PaSimple,
    rate: u32,
    written: Cell<usize>,
    last_write: Cell<Instant>,
    est_end: Cell<Instant>,
    failed: Cell<bool>,
}

impl Device {
    fn open(lib: &'static PulseLib, rate: u32) -> Option<Self> {
        if rate == 0 {
            return None;
        }
        let spec = PaSampleSpec { format: PA_SAMPLE_FLOAT32NE, rate, channels: 2 };
        let attr = buffer_attr(rate);
        let mut error: c_int = 0;
        // SAFETY: all pointers passed to `pa_simple_new` are valid for the duration of the call; `map` and `server`
        // and `dev` are null to select the server's defaults and stereo channel map.
        let handle = unsafe {
            (lib.new)(
                std::ptr::null(),
                c"Waveline".as_ptr(),
                PA_STREAM_PLAYBACK,
                std::ptr::null(),
                c"Music".as_ptr(),
                &spec,
                std::ptr::null(),
                &attr,
                &mut error,
            )
        };
        if handle.is_null() {
            return None;
        }
        let now = Instant::now();
        Some(Self { lib, handle, rate, written: Cell::new(0), last_write: Cell::new(now), est_end: Cell::new(now), failed: Cell::new(false) })
    }
}

impl Speakers for Device {
    fn waiting(&self) -> Result<usize, ()> {
        let written = self.written.get();
        if written == 0 {
            return Ok(0);
        }
        let now = Instant::now();
        let mut error: c_int = 0;
        // SAFETY: `self.handle` is valid and `error` points to initialized stack storage.
        let latency_us = unsafe { (self.lib.get_latency)(self.handle, &mut error) };
        if latency_us == u64::MAX {
            if error == PA_ERR_NODATA {
                let rem = self.est_end.get().saturating_duration_since(now).as_secs_f64();
                let frames = (rem * f64::from(self.rate)).round() as usize;
                return Ok(frames.min(written));
            }
            self.failed.set(true);
            return Err(());
        }
        self.est_end.set(now + Duration::from_micros(latency_us));
        if now.saturating_duration_since(self.last_write.get()) > IDLE_CUTOFF {
            return Ok(0);
        }
        let frames = ((latency_us as f64 * f64::from(self.rate)) / 1_000_000.0).round() as usize;
        Ok(frames.min(written))
    }

    fn write(&self, frames: &[[f32; 2]]) -> Result<(), ()> {
        if frames.is_empty() {
            return Ok(());
        }
        let silence;
        let payload = if cfg!(feature = "rehearsal") {
            silence = vec![[0.0f32; 2]; frames.len()];
            silence.as_slice()
        } else {
            frames
        };
        let mut error: c_int = 0;
        // SAFETY: `self.handle` is valid and `payload` points to `size_of_val(payload)` readable bytes.
        let rc = unsafe { (self.lib.write)(self.handle, payload.as_ptr().cast(), size_of_val(payload), &mut error) };
        if rc < 0 {
            self.failed.set(true);
            return Err(());
        }
        let now = Instant::now();
        self.written.set(self.written.get().saturating_add(frames.len()));
        self.last_write.set(now);
        let dur = Duration::from_secs_f64(frames.len() as f64 / f64::from(self.rate));
        self.est_end.set(self.est_end.get().max(now) + dur);
        Ok(())
    }

    fn flush(&self) {
        if self.written.get() == 0 {
            return;
        }
        let mut error: c_int = 0;
        // SAFETY: `self.handle` is valid and `error` points to initialized stack storage.
        if unsafe { (self.lib.flush)(self.handle, &mut error) } < 0 {
            self.failed.set(true);
        }
        self.written.set(0);
        self.est_end.set(Instant::now());
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: `self.handle` is owned exclusively by `self` and freed once here.
        unsafe {
            if !self.failed.get() && self.written.get() > 0 {
                let mut error: c_int = 0;
                let _ = (self.lib.flush)(self.handle, &mut error);
            }
            (self.lib.free)(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_abi_layout_matches_c_headers() {
        assert_eq!((size_of::<PaSampleSpec>(), align_of::<PaSampleSpec>()), (12, 4));
        assert_eq!((size_of::<PaBufferAttr>(), align_of::<PaBufferAttr>()), (20, 4));
        assert_eq!(PA_STREAM_PLAYBACK, 1);
        assert_eq!(PA_ERR_NODATA, 16);
    }

    #[test]
    fn buffer_attr_targets_sixty_ms_without_prebuf_stall() {
        let attr = buffer_attr(48_000);
        assert_eq!(attr.tlength, 2880 * 8);
        assert_eq!(attr.maxlength, attr.tlength * 2);
        assert_eq!(attr.prebuf, 0);
        assert_eq!(attr.minreq, u32::MAX);
        assert_eq!(attr.fragsize, u32::MAX);
    }

    #[test]
    fn speakers_are_asked_for_again_however_often_that_failed() {
        let nothing = |ago: u64| Nothing { rate: 48_000.0, wrote: 0.into(), began: Instant::now() - Duration::from_secs(ago) };
        for failures in [1, 3, 4, 5, 6, 1000, u32::MAX] {
            assert!(Silent(nothing(11), Some(pause(failures))).moved(), "never again after {failures}");
            assert!(!Silent(nothing(1), Some(pause(failures))).moved());
        }
        // Without the library no asking helps.
        assert!(!Silent(nothing(1000), None).moved());
    }

    #[test]
    fn pulse_simple_smoke_on_private_server() {
        // Explicit opt-in only, against an isolated dummy/null-sink server pointed to by PULSE_SERVER.
        if std::env::var_os("WAVELINE_TEST_PULSE").is_none() || std::env::var_os("PULSE_SERVER").is_none() {
            return;
        }
        let lib = load_pulse().expect("libpulse-simple.so.0 should load");
        let device = Device::open(lib, 48_000).expect("private PulseAudio server should accept stream");
        assert_eq!(device.waiting(), Ok(0));
        let silence = vec![[0.0f32; 2]; 480];
        device.write(&silence).expect("write to private PulseAudio server");
        assert!(device.waiting().is_ok());
        device.flush();
        assert_eq!(device.waiting(), Ok(0));
    }
}
