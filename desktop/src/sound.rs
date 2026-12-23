//! Hears everything the computer plays, the moment it plays it, by reading along with the speakers or headphones that
//! are in use. Nothing is recorded or kept: each piece goes to the page and is forgotten.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::State;

/// Counts up with every start and stop, so that an ear knows when it is no longer the one that is wanted.
#[derive(Default)]
pub struct Ear(Arc<AtomicU64>);

/// Starts listening and sends each piece to `channel` as pairs of `f32`, left and right, at `rate`.
/// Only comes back once there is something to listen to.
#[tauri::command(async)]
pub fn listen(rate: u32, channel: Channel<InvokeResponseBody>, ear: State<'_, Ear>) -> Result<u64, String> {
    if !(8_000..=384_000).contains(&rate) {
        return Err(format!("{rate} is no sound rate"));
    }
    let current = ear.0.clone();
    let mine = current.fetch_add(1, Ordering::SeqCst) + 1;
    let (ready, started) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("ear".into())
        .spawn(move || {
            let wanted = || current.load(Ordering::SeqCst) == mine;
            let send = |piece: &[f32]| channel.send(InvokeResponseBody::Raw(piece.iter().flat_map(|value| value.to_le_bytes()).collect())).is_ok();
            if std::env::var("WAVELINE_TEST").is_ok_and(|kind| kind == "tone") {
                let _ = ready.send(Ok(()));
                return tone(rate, wanted, send);
            }
            platform::follow(rate, wanted, send, |result| drop(ready.send(result)));
        })
        .map_err(|error| error.to_string())?;
    started.recv().map_err(|error| error.to_string())??;
    Ok(mine)
}

/// Stops listening, unless something newer is listening already.
#[tauri::command]
pub fn deafen(id: u64, ear: State<'_, Ear>) {
    let _ = ear.0.compare_exchange(id, id + 1, Ordering::SeqCst, Ordering::SeqCst);
}

/// A made-up sound for tests, which may not make a real one: a low tone that beats twice a second.
fn tone(rate: u32, wanted: impl Fn() -> bool, send: impl Fn(&[f32]) -> bool) {
    let step = rate as usize / 100;
    let started = std::time::Instant::now();
    let mut at = 0usize;
    while wanted() {
        let piece: Vec<f32> = (at..at + step)
            .flat_map(|i| {
                let t = i as f32 / rate as f32;
                let value = (t * 110.0 * std::f32::consts::TAU).sin() * (-6.0 * (t * 2.0).fract()).exp() * 0.8;
                [value, value]
            })
            .collect();
        if !send(&piece) {
            return;
        }
        at += step;
        let due = std::time::Duration::from_secs_f64(at as f64 / f64::from(rate));
        std::thread::sleep(due.saturating_sub(started.elapsed()));
    }
}

#[cfg(windows)]
mod platform {
    use std::time::{Duration, Instant};
    use windows::core::{Result, GUID, HSTRING};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
    use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    use windows::Win32::System::Com::*;

    /// How often new sound is fetched. Short enough that the picture keeps up with the music.
    const BEAT: Duration = Duration::from_millis(5);
    const LOOK: Duration = Duration::from_millis(500);

    /// Listens to whatever the default speakers are, and moves along when that changes: headphones in, speakers off.
    pub fn follow(rate: u32, wanted: impl Fn() -> bool, send: impl Fn(&[f32]) -> bool, started: impl Fn(std::result::Result<(), String>)) {
        // SAFETY: COM is set up once for this thread, used only on it, and closed after everything made here is gone.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut told = false;
            while wanted() {
                match Tap::open(rate) {
                    Ok(tap) => {
                        if !told {
                            told = true;
                            started(Ok(()));
                        }
                        if !tap.run(&wanted, &send) {
                            break;
                        }
                    }
                    Err(error) if !told => {
                        started(Err(error.message()));
                        break;
                    }
                    // Between two devices there may be none for a moment.
                    Err(_) => std::thread::sleep(LOOK),
                }
            }
            CoUninitialize();
        }
    }

    struct Tap {
        devices: IMMDeviceEnumerator,
        id: HSTRING,
        client: IAudioClient,
        capture: IAudioCaptureClient,
    }

    impl Tap {
        unsafe fn open(rate: u32) -> Result<Self> {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let id = name(&device)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = stereo(rate);
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                // A fifth of a second, counted in tenths of a microsecond: room for a computer that is busy.
                2_000_000,
                0,
                &raw const format.Format,
                None,
            )?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self { devices, id, client, capture })
        }

        /// False when nobody listens any more, true when the sound should be looked for again.
        unsafe fn run(&self, wanted: &impl Fn() -> bool, send: &impl Fn(&[f32]) -> bool) -> bool {
            let mut heard: Vec<f32> = Vec::with_capacity(8192);
            let mut looked = Instant::now();
            while wanted() {
                std::thread::sleep(BEAT);
                heard.clear();
                if self.fetch(&mut heard).is_err() {
                    return true;
                }
                if !heard.is_empty() && !send(&heard) {
                    return false;
                }
                if looked.elapsed() > LOOK {
                    looked = Instant::now();
                    let now = self.devices.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|device| name(&device));
                    if now.is_ok_and(|now| now != self.id) {
                        return true;
                    }
                }
            }
            false
        }

        unsafe fn fetch(&self, heard: &mut Vec<f32>) -> Result<()> {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let count = frames as usize * 2;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    heard.resize(heard.len() + count, 0.0);
                } else {
                    heard.extend_from_slice(std::slice::from_raw_parts(data.cast::<f32>(), count));
                }
                self.capture.ReleaseBuffer(frames)?;
            }
            Ok(())
        }
    }

    impl Drop for Tap {
        fn drop(&mut self) {
            // SAFETY: the client was started by `open`; stopping it twice would do no harm either.
            let _ = unsafe { self.client.Stop() };
        }
    }

    unsafe fn name(device: &IMMDevice) -> Result<HSTRING> {
        let id = device.GetId()?;
        let name = id.to_hstring();
        CoTaskMemFree(Some(id.as_ptr().cast()));
        Ok(name)
    }

    fn stereo(rate: u32) -> WAVEFORMATEXTENSIBLE {
        const FLOAT: GUID = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
                nChannels: 2,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 22,
            },
            Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
            // Front left and front right.
            dwChannelMask: 3,
            SubFormat: FLOAT,
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn follow(_: u32, _: impl Fn() -> bool, _: impl Fn(&[f32]) -> bool, started: impl Fn(Result<(), String>)) {
        started(Err("Waveline can only hear the whole computer on Windows so far.".into()));
    }
}
