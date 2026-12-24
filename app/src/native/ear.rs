//! Hears what this computer plays, the moment it plays it: all of it, one app alone, or the microphone.
//! Nothing is recorded or kept: only the last tenth of a second is held, and the next one writes over it.

use crate::sound::{Player, Source, State, Trouble, RATE};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use studio::hearing::{Tail, LONGEST};

/// Windows lets an app listen without asking anybody.
pub const ASKS: bool = false;
/// What there is to listen to first.
pub const USUAL: Source = Source::Everything;

/// What there is besides the apps: where it comes from, what it is called, and what that means.
pub const REST: &[(Source, &str, &str)] =
    &[(Source::Everything, "Everything", "All this computer plays"), (Source::Microphone, "Microphone", "The room you are in")];
pub fn can(_: &Source) -> bool {
    true
}

/// Said over the list.
pub const ABOUT: &str = "Pick one app and calls, games and everything else stay out of the picture. A browser is one app, with all its tabs.";

pub struct Ear {
    tail: Arc<Mutex<Tail>>,
    state: Arc<Mutex<State>>,
    /// Counts up with every start and stop, so that a thread knows when it is no longer the one that is wanted.
    current: Arc<AtomicU64>,
    source: Option<Source>,
}

fn open<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Ear {
    pub fn new() -> Self {
        Self { tail: Arc::new(Mutex::new(Tail::new(LONGEST * 4))), state: Arc::default(), current: Arc::default(), source: None }
    }

    /// The sound itself, for whoever looks at it. Hold it briefly: new sound waits for it.
    pub fn share(&self) -> Arc<Mutex<Tail>> {
        self.tail.clone()
    }

    pub fn state(&self) -> State {
        *open(&self.state)
    }

    pub fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    /// Samples a second of what is heard.
    pub fn rate(&self) -> f64 {
        f64::from(RATE)
    }

    /// Whether how loud it is can be set here. Every app has its own loudness.
    pub fn has_volume(&self) -> bool {
        false
    }

    pub fn volume(&self, _: f64) {}

    /// What came of asking. Nobody has to be asked.
    pub fn answer(&mut self) -> Option<Result<Source, (Source, Trouble)>> {
        None
    }

    pub fn stop(&mut self) {
        self.current.fetch_add(1, Ordering::SeqCst);
        self.source = None;
        *open(&self.state) = State::Off;
        open(&self.tail).forget();
    }

    pub fn listen(&mut self, source: Source) {
        self.stop();
        *open(&self.state) = State::Waiting;
        self.source = Some(source.clone());
        let mine = self.current.load(Ordering::SeqCst);
        let (current, state, tail) = (self.current.clone(), self.state.clone(), self.tail.clone());
        let hearer = Hearer {
            wanted: Box::new(move || current.load(Ordering::SeqCst) == mine),
            tell: Box::new(move |now| *open(&state) = now),
            hear: Box::new(move |piece| open(&tail).extend(piece)),
        };
        let started = std::thread::Builder::new().name("ear".into()).spawn(move || {
            if std::env::var("WAVELINE_TEST").is_ok_and(|kind| kind == "tone") {
                return tone(&hearer);
            }
            platform::follow(&source, &hearer);
        });
        if started.is_err() {
            self.stop();
        }
    }
}

#[cfg(windows)]
pub use platform::{name, stereo};

/// What a listening thread is handed.
struct Hearer {
    wanted: Box<dyn Fn() -> bool + Send>,
    tell: Box<dyn Fn(State) + Send>,
    hear: Box<dyn Fn(&[f32]) + Send>,
}

/// The apps that can be listened to alone, the ones that play first.
#[derive(Default)]
pub struct Players {
    found: Arc<Mutex<Vec<Player>>>,
    looked: Option<Instant>,
}

impl Players {
    /// Looked for again every other second for as long as somebody asks.
    pub fn look(&mut self) -> Vec<Player> {
        if self.looked.is_none_or(|looked| looked.elapsed() > Duration::from_secs(2)) {
            self.looked = Some(Instant::now());
            let place = self.found.clone();
            let _ = std::thread::Builder::new().name("players".into()).spawn(move || {
                let found = platform::players();
                *open(&place) = found;
            });
        }
        self.known()
    }

    pub fn known(&self) -> Vec<Player> {
        open(&self.found).clone()
    }
}

/// A made-up sound for tests, which may not make a real one: a low tone that beats twice a second.
fn tone(hearer: &Hearer) {
    (hearer.tell)(State::Hearing);
    let step = RATE as usize / 100;
    let started = std::time::Instant::now();
    let mut at = 0usize;
    while (hearer.wanted)() {
        let piece: Vec<f32> = (at..at + step)
            .flat_map(|i| {
                let t = i as f32 / RATE as f32;
                let value = (t * 110.0 * std::f32::consts::TAU).sin() * (-6.0 * (t * 2.0).fract()).exp() * 0.8;
                [value, value]
            })
            .collect();
        (hearer.hear)(&piece);
        at += step;
        let due = std::time::Duration::from_secs_f64(at as f64 / f64::from(RATE));
        std::thread::sleep(due.saturating_sub(started.elapsed()));
    }
}

#[cfg(windows)]
mod platform {
    use super::{Hearer, Player, Source, State, RATE};
    use std::collections::HashMap;
    use std::sync::mpsc::{channel, Sender};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Ref, Result, GUID, HRESULT, HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
    use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::System::Variant::VT_BLOB;

    /// How often new sound is fetched. Short enough that the picture keeps up with the music.
    const BEAT: Duration = Duration::from_millis(5);
    /// How often it checks that it still listens to the right thing.
    const LOOK: Duration = Duration::from_millis(500);
    const FLOAT: GUID = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;

    /// Listens until nobody wants it any more, and moves along: headphones in, speakers off, the app closed and opened.
    pub fn follow(source: &Source, hearer: &Hearer) {
        // SAFETY: COM is set up once for this thread, used only on it, and closed after everything made here is gone.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            while (hearer.wanted)() {
                if let Ok(tap) = Tap::open(source) {
                    if (hearer.wanted)() {
                        (hearer.tell)(State::Hearing);
                    }
                    tap.run(hearer);
                }
                if (hearer.wanted)() {
                    (hearer.tell)(State::Waiting);
                    std::thread::sleep(LOOK / 2);
                }
            }
            CoUninitialize();
        }
    }

    /// What it listens to, to notice when that is gone.
    enum Place {
        Device(IMMDeviceEnumerator, EDataFlow, HSTRING),
        Process(HANDLE),
    }

    struct Tap {
        place: Place,
        client: IAudioClient,
        capture: IAudioCaptureClient,
    }

    impl Tap {
        unsafe fn open(source: &Source) -> Result<Self> {
            let gone = || windows::core::Error::from_hresult(HRESULT(-1));
            let (place, client, flags) = match source {
                Source::App(program) => {
                    let id = Processes::now()?.root_of(program).ok_or_else(gone)?;
                    let process = OpenProcess(PROCESS_SYNCHRONIZE, false, id)?;
                    let place = Place::Process(process);
                    (place, one_app(id)?, AUDCLNT_STREAMFLAGS_LOOPBACK)
                }
                // Only a browser has tabs to hand over.
                Source::Tab | Source::Here => return Err(gone()),
                Source::Everything | Source::Microphone => {
                    let (flow, flags) = if *source == Source::Everything { (eRender, AUDCLNT_STREAMFLAGS_LOOPBACK) } else { (eCapture, 0) };
                    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let device = devices.GetDefaultAudioEndpoint(flow, eConsole)?;
                    let id = name(&device)?;
                    (Place::Device(devices, flow, id), device.Activate(CLSCTX_ALL, None)?, flags)
                }
            };
            let format = stereo(RATE);
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                // A fifth of a second, counted in tenths of a microsecond: room for a computer that is busy.
                2_000_000,
                0,
                &raw const format.Format,
                None,
            )?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self { place, client, capture })
        }

        /// Comes back when nobody listens any more, or when the sound should be looked for again.
        unsafe fn run(&self, hearer: &Hearer) {
            let mut heard: Vec<f32> = Vec::with_capacity(8192);
            let mut looked = Instant::now();
            while (hearer.wanted)() {
                std::thread::sleep(BEAT);
                heard.clear();
                if self.fetch(&mut heard).is_err() {
                    return;
                }
                if !heard.is_empty() && (hearer.wanted)() {
                    (hearer.hear)(&heard);
                }
                if looked.elapsed() > LOOK {
                    looked = Instant::now();
                    if self.gone() {
                        return;
                    }
                }
            }
        }

        unsafe fn gone(&self) -> bool {
            match &self.place {
                Place::Device(devices, flow, id) => {
                    devices.GetDefaultAudioEndpoint(*flow, eConsole).and_then(|device| name(&device)).is_ok_and(|now| now != *id)
                }
                Place::Process(process) => WaitForSingleObject(*process, 0) != WAIT_TIMEOUT,
            }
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

    impl Drop for Place {
        fn drop(&mut self) {
            if let Self::Process(process) = self {
                // SAFETY: opened by `Tap::open`, and closed only here.
                let _ = unsafe { CloseHandle(*process) };
            }
        }
    }

    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Ready(Sender<()>);
    impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
        fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
            let _ = self.0.send(());
            Ok(())
        }
    }

    /// The sound of one program and of everything it started, before it is mixed with the rest.
    unsafe fn one_app(id: u32) -> Result<IAudioClient> {
        let mut ask = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: id,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };
        // Only borrows `ask`, so it may not be cleaned up the way such a value usually is.
        let ask = std::mem::ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&ask) as u32, pBlobData: (&raw mut ask).cast() } },
                    ..Default::default()
                }),
            },
        });
        let (ready, wait) = channel();
        let handler: IActivateAudioInterfaceCompletionHandler = Ready(ready).into();
        let asked = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&raw const *ask), &handler)?;
        let _ = wait.recv_timeout(Duration::from_secs(5));
        let (mut result, mut client) = (HRESULT(-1), None);
        asked.GetActivateResult(&mut result, &mut client)?;
        result.ok()?;
        client.ok_or_else(|| windows::core::Error::from_hresult(HRESULT(-1)))?.cast()
    }

    /// Every program that runs: its name in small letters, and who started it.
    struct Processes(HashMap<u32, (String, u32)>);

    impl Processes {
        unsafe fn now() -> Result<Self> {
            let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut all = HashMap::new();
            let mut more = Process32FirstW(list, &mut entry);
            while more.is_ok() {
                let long = entry.szExeFile.iter().position(|letter| *letter == 0).unwrap_or(entry.szExeFile.len());
                all.insert(entry.th32ProcessID, (String::from_utf16_lossy(&entry.szExeFile[..long]).to_lowercase(), entry.th32ParentProcessID));
                more = Process32NextW(list, &mut entry);
            }
            let _ = CloseHandle(list);
            Ok(Self(all))
        }

        /// Apps split themselves into many programs of the same name. The first of them started the others.
        fn first(&self, mut id: u32) -> u32 {
            for _ in 0..32 {
                let Some((name, parent)) = self.0.get(&id) else { break };
                if *parent == id || self.0.get(parent).is_none_or(|(other, _)| other != name) {
                    break;
                }
                id = *parent;
            }
            id
        }

        /// The first of a program that has started the most others, which is the app itself.
        fn root_of(&self, program: &str) -> Option<u32> {
            let mut votes: HashMap<u32, usize> = HashMap::new();
            for (id, _) in self.0.iter().filter(|(_, (name, _))| name == program) {
                *votes.entry(self.first(*id)).or_default() += 1;
            }
            votes.into_iter().max_by_key(|(id, count)| (*count, std::cmp::Reverse(*id))).map(|(id, _)| id)
        }
    }

    pub fn players() -> Vec<Player> {
        // SAFETY: called from threads of our own, where setting COM up twice does no harm.
        unsafe {
            let ours = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let mut found: Vec<Player> = vec![];
            let _ = look_for(&mut found);
            if ours {
                CoUninitialize();
            }
            found.sort_by(|a, b| b.plays.cmp(&a.plays).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            found
        }
    }

    unsafe fn look_for(found: &mut Vec<Player>) -> Result<()> {
        let processes = Processes::now()?;
        let own = std::process::id();
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..all.GetCount()? {
            let Ok(sessions) = all.Item(i)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|manager| manager.GetSessionEnumerator()) else {
                continue;
            };
            for i in 0..sessions.GetCount()? {
                let Ok(session) = sessions.GetSession(i).and_then(|session| session.cast::<IAudioSessionControl2>()) else { continue };
                // S_OK means these are the sounds of Windows itself.
                if session.IsSystemSoundsSession().0 == 0 {
                    continue;
                }
                let (Ok(id), Ok(state)) = (session.GetProcessId(), session.GetState()) else { continue };
                let Some((program, _)) = processes.0.get(&id).filter(|_| id != own && id != 0) else { continue };
                let plays = state == AudioSessionStateActive;
                match found.iter_mut().find(|player| player.program == *program) {
                    Some(player) => player.plays |= plays,
                    None => found.push(Player { name: called(id, program), program: program.clone(), plays }),
                }
            }
        }
        Ok(())
    }

    /// The name an app gives itself, or the one of its file.
    unsafe fn called(id: u32, program: &str) -> String {
        let path = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok().and_then(|process| {
            let mut path = [0u16; 1024];
            let mut long = path.len() as u32;
            let got = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut long);
            let _ = CloseHandle(process);
            got.ok().map(|()| HSTRING::from_wide(&path[..long as usize]))
        });
        let stem = program.trim_end_matches(".exe");
        path.and_then(|path| described(&path)).unwrap_or_else(|| {
            let mut letters = stem.chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        })
    }

    unsafe fn described(path: &HSTRING) -> Option<String> {
        let size = GetFileVersionInfoSizeW(path, None);
        let mut about = vec![0u8; size as usize];
        GetFileVersionInfoW(path, None, size, about.as_mut_ptr().cast()).ok()?;
        let look = |what: &str| -> Option<(*const u16, usize)> {
            let (mut at, mut long) = (std::ptr::null_mut(), 0);
            VerQueryValueW(about.as_ptr().cast(), &HSTRING::from(what), &mut at, &mut long)
                .as_bool()
                .then_some((at.cast_const().cast::<u16>(), long as usize))
                .filter(|(at, long)| !at.is_null() && *long > 0)
        };
        let (language, _) = look("\\VarFileInfo\\Translation").filter(|(_, long)| *long >= 4)?;
        let (language, letters) = (*language, *language.add(1));
        let (name, long) = look(&format!("\\StringFileInfo\\{language:04x}{letters:04x}\\FileDescription"))?;
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(name, long));
        let name = name.trim_end_matches('\0').trim();
        (!name.is_empty()).then(|| name.to_string())
    }

    /// # Safety
    /// Windows' objects have to be switched on for this thread.
    pub unsafe fn name(device: &IMMDevice) -> Result<HSTRING> {
        let id = device.GetId()?;
        let name = id.to_hstring();
        CoTaskMemFree(Some(id.as_ptr().cast()));
        Ok(name)
    }

    pub fn stereo(rate: u32) -> WAVEFORMATEXTENSIBLE {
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
    use super::{Hearer, Player, Source, State};
    pub fn follow(_: &Source, hearer: &Hearer) {
        (hearer.tell)(State::Waiting);
    }
    pub fn players() -> Vec<Player> {
        vec![]
    }
}
