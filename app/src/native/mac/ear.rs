//! Hears what a Mac plays: all of it, one app alone, one pair of speakers, the microphone, or whatever else is plugged
//! in. What plays is heard through a tap, which a Mac makes for an app since macOS 14.2: no driver, no microphone, and
//! nobody else hears a difference. The Mac asks whoever sits at it the first time, and remembers the answer.

use super::super::mac::ring::Ring;
use super::{again, Hearer, Player, Source, State};
use crate::sound::{Device, Trouble, Way};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{msg_send, AnyThread};
use objc2_core_audio::{
    kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceIsStackedKey, kAudioAggregateDeviceNameKey, kAudioAggregateDeviceTapAutoStartKey,
    kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey, kAudioDevicePropertyDeviceIsAlive, kAudioDevicePropertyDeviceUID,
    kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertyStreams, kAudioHardwarePropertyDefaultInputDevice, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioHardwarePropertyDevices, kAudioHardwarePropertyProcessObjectList, kAudioHardwarePropertyTranslatePIDToProcessObject, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeInput, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
    kAudioObjectUnknown, kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID, kAudioStreamPropertyTerminalType, kAudioStreamPropertyVirtualFormat,
    kAudioStreamTerminalTypeDigitalAudioInterface, kAudioStreamTerminalTypeLine, kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey, kAudioTapPropertyUID,
    AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart, AudioDeviceStop, AudioHardwareCreateAggregateDevice,
    AudioHardwareCreateProcessTap, AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap, AudioObjectGetPropertyData,
    AudioObjectGetPropertyDataSize, AudioObjectID, AudioObjectPropertyAddress, CATapDescription, CATapMuteBehavior,
};
use objc2_core_audio_types::{kAudioFormatFlagIsFloat, kAudioFormatLinearPCM, AudioBuffer, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{ns_string, NSArray, NSDictionary, NSNumber, NSString};
use std::ffi::{c_char, c_void, CStr};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// How often new sound is fetched. Short enough that the picture keeps up with the music.
const BEAT: Duration = Duration::from_millis(5);
/// How often it checks that it still listens to the right thing.
const LOOK: Duration = Duration::from_millis(500);
/// What the Mac knows by name of everything Waveline makes to listen with.
const OURS: &str = "dev.saake.Waveline.ear";
/// The Mac itself, of which everything else is asked.
const MAC: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;
const ANY: u32 = kAudioObjectPropertyScopeGlobal;
const IN: u32 = kAudioObjectPropertyScopeInput;
const OUT: u32 = kAudioObjectPropertyScopeOutput;

/// Samples a second of what is heard now, as the bits of the number. A Mac hands sound over at the speed of whatever
/// plays or records it.
static RATE: AtomicU64 = AtomicU64::new(0);
/// Why nothing is heard, until the app has taken note of it.
static TROUBLE: Mutex<Option<(Source, Trouble)>> = Mutex::new(None);
/// The app a test was last told is not playing, so that it is told once.
#[cfg(feature = "rehearsal")]
static SILENT: Mutex<String> = Mutex::new(String::new());

extern "C" {
    fn dlopen(path: *const c_char, how: i32) -> *mut c_void;
    fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void;
    fn proc_pidpath(program: i32, into: *mut c_void, room: u32) -> i32;
}

pub fn rate() -> f64 {
    let rate = f64::from_bits(RATE.load(Ordering::Relaxed));
    if rate > 0.0 {
        rate
    } else {
        f64::from(crate::sound::RATE)
    }
}

/// What went wrong since it was last asked.
pub fn answer() -> Option<(Source, Trouble)> {
    TROUBLE.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Whether listening to this can begin without the Mac asking anybody, as it has to when Waveline opens.
pub fn unasked(source: &Source) -> bool {
    if source.comes_in() {
        microphone() == Some(3)
    } else {
        // Where the Mac no longer says, somebody has still chosen this once.
        !matches!(may_hear(), Some(Some(false) | None))
    }
}

/// Listens until nobody wants it any more, and moves along: headphones in, speakers off, the app closed and opened.
pub fn follow(source: &Source, hearer: &Hearer) {
    let (mut heard, mut wrong) = (false, None);
    while (hearer.wanted)() {
        // SAFETY: everything it makes is its own, and is let go when it goes.
        let trouble = match unsafe { Tap::open(source) } {
            Ok(tap) => {
                if (hearer.wanted)() {
                    (hearer.tell)(State::Hearing);
                }
                (heard, wrong) = (true, None);
                tap.run(hearer)
            }
            // Not there yet: the app is closed, or nothing is plugged in.
            Err(trouble) => trouble,
        };
        match trouble.filter(|_| (hearer.wanted)()) {
            Some(trouble) if !again(trouble, heard, wrong.get_or_insert_with(Instant::now).elapsed()) => {
                #[cfg(feature = "rehearsal")]
                println!("may not hear {source:?}: {trouble:?}");
                *TROUBLE.lock().unwrap_or_else(PoisonError::into_inner) = Some((source.clone(), trouble));
                return;
            }
            Some(_) => {}
            None => wrong = None,
        }
        if (hearer.wanted)() {
            (hearer.tell)(State::Waiting);
            std::thread::sleep(LOOK / 2);
        }
    }
}

/// What it listens to, to notice when that is gone.
enum Watch {
    /// The speakers or the microphone the Mac uses now, which can become others.
    Usual(u32, AudioObjectID),
    /// The one somebody chose, for as long as it is plugged in.
    Chosen(AudioObjectID),
    /// An app, with every part of it that makes sound.
    App(String, Vec<AudioObjectID>),
}

struct Tap {
    /// The tap, when what plays is heard and not what comes in.
    tap: Option<AudioObjectID>,
    /// Where the sound is fetched: a device of Waveline's own around the tap, or the one that is plugged in.
    device: AudioObjectID,
    asks: AudioDeviceIOProcID,
    /// What came in and has not been looked at. The Mac brings it on a thread of its own.
    heard: Arc<Ring>,
    watch: Watch,
    /// What the Mac said about being allowed when this began. Nothing when it has yet to ask.
    allowed: Option<bool>,
}

impl Tap {
    /// Nothing wrong when what should be heard is not there yet.
    unsafe fn open(source: &Source) -> Result<Self, Option<Trouble>> {
        let allowed = if source.comes_in() { may_record() } else { may_listen() };
        if allowed == Some(false) {
            return Err(Some(Trouble::Refused));
        }
        // What Waveline plays itself is never part of what it hears.
        let me = own();
        let new = CATapDescription::alloc;
        let (about, watch) = match source {
            // Only a browser has tabs to hand over.
            Source::Tab | Source::Here => return Err(None),
            Source::Everything | Source::Mix => {
                let now = usual(kAudioHardwarePropertyDefaultOutputDevice);
                (
                    Some(CATapDescription::initStereoGlobalTapButExcludeProcesses(new(), &numbers(&me))),
                    Watch::Usual(kAudioHardwarePropertyDefaultOutputDevice, now),
                )
            }
            Source::App(program) => {
                let parts = parts_of(program);
                if parts.is_empty() {
                    #[cfg(feature = "rehearsal")]
                    if std::mem::replace(&mut *SILENT.lock().unwrap_or_else(PoisonError::into_inner), program.clone()) != *program {
                        println!("nothing of {program} has sound open");
                    }
                    return Err(None);
                }
                (Some(CATapDescription::initStereoMixdownOfProcesses(new(), &numbers(&parts))), Watch::App(program.clone(), parts))
            }
            Source::Device(wanted) if wanted.way == Way::Out => {
                let (device, name) = plugged_in(wanted).ok_or(None)?;
                let about = CATapDescription::initExcludingProcesses_andDeviceUID_withStream(new(), &numbers(&me), &NSString::from_str(&name), 0);
                (Some(about), Watch::Chosen(device))
            }
            Source::Microphone => {
                let now = usual(kAudioHardwarePropertyDefaultInputDevice);
                if now == kAudioObjectUnknown {
                    return Err(None);
                }
                (None, Watch::Usual(kAudioHardwarePropertyDefaultInputDevice, now))
            }
            Source::Device(wanted) => (None, Watch::Chosen(plugged_in(wanted).ok_or(None)?.0)),
        };
        let mut tap = Self { tap: None, device: kAudioObjectUnknown, asks: None, heard: Arc::new(Ring::new()), watch, allowed };
        match about {
            Some(about) => {
                // Nobody else sees it, and whoever plays goes on playing aloud.
                about.setPrivate(true);
                about.setMuteBehavior(CATapMuteBehavior::Unmuted);
                about.setName(ns_string!("Waveline"));
                let mut made = kAudioObjectUnknown;
                let done = AudioHardwareCreateProcessTap(Some(&about), &mut made);
                #[cfg(feature = "rehearsal")]
                println!("to listen: the tap came back with {done}");
                if done != 0 || made == kAudioObjectUnknown {
                    return Err(Some(Trouble::Failed));
                }
                tap.tap = Some(made);
                tap.device = around(made).ok_or(Some(Trouble::Failed))?;
            }
            None => match tap.watch {
                Watch::Usual(_, device) | Watch::Chosen(device) => tap.device = device,
                Watch::App(..) => return Err(None),
            },
        }
        // A device of our own takes a moment until its lines are there.
        let began = Instant::now();
        let lines = loop {
            let lines = list::<AudioObjectID>(tap.device, kAudioDevicePropertyStreams, IN);
            if !lines.is_empty() || tap.tap.is_none() || began.elapsed() > Duration::from_secs(2) {
                break lines;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        // A Mac hands every sound over as numbers between minus one and one. Anything else would only be noise.
        let plain = |line: &AudioObjectID| {
            value::<AudioStreamBasicDescription>(*line, kAudioStreamPropertyVirtualFormat, ANY)
                .is_some_and(|kind| kind.mFormatID == kAudioFormatLinearPCM && kind.mFormatFlags & kAudioFormatFlagIsFloat != 0 && kind.mBitsPerChannel == 32)
        };
        let rate = value::<f64>(tap.device, kAudioDevicePropertyNominalSampleRate, ANY).filter(|rate| *rate > 0.0);
        #[cfg(feature = "rehearsal")]
        println!("to listen: {} lines, all plain {}, at {rate:?} a second", lines.len(), lines.iter().all(plain));
        let (Some(rate), false, true) = (rate, lines.is_empty(), lines.iter().all(plain)) else { return Err(Some(Trouble::Failed)) };
        let mut asks: AudioDeviceIOProcID = None;
        let to = Arc::as_ptr(&tap.heard).cast_mut().cast();
        let done = AudioDeviceCreateIOProcID(tap.device, Some(comes), to, NonNull::from(&mut asks));
        #[cfg(feature = "rehearsal")]
        println!("to listen: somebody to bring the sound came back with {done}");
        if done != 0 || asks.is_none() {
            return Err(Some(Trouble::Failed));
        }
        tap.asks = asks;
        // Here the Mac asks whoever sits at it, the first time.
        let done = AudioDeviceStart(tap.device, asks);
        #[cfg(feature = "rehearsal")]
        println!("to listen: the start came back with {done}");
        if done != 0 {
            return Err(Some(Trouble::Failed));
        }
        RATE.store(rate.to_bits(), Ordering::Relaxed);
        #[cfg(feature = "rehearsal")]
        println!("hears {source:?} at {rate} a second on {} lines, allowed {allowed:?}", lines.len());
        Ok(tap)
    }

    /// Comes back when nobody listens any more, when the sound should be looked for again, or with what went wrong.
    fn run(&self, hearer: &Hearer) -> Option<Trouble> {
        let mut heard: Vec<f32> = Vec::with_capacity(8192);
        let mut looked = Instant::now();
        #[cfg(feature = "rehearsal")]
        let (mut loudest, mut count, mut waves, mut last, mut said) = (0.0f32, 0usize, 0usize, 0.0f32, Instant::now());
        while (hearer.wanted)() {
            std::thread::sleep(BEAT);
            heard.clear();
            self.heard.read(usize::MAX, |sides| heard.extend(sides));
            if !heard.is_empty() && (hearer.wanted)() {
                (hearer.hear)(&heard);
            }
            #[cfg(feature = "rehearsal")]
            {
                loudest = heard.iter().fold(loudest, |loudest, value| loudest.max(value.abs()));
                count += heard.len() / 2;
                // How often the left side comes up through the middle tells one note from another.
                for left in heard.iter().step_by(2) {
                    waves += usize::from(last <= 0.0 && *left > 0.0);
                    last = *left;
                }
                if said.elapsed() > Duration::from_secs(1) {
                    let note = waves as f64 * rate() / count.max(1) as f64;
                    println!("heard {count} moments, the loudest {loudest:.3}, a note of {note:.0}");
                    (loudest, count, waves, said) = (0.0, 0, 0, Instant::now());
                }
            }
            if looked.elapsed() > LOOK {
                looked = Instant::now();
                // SAFETY: only asks the Mac what it knows.
                match unsafe { self.gone() } {
                    Ok(false) => {}
                    Ok(true) => return None,
                    Err(trouble) => return Some(trouble),
                }
            }
        }
        None
    }

    /// Whether what it listens to is no longer what should be heard.
    unsafe fn gone(&self) -> Result<bool, Trouble> {
        // Somebody has answered the Mac's question meanwhile. After a yes it begins anew, to be sure the sound comes.
        if let (None, Some(_), Some(now)) = (self.allowed, self.tap, may_hear().flatten()) {
            return if now { Ok(true) } else { Err(Trouble::Refused) };
        }
        let alive = |device| value::<u32>(device, kAudioDevicePropertyDeviceIsAlive, ANY).is_some_and(|alive| alive != 0);
        let rate = value::<f64>(self.device, kAudioDevicePropertyNominalSampleRate, ANY);
        let moved = match &self.watch {
            Watch::Usual(which, device) => usual(*which) != *device,
            Watch::Chosen(device) => !alive(*device),
            Watch::App(program, parts) => parts_of(program) != *parts,
        };
        Ok(moved || !alive(self.device) || rate.is_some_and(|rate| rate.to_bits() != RATE.load(Ordering::Relaxed)))
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        // SAFETY: it is stopped first, so the Mac no longer brings sound to what is let go after it.
        unsafe {
            if self.asks.is_some() {
                AudioDeviceStop(self.device, self.asks);
                AudioDeviceDestroyIOProcID(self.device, self.asks);
            }
            if let Some(tap) = self.tap {
                if self.device != kAudioObjectUnknown {
                    AudioHardwareDestroyAggregateDevice(self.device);
                }
                AudioHardwareDestroyProcessTap(tap);
            }
        }
    }
}

/// The places a list of sound is in.
unsafe fn places<'a>(list: NonNull<AudioBufferList>) -> &'a [AudioBuffer] {
    let list = list.as_ptr();
    std::slice::from_raw_parts((&raw const (*list).mBuffers).cast::<AudioBuffer>(), (*list).mNumberBuffers as usize)
}

/// The Mac has new sound, on a thread of its own that must never be kept waiting. Some devices have many lines, a
/// mixer eight or ten. All of them count: the odd ones left, the even ones right.
unsafe extern "C-unwind" fn comes(
    _: AudioObjectID,
    _: NonNull<AudioTimeStamp>,
    sound: NonNull<AudioBufferList>,
    _: NonNull<AudioTimeStamp>,
    out: NonNull<AudioBufferList>,
    _: NonNull<AudioTimeStamp>,
    heard: *mut c_void,
) -> i32 {
    // SAFETY: the Mac hands over places that hold what it says they hold for as long as this runs, and `heard` is
    // kept until the Mac has stopped bringing sound.
    unsafe {
        // What can be listened to can sometimes play as well. Waveline plays nothing there.
        for place in places(out).iter().filter(|place| !place.mData.is_null()) {
            std::ptr::write_bytes(place.mData.cast::<u8>(), 0, place.mDataByteSize as usize);
        }
        let Some(heard) = heard.cast::<Ring>().as_ref() else { return 0 };
        let filled = || places(sound).iter().filter(|place| !place.mData.is_null() && place.mNumberChannels > 0);
        let lines: usize = filled().map(|place| place.mNumberChannels as usize).sum();
        let moments = filled().map(|place| place.mDataByteSize as usize / (4 * place.mNumberChannels as usize)).min().unwrap_or(0);
        heard.write((0..moments).map(|at| {
            let (mut sides, mut line) = ([0.0f32; 2], 0);
            for place in filled() {
                let wide = place.mNumberChannels as usize;
                for i in 0..wide {
                    sides[line % 2] += *place.mData.cast::<f32>().add(at * wide + i);
                    line += 1;
                }
            }
            // A single line is heard on both sides.
            if lines == 1 {
                sides[1] = sides[0];
            }
            sides
        }));
    }
    0
}

fn at(what: u32, side: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: what, mScope: side, mElement: kAudioObjectPropertyElementMain }
}

/// One thing the Mac knows about something that has to do with sound.
unsafe fn value<T: Copy>(of: AudioObjectID, what: u32, side: u32) -> Option<T> {
    let mut value = std::mem::MaybeUninit::<T>::zeroed();
    let mut size = size_of::<T>() as u32;
    let done =
        AudioObjectGetPropertyData(of, NonNull::from(&mut at(what, side)), 0, std::ptr::null(), NonNull::from(&mut size), NonNull::from(&mut value).cast());
    (done == 0 && size as usize == size_of::<T>()).then(|| value.assume_init())
}

/// A list of them.
unsafe fn list<T: Copy>(of: AudioObjectID, what: u32, side: u32) -> Vec<T> {
    let mut size = 0;
    if AudioObjectGetPropertyDataSize(of, NonNull::from(&mut at(what, side)), 0, std::ptr::null(), NonNull::from(&mut size)) != 0 {
        return vec![];
    }
    let mut all: Vec<T> = Vec::with_capacity(size as usize / size_of::<T>());
    let Some(into) = NonNull::new(all.as_mut_ptr()).filter(|_| all.capacity() > 0) else { return vec![] };
    if AudioObjectGetPropertyData(of, NonNull::from(&mut at(what, side)), 0, std::ptr::null(), NonNull::from(&mut size), into.cast()) != 0 {
        return vec![];
    }
    all.set_len((size as usize / size_of::<T>()).min(all.capacity()));
    all
}

/// Words the Mac has for something.
unsafe fn words(of: AudioObjectID, what: u32) -> Option<String> {
    // They are handed over to keep, and are let go here.
    let words = value::<*mut NSString>(of, what, ANY)?;
    Some(Retained::from_raw(words)?.to_string())
}

/// The speakers or the microphone the Mac uses now.
unsafe fn usual(which: u32) -> AudioObjectID {
    value(MAC, which, ANY).unwrap_or(kAudioObjectUnknown)
}

fn numbers(parts: &[AudioObjectID]) -> Retained<NSArray<NSNumber>> {
    NSArray::from_retained_slice(&parts.iter().map(|part| NSNumber::numberWithUnsignedInt(*part)).collect::<Vec<_>>())
}

fn any<T: AsRef<AnyObject> + ?Sized>(it: &T) -> &AnyObject {
    it.as_ref()
}

/// A device of Waveline's own with nothing in it but the tap. Sound can only be fetched from a device, and since
/// neither speakers nor a microphone are part of this one, it stays as it is when those change.
unsafe fn around(tap: AudioObjectID) -> Option<AudioObjectID> {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let key = |key: &CStr| NSString::from_str(&key.to_string_lossy());
    let (yes, no) = (NSNumber::numberWithBool(true), NSNumber::numberWithBool(false));
    let known = NSString::from_str(&words(tap, kAudioTapPropertyUID)?);
    let one: Retained<NSDictionary<NSString, AnyObject>> =
        NSDictionary::from_slices(&[&*key(kAudioSubTapUIDKey), &*key(kAudioSubTapDriftCompensationKey)], &[any(&*known), any(&*yes)]);
    let taps = NSArray::from_slice(&[&*one]);
    let name = NSString::from_str(&format!("{OURS}.{}.{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
    let about: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(
        &[
            &*key(kAudioAggregateDeviceNameKey),
            &*key(kAudioAggregateDeviceUIDKey),
            &*key(kAudioAggregateDeviceIsPrivateKey),
            &*key(kAudioAggregateDeviceIsStackedKey),
            &*key(kAudioAggregateDeviceTapAutoStartKey),
            &*key(kAudioAggregateDeviceTapListKey),
        ],
        &[any(ns_string!("Waveline")), any(&*name), any(&*yes), any(&*no), any(&*yes), any(&*taps)],
    );
    let mut device = kAudioObjectUnknown;
    // The Mac reads such a list in either of its two ways of writing one.
    let made = AudioHardwareCreateAggregateDevice(&*Retained::as_ptr(&about).cast::<CFDictionary>(), NonNull::from(&mut device));
    #[cfg(feature = "rehearsal")]
    println!("to listen: the device around the tap came back with {made}");
    (made == 0 && device != kAudioObjectUnknown).then_some(device)
}

/// Waveline itself, as the Mac counts those that play.
unsafe fn own() -> Vec<AudioObjectID> {
    let me = std::process::id() as i32;
    let (mut part, mut size) = (kAudioObjectUnknown, size_of::<AudioObjectID>() as u32);
    let which = NonNull::from(&mut at(kAudioHardwarePropertyTranslatePIDToProcessObject, ANY));
    let done =
        AudioObjectGetPropertyData(MAC, which, size_of::<i32>() as u32, (&raw const me).cast(), NonNull::from(&mut size), NonNull::from(&mut part).cast());
    if done == 0 && part != kAudioObjectUnknown {
        vec![part]
    } else {
        vec![]
    }
}

/// Where a program is on the disk.
fn path_of(program: i32) -> Option<String> {
    let mut path = [0u8; 4096];
    // SAFETY: there is as much room as it is told.
    let long = unsafe { proc_pidpath(program, path.as_mut_ptr().cast(), path.len() as u32) };
    (long > 0).then(|| String::from_utf8_lossy(&path[..long as usize]).into_owned())
}

/// The program another one works for: a browser, for the helper that plays what its pages play. The Mac keeps that to
/// itself, in a place Apple has not promised to keep, so there may be no answer.
fn boss_of(program: i32) -> Option<i32> {
    static ASKS: OnceLock<usize> = OnceLock::new();
    // SAFETY: looked up among what every program on a Mac has loaded; it takes a number and gives one.
    unsafe {
        let asks = *ASKS.get_or_init(|| dlsym(-2isize as *mut c_void, c"responsibility_get_pid_responsible_for_pid".as_ptr()) as usize);
        if asks == 0 {
            return None;
        }
        let boss = std::mem::transmute::<usize, unsafe extern "C" fn(i32) -> i32>(asks)(program);
        (boss > 0 && boss != program).then_some(boss)
    }
}

/// The app a program is part of, by the name on its folder: `Spotify` for everything inside `Spotify.app`.
fn app_of(program: i32) -> Option<String> {
    let path = path_of(program)?;
    if path.contains(".app/") {
        return named(&path);
    }
    named(&path_of(boss_of(program)?)?)
}

/// The name on the outermost folder that is an app, for a program somewhere inside it.
fn named(path: &str) -> Option<String> {
    let folder = &path[..path.find(".app/")?];
    // What belongs to the Mac itself is nothing anybody plays music with.
    let theirs = ["/System/Library/", "/usr/", "/Library/Apple/"].iter().any(|theirs| folder.starts_with(theirs));
    folder.rsplit('/').next().filter(|name| !theirs && !name.is_empty()).map(str::to_string)
}

/// Every part of an app that has sound open: the app, the part, and whether it plays right now.
unsafe fn sounding() -> Vec<(String, AudioObjectID, bool)> {
    let me = std::process::id() as i32;
    let found = list::<AudioObjectID>(MAC, kAudioHardwarePropertyProcessObjectList, ANY).into_iter().filter_map(|part| {
        let program = value::<i32>(part, kAudioProcessPropertyPID, ANY).filter(|program| *program != me)?;
        let plays = value::<u32>(part, kAudioProcessPropertyIsRunningOutput, ANY).is_some_and(|plays| plays != 0);
        Some((app_of(program)?, part, plays))
    });
    found.collect()
}

/// The parts of one app, always in the same order.
unsafe fn parts_of(program: &str) -> Vec<AudioObjectID> {
    let mut parts: Vec<AudioObjectID> = sounding().into_iter().filter(|(app, ..)| app == program).map(|(_, part, _)| part).collect();
    parts.sort_unstable();
    parts
}

pub fn players() -> Vec<Player> {
    let mut found: Vec<Player> = vec![];
    // SAFETY: only asks the Mac what it knows.
    for (app, _, plays) in unsafe { sounding() } {
        match found.iter_mut().find(|player| player.program == app) {
            Some(player) => player.plays |= plays,
            None => found.push(Player { name: app.clone(), program: app, plays }),
        }
    }
    found.sort_by(|a, b| b.plays.cmp(&a.plays).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    found
}

/// Everything the Mac can listen to or play on, as the Mac knows it and as people read it.
unsafe fn every() -> Vec<(AudioObjectID, String, Device)> {
    let mut found = vec![];
    for device in list::<AudioObjectID>(MAC, kAudioHardwarePropertyDevices, ANY) {
        let (Some(known), Some(name)) = (words(device, kAudioDevicePropertyDeviceUID), words(device, kAudioObjectPropertyName)) else { continue };
        // What Waveline made to listen with is not something to listen to.
        if known.starts_with(OURS) {
            continue;
        }
        for (side, word) in [(IN, "in"), (OUT, "out")] {
            let lines = list::<AudioObjectID>(device, kAudioDevicePropertyStreams, side);
            let Some(first) = lines.first() else { continue };
            // Whatever the Mac does not know to be a socket may well be a microphone.
            let socket = value::<u32>(*first, kAudioStreamPropertyTerminalType, ANY)
                .is_some_and(|kind| kind == kAudioStreamTerminalTypeLine || kind == kAudioStreamTerminalTypeDigitalAudioInterface);
            let way = match (side == OUT, socket) {
                (true, _) => Way::Out,
                (false, true) => Way::In,
                (false, false) => Way::Room,
            };
            // One device can do both, and is then two things to choose from.
            found.push((device, known.clone(), Device { id: format!("{word}:{known}"), name: name.clone(), way }));
        }
    }
    found
}

/// Everything that is plugged in and switched on, what comes in first.
pub fn devices() -> Vec<Device> {
    // SAFETY: only asks the Mac what it knows.
    let mut found: Vec<Device> = unsafe { every() }.into_iter().map(|(.., device)| device).collect();
    // Sockets before microphones, and then by name.
    found.sort_by_key(|device| (device.way == Way::Out, device.way == Way::Room, device.name.to_lowercase()));
    found
}

/// The device somebody chose, and what the Mac knows it by, if it is there.
unsafe fn plugged_in(wanted: &Device) -> Option<(AudioObjectID, String)> {
    every().into_iter().find(|(.., device)| device.is(wanted) && (device.way == Way::Out) == (wanted.way == Way::Out)).map(|(device, known, _)| (device, known))
}

/// Something in the part of a Mac that knows who may do what, or nothing when it is no longer there. Apple has not
/// promised to keep that place.
fn knows(name: &CStr) -> usize {
    static FROM: OnceLock<usize> = OnceLock::new();
    // SAFETY: only looks a name up in a part every Mac has.
    unsafe {
        let from = *FROM.get_or_init(|| dlopen(c"/System/Library/PrivateFrameworks/TCC.framework/Versions/A/TCC".as_ptr(), 1) as usize);
        if from == 0 {
            0
        } else {
            dlsym(from as *mut c_void, name.as_ptr()) as usize
        }
    }
}

/// What the Mac calls hearing what it plays.
fn plays() -> &'static NSString {
    ns_string!("kTCCServiceAudioCapture")
}

/// Whether this Mac lets Waveline hear what it plays: yes, no, or not asked yet. Nothing at all when the Mac no longer
/// says. Once Waveline runs, the Mac goes on saying what it said first, whatever was answered since.
fn may_hear() -> Option<Option<bool>> {
    let asks = knows(c"TCCAccessPreflight");
    if asks == 0 {
        return None;
    }
    // SAFETY: what was found takes a name and nothing, and gives a number.
    let said = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*const NSString, *const c_void) -> i32>(asks)(plays(), std::ptr::null()) };
    Some(match said {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    })
}

/// Whether what the Mac plays may be listened to now. Whoever sits at the Mac is asked if nobody has been, and this
/// waits for the answer, so a no is known at once and not by a picture that stands still. After an old no it asks the
/// Mac again, which says what holds today and bothers nobody twice. Nothing when the Mac cannot be asked this way:
/// then listening simply begins, and the Mac asks by itself.
fn may_listen() -> Option<bool> {
    // A yes holds for as long as Waveline runs. The Mac would go on saying what it said first, and an app that is
    // waited for is looked for four times a second.
    static YES: AtomicBool = AtomicBool::new(false);
    if YES.load(Ordering::Relaxed) || may_hear()? == Some(true) {
        return Some(true);
    }
    let asks = knows(c"TCCAccessRequest");
    if asks == 0 {
        return None;
    }
    let (tell, told) = std::sync::mpsc::channel();
    let answer = block2::RcBlock::new(move |yes: u8| {
        let _ = tell.send(yes != 0);
    });
    #[cfg(feature = "rehearsal")]
    println!("to listen: the Mac is asked about what plays");
    // SAFETY: what was found takes a name, nothing, and somebody to tell the answer, who is kept until it is told.
    unsafe {
        type Asks = unsafe extern "C" fn(*const NSString, *const c_void, &block2::Block<dyn Fn(u8)>);
        std::mem::transmute::<usize, Asks>(asks)(plays(), std::ptr::null(), &answer);
    }
    let said = told.recv().ok();
    #[cfg(feature = "rehearsal")]
    println!("to listen: the Mac answered {said:?} about what plays");
    YES.store(said == Some(true), Ordering::Relaxed);
    said
}

/// What the Mac says about the microphone: 0 for not asked yet, 3 for yes, anything else for no. Nothing when it
/// cannot be asked.
fn microphone() -> Option<isize> {
    // SAFETY: the part of the Mac that knows is loaded first, and is asked the way it is written down.
    unsafe {
        dlopen(c"/System/Library/Frameworks/AVFoundation.framework/Versions/A/AVFoundation".as_ptr(), 1);
        let knows = AnyClass::get(c"AVCaptureDevice")?;
        Some(msg_send![knows, authorizationStatusForMediaType: ns_string!("soun")])
    }
}

/// Whether the microphone, or anything else that comes in, may be listened to. Whoever sits at the Mac is asked if
/// nobody has been, and this waits for the answer.
fn may_record() -> Option<bool> {
    match microphone()? {
        3 => Some(true),
        0 => {
            let (tell, told) = std::sync::mpsc::channel();
            let answer = block2::RcBlock::new(move |yes: Bool| {
                let _ = tell.send(yes.as_bool());
            });
            #[cfg(feature = "rehearsal")]
            println!("to listen: the Mac is asked about the microphone");
            // SAFETY: the same part of the Mac, asked the way it is written down.
            unsafe {
                let knows = AnyClass::get(c"AVCaptureDevice")?;
                let _: () = msg_send![knows, requestAccessForMediaType: ns_string!("soun"), completionHandler: &*answer];
            }
            let said = told.recv().ok();
            #[cfg(feature = "rehearsal")]
            println!("to listen: the Mac answered {said:?} about the microphone");
            said
        }
        _ => Some(false),
    }
}

/// What the Mac knows about everything that makes or takes sound, for a test to print.
#[cfg(feature = "rehearsal")]
pub fn tell() {
    println!("may hear: {:?}, microphone: {:?}, can be asked: {}", may_hear(), microphone(), knows(c"TCCAccessRequest") != 0);
    // SAFETY: only asks the Mac what it knows.
    unsafe {
        for part in list::<AudioObjectID>(MAC, kAudioHardwarePropertyProcessObjectList, ANY) {
            let program = value::<i32>(part, kAudioProcessPropertyPID, ANY);
            let plays = value::<u32>(part, kAudioProcessPropertyIsRunningOutput, ANY);
            let path = program.and_then(path_of);
            println!("part {part}: program {program:?} at {path:?}, for {:?}, of {:?}, plays {plays:?}", program.and_then(boss_of), program.and_then(app_of));
        }
        for (device, known, about) in every() {
            println!("device {device}: {known} is {about:?}");
        }
    }
    println!("players: {:?}", players());
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn names_an_app_by_its_outermost_folder() {
        let part = "/Applications/Spotify.app/Contents/Frameworks/Spotify Helper (Renderer).app/Contents/MacOS/Spotify Helper (Renderer)";
        // The button for Spotify asks for it by this name.
        assert_eq!(named("/Applications/Spotify.app/Contents/MacOS/Spotify").as_deref(), Some(crate::app::SPOTIFY));
        assert_eq!(named(part).as_deref(), Some("Spotify"));
        assert_eq!(named("/System/Applications/Music.app/Contents/MacOS/Music").as_deref(), Some("Music"));
        assert_eq!(named("/Users/somebody/Applications/Chrome Apps.localized/YouTube.app/Contents/MacOS/app_mode_loader").as_deref(), Some("YouTube"));
    }

    #[test]
    fn what_belongs_to_the_mac_is_no_app_to_listen_to() {
        assert_eq!(named("/usr/bin/afplay"), None);
        assert_eq!(named("/System/Library/CoreServices/Siri.app/Contents/MacOS/Siri"), None);
        assert_eq!(
            named("/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.GPU.xpc/Contents/MacOS/com.apple.WebKit.GPU"),
            None
        );
    }
}
