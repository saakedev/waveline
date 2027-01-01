//! Hears what this computer plays, the moment it plays it: all of it, one app alone, the microphone, or whatever else is
//! plugged in.
//! Nothing is recorded or kept: only the last tenth of a second is held, and the next one writes over it.

use crate::sound::{Device, Player, Source, State, Trouble, RATE};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use studio::tail::{Tail, LONGEST};

/// Windows lets an app listen without asking anybody.
pub const ASKS: bool = false;
/// What there is to listen to first.
pub const USUAL: Source = Source::Everything;

/// What there is besides the apps: where it comes from, what it is called, and what that means.
pub const REST: &[(Source, &str, &str)] = &[
    (Source::Everything, "Automatic", "Follow the playing app when possible"),
    (Source::Mix, "Everything", "All sound on the default output"),
    (Source::Microphone, "Microphone", "The room you are in"),
];
#[cfg(not(target_os = "linux"))]
pub fn can(_: &Source) -> bool {
    true
}
#[cfg(target_os = "linux")]
pub use platform::can;

/// Said over the list.
pub const ABOUT: &str = "Pick an app to keep listening to it. A browser may share one audio stream across tabs.";

pub struct Ear {
    tail: Arc<Mutex<Tail>>,
    state: Arc<Mutex<State>>,
    /// Counts up with every start and stop, so that a thread knows when it is no longer the one that is wanted.
    current: Arc<AtomicU64>,
    source: Option<Source>,
    focused: Option<String>,
}

fn open<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Ear {
    pub fn new() -> Self {
        Self { tail: Arc::new(Mutex::new(Tail::new(LONGEST * 4))), state: Arc::default(), current: Arc::default(), source: None, focused: None }
    }

    /// The sound itself, for whoever looks at it. Hold it briefly: new sound waits for it.
    pub fn share(&self) -> Arc<Mutex<Tail>> {
        self.tail.clone()
    }

    pub fn state(&self) -> State {
        *open(&self.state)
    }

    pub fn focused(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    pub fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    /// As if this were listened to, without a sound.
    #[cfg(feature = "rehearsal")]
    pub fn pretend(&mut self, source: Source) {
        *open(&self.state) = State::Hearing;
        self.source = Some(source);
    }

    /// Samples a second of what is heard.
    pub fn rate(&self) -> f64 {
        platform::rate()
    }

    /// Whether how loud it is can be set here. Every app has its own loudness.
    pub fn has_volume(&self) -> bool {
        false
    }

    pub fn volume(&self, _: f64) {}

    /// What came of asking. Windows asks nobody; a Mac does, and whoever sits at it may have said no.
    pub fn answer(&mut self) -> Option<Result<Source, (Source, Trouble)>> {
        platform::answer().map(Err)
    }

    pub fn stop(&mut self) {
        self.current.fetch_add(1, Ordering::SeqCst);
        self.source = None;
        self.focused = None;
        *open(&self.state) = State::Off;
        open(&self.tail).forget();
        // What went wrong with it is no longer of interest, and must not end whatever is listened to next.
        platform::answer();
    }

    /// Keep the user's automatic choice while the capture worker follows a specific app.
    pub fn follow_song(&mut self, song: Option<&crate::playing::Song>, players: &mut Players) -> bool {
        if self.source != Some(Source::Everything) || cfg!(feature = "rehearsal") && std::env::var_os("WAVELINE_TEST_SONG").is_some() {
            return false;
        }
        let program = song.filter(|s| s.playing).and_then(|s| s.id.lines().next());
        let selected = program.and_then(|program| {
            #[cfg(target_os = "linux")]
            if crate::native::desk::matches_program(program, "spotify") {
                return Some("spotify".to_owned());
            }
            players
                .look()
                .into_iter()
                .find(|p| {
                    #[cfg(target_os = "linux")]
                    return crate::native::desk::matches_program(program, &p.program);
                    #[cfg(windows)]
                    return program.to_ascii_lowercase().contains(p.program.trim_end_matches(".exe"));
                    #[cfg(not(any(windows, target_os = "linux")))]
                    return p.program == program;
                })
                .map(|p| p.program)
        });
        if selected == self.focused {
            return false;
        }
        self.listen(selected.clone().map_or(Source::Everything, Source::App));
        self.focused = selected;
        self.source = Some(Source::Everything);
        true
    }

    pub fn listen(&mut self, source: Source) {
        self.stop();
        *open(&self.state) = State::Asked;
        self.source = Some(source.clone());
        let mine = self.current.load(Ordering::SeqCst);
        let (current, latest, state, tail) = (self.current.clone(), self.current.clone(), self.state.clone(), self.tail.clone());
        let active = self.current.clone();
        let hearer = Hearer {
            wanted: Box::new(move || current.load(Ordering::SeqCst) == mine),
            tell: Box::new(move |now| {
                let mut state = open(&state);
                if active.load(Ordering::SeqCst) == mine {
                    *state = now;
                }
            }),
            hear: Box::new(move |piece| {
                // Whoever is stopped forgets the sound while holding on to it, so nothing of the old one gets in after that.
                let mut tail = open(&tail);
                if latest.load(Ordering::SeqCst) == mine {
                    tail.extend(piece);
                }
            }),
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

/// Whether listening to this can begin without anybody being asked first, as it has to when Waveline opens.
pub fn unasked(source: &Source) -> bool {
    platform::unasked(source)
}

/// What a Mac knows about everything that makes or takes sound, for a test to print.
#[cfg(all(target_os = "macos", feature = "rehearsal"))]
pub use platform::tell;

/// What a listening thread is handed.
struct Hearer {
    wanted: Box<dyn Fn() -> bool + Send + Sync>,
    tell: Box<dyn Fn(State) + Send + Sync>,
    hear: Box<dyn Fn(&[f32]) + Send + Sync>,
}

/// Whether to try once more after something went wrong for so long. Speakers that change and a Mac that wakes up may
/// refuse for a moment. What never worked, or was forbidden, is told at once.
#[cfg(any(test, target_os = "macos"))]
fn again(trouble: Trouble, heard: bool, long: Duration) -> bool {
    trouble == Trouble::Failed && heard && long < Duration::from_secs(15)
}

/// Some devices have many lines, a mixer eight or ten. All of them count: the odd ones left, the even ones right.
#[cfg_attr(not(windows), allow(dead_code))]
fn fold(sound: &[f32], lines: usize, into: &mut Vec<f32>) {
    for moment in sound.chunks_exact(lines) {
        let side = |first: usize| moment.iter().skip(first).step_by(2).sum::<f32>();
        // A single line is heard on both sides.
        into.extend(if lines == 1 { [moment[0]; 2] } else { [side(0), side(1)] });
    }
}

/// The apps that can be listened to alone, the ones that play first, and what is plugged in.
#[derive(Default)]
pub struct Players {
    found: Arc<Mutex<(Vec<Player>, Vec<Device>)>>,
    looked: Option<Instant>,
}

impl Players {
    /// Looked for again every other second for as long as somebody asks.
    pub fn look(&mut self) -> Vec<Player> {
        if self.looked.is_none_or(|looked| looked.elapsed() > Duration::from_secs(2)) {
            self.looked = Some(Instant::now());
            let place = self.found.clone();
            let _ = std::thread::Builder::new().name("players".into()).spawn(move || {
                let found = (platform::players(), platform::devices());
                *open(&place) = found;
            });
        }
        self.known()
    }

    /// As if these had been found, and nothing has to be looked for.
    #[cfg(feature = "rehearsal")]
    pub fn pretend(&mut self, players: Vec<Player>, devices: Vec<Device>) {
        *open(&self.found) = (players, devices);
        self.looked = Some(Instant::now() + Duration::from_secs(3600));
    }

    pub fn known(&self) -> Vec<Player> {
        open(&self.found).0.clone()
    }

    pub fn devices(&self) -> Vec<Device> {
        open(&self.found).1.clone()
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
    use super::{fold, Hearer, Player, Source, State, RATE};
    use crate::sound::{Device, Way};
    use std::collections::HashMap;
    use std::sync::mpsc::{channel, Sender};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Ref, Result, GUID, HRESULT, HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, PROPERTYKEY, WAIT_TIMEOUT};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
    use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantToStringAlloc, PropVariantToUInt32WithDefault, PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::System::Variant::VT_BLOB;

    pub fn rate() -> f64 {
        f64::from(RATE)
    }

    /// Windows lets an app listen without asking anybody, so nothing comes of asking.
    pub fn answer() -> Option<(Source, crate::sound::Trouble)> {
        None
    }

    pub fn unasked(_: &Source) -> bool {
        true
    }

    /// How often new sound is fetched. Short enough that the picture keeps up with the music.
    const BEAT: Duration = Duration::from_millis(5);
    /// How often it checks that it still listens to the right thing.
    const LOOK: Duration = Duration::from_millis(500);
    const FLOAT: GUID = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    /// What a device is called: `Line In (USB Audio)`.
    const CALLED: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    /// What it looks like: a microphone, a headset, a socket.
    const LOOKS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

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
        /// The one Windows uses now, which can become another.
        Usual(IMMDeviceEnumerator, EDataFlow, HSTRING),
        /// The one somebody chose, for as long as it is plugged in.
        Chosen(IMMDevice),
        Process(HANDLE),
    }

    struct Tap {
        place: Place,
        client: IAudioClient,
        capture: IAudioCaptureClient,
        /// How many lines the sound comes in on.
        lines: usize,
    }

    impl Tap {
        unsafe fn open(source: &Source) -> Result<Self> {
            let gone = || windows::core::Error::from_hresult(HRESULT(-1));
            let (place, client, flags): (_, IAudioClient, _) = match source {
                Source::App(program) => {
                    let id = Processes::now()?.root_of(program).ok_or_else(gone)?;
                    let process = OpenProcess(PROCESS_SYNCHRONIZE, false, id)?;
                    let place = Place::Process(process);
                    (place, one_app(id)?, AUDCLNT_STREAMFLAGS_LOOPBACK)
                }
                // Only a browser has tabs to hand over.
                Source::Tab | Source::Here => return Err(gone()),
                Source::Everything | Source::Mix | Source::Microphone => {
                    let (flow, flags) = if *source != Source::Microphone { (eRender, AUDCLNT_STREAMFLAGS_LOOPBACK) } else { (eCapture, 0) };
                    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let device = devices.GetDefaultAudioEndpoint(flow, eConsole)?;
                    let id = name(&device)?;
                    (Place::Usual(devices, flow, id), device.Activate(CLSCTX_ALL, None)?, flags)
                }
                Source::Device(wanted) => {
                    let device = plugged_in(wanted).ok_or_else(gone)?;
                    if wanted.way != Way::Out {
                        // Asked for only two, Windows would leave out what it can't place, such as the way back from a mixer.
                        if let Some(tap) = Self::open_lines(&device) {
                            return Ok(tap);
                        }
                    }
                    let client = device.Activate(CLSCTX_ALL, None)?;
                    (Place::Chosen(device), client, if wanted.way == Way::Out { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 })
                }
            };
            Self::begin(place, client, flags, &stereo(RATE))
        }

        /// Every line of a device that has more than two.
        unsafe fn open_lines(device: &IMMDevice) -> Option<Self> {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
            let mix = client.GetMixFormat().ok()?;
            let (lines, long) = ((*mix).nChannels, (*mix).cbSize);
            let mask = if long >= 22 { (*mix.cast::<WAVEFORMATEXTENSIBLE>()).dwChannelMask } else { 0 };
            CoTaskMemFree(Some(mix.cast()));
            (lines > 2).then(|| Self::begin(Place::Chosen(device.clone()), client, 0, &floats(RATE, lines, mask)).ok())?
        }

        unsafe fn begin(place: Place, client: IAudioClient, flags: u32, format: &WAVEFORMATEXTENSIBLE) -> Result<Self> {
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
            Ok(Self { place, client, capture, lines: format.Format.nChannels.into() })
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
                Place::Chosen(device) => device.GetState().is_ok_and(|state| state != DEVICE_STATE_ACTIVE),
                Place::Usual(devices, flow, id) => {
                    devices.GetDefaultAudioEndpoint(*flow, eConsole).and_then(|device| name(&device)).is_ok_and(|now| now != *id)
                }
                Place::Process(process) => WaitForSingleObject(*process, 0) != WAIT_TIMEOUT,
            }
        }

        unsafe fn fetch(&self, heard: &mut Vec<f32>) -> Result<()> {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let frames_here = frames as usize;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    heard.resize(heard.len() + frames_here * 2, 0.0);
                } else {
                    let sound = std::slice::from_raw_parts(data.cast::<f32>(), frames_here * self.lines);
                    if self.lines == 2 {
                        heard.extend_from_slice(sound);
                    } else {
                        fold(sound, self.lines, heard);
                    }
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

    /// Everything that is plugged in and switched on, what comes in first.
    pub fn devices() -> Vec<Device> {
        // SAFETY: called from threads of our own, where setting COM up twice does no harm.
        unsafe {
            let ours = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let mut found: Vec<Device> = [eCapture, eRender].into_iter().filter_map(|flow| every(flow).ok()).flatten().map(|(_, device)| device).collect();
            if ours {
                CoUninitialize();
            }
            // Sockets before microphones, and then by name.
            found.sort_by_key(|device| (device.way == Way::Out, device.way == Way::Room, device.name.to_lowercase()));
            found
        }
    }

    unsafe fn every(flow: EDataFlow) -> Result<Vec<(IMMDevice, Device)>> {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        Ok((0..all.GetCount()?).filter_map(|i| all.Item(i).ok()).filter_map(|device| described_as(&device, flow).ok().map(|about| (device, about))).collect())
    }

    unsafe fn described_as(device: &IMMDevice, flow: EDataFlow) -> Result<Device> {
        let about = device.OpenPropertyStore(STGM_READ)?;
        let called = PropVariantToStringAlloc(&about.GetValue(&CALLED)?)?;
        let words = called.to_hstring().to_string();
        CoTaskMemFree(Some(called.as_ptr().cast()));
        // Whatever Windows does not know the looks of may well be a microphone.
        let looks = about.GetValue(&LOOKS).map_or(UnknownFormFactor.0 as u32, |looks| PropVariantToUInt32WithDefault(&looks, UnknownFormFactor.0 as u32));
        let socket = [LineLevel, SPDIF, DigitalAudioDisplayDevice, UnknownDigitalPassthrough].iter().any(|kind| kind.0 as u32 == looks);
        let way = if flow == eRender {
            Way::Out
        } else if socket {
            Way::In
        } else {
            Way::Room
        };
        Ok(Device { id: name(device)?.to_string(), name: words, way })
    }

    /// The device somebody chose, or the one of the same name when it was plugged into another socket.
    unsafe fn plugged_in(wanted: &Device) -> Option<IMMDevice> {
        let mut all = every(if wanted.way == Way::Out { eRender } else { eCapture }).ok()?;
        let at = all.iter().position(|(_, device)| device.id == wanted.id).or_else(|| all.iter().position(|(_, device)| device.is(wanted)))?;
        Some(all.swap_remove(at).0)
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
        // Front left and front right.
        floats(rate, 2, 3)
    }

    fn floats(rate: u32, lines: u16, mask: u32) -> WAVEFORMATEXTENSIBLE {
        WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
                nChannels: lines,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * 4 * u32::from(lines),
                nBlockAlign: 4 * lines,
                wBitsPerSample: 32,
                cbSize: 22,
            },
            Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
            dwChannelMask: mask,
            SubFormat: FLOAT,
        }
    }
}

#[cfg(target_os = "macos")]
#[path = "mac/ear.rs"]
mod platform;

#[cfg(target_os = "linux")]
#[path = "linux/ear.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::{Hearer, Player, Source, State};
    use crate::sound::{Device, Trouble, RATE};
    pub fn rate() -> f64 {
        f64::from(RATE)
    }
    pub fn answer() -> Option<(Source, Trouble)> {
        None
    }
    pub fn unasked(_: &Source) -> bool {
        true
    }
    pub fn follow(_: &Source, hearer: &Hearer) {
        (hearer.tell)(State::Waiting);
    }
    pub fn players() -> Vec<Player> {
        vec![]
    }
    pub fn devices() -> Vec<Device> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::{again, fold};
    use crate::sound::Trouble;
    use std::time::Duration;

    #[test]
    fn what_was_heard_gets_a_few_more_tries() {
        let [soon, late] = [2, 20].map(Duration::from_secs);
        assert!(again(Trouble::Failed, true, soon) && !again(Trouble::Failed, true, late));
        assert!(!again(Trouble::Failed, false, soon) && !again(Trouble::Refused, true, soon));
    }

    #[test]
    fn every_line_is_heard() {
        let folded = |sound: &[f32], lines| {
            let mut into = vec![];
            fold(sound, lines, &mut into);
            into
        };
        assert_eq!(folded(&[0.5, -0.25], 1), [0.5, 0.5, -0.25, -0.25]);
        // The third pair of a mixer, which nothing else plays on.
        assert_eq!(folded(&[0.0, 0.0, 0.0, 0.0, 0.75, -0.5], 6), [0.75, -0.5]);
        assert_eq!(folded(&[0.25, 0.0, 0.5], 3), [0.75, 0.0]);
        // What is not whole yet waits for nobody.
        assert_eq!(folded(&[1.0; 5], 4).len(), 2);
    }
}
