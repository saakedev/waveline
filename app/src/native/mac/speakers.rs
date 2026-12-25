//! The speakers of a Mac: whatever it plays on now, at whatever speed the song has. The Mac moves along by itself when
//! headphones are plugged in.

use super::super::mac::ring::Ring;
use super::{open, play, wanted, Desk, Nothing, Speakers};
use objc2_audio_toolbox::{
    kAudioUnitManufacturer_Apple, kAudioUnitProperty_SetRenderCallback, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input,
    kAudioUnitSubType_DefaultOutput, kAudioUnitType_Output, AURenderCallbackStruct, AudioComponentDescription, AudioComponentFindNext,
    AudioComponentInstanceDispose, AudioComponentInstanceNew, AudioOutputUnitStart, AudioOutputUnitStop, AudioUnit, AudioUnitInitialize,
    AudioUnitRenderActionFlags, AudioUnitSetProperty, AudioUnitUninitialize,
};
use objc2_core_audio_types::{
    kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked, kAudioFormatLinearPCM, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp,
};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;
use studio::hearing::Tail;

pub fn run(desk: &(Mutex<Desk>, Condvar), tail: &Mutex<Tail>) {
    while let Some(supply) = wanted(desk) {
        let device = Device::open(supply.rate);
        open(&desk.0).mute = device.is_none();
        match device {
            Some(device) => play(&device, desk, tail, &supply),
            None => play(&Nothing { rate: f64::from(supply.rate), wrote: 0.into(), began: Instant::now() }, desk, tail, &supply),
        }
    }
}

struct Device {
    unit: AudioUnit,
    /// What waits to be played. The Mac asks for sound on a thread of its own.
    waiting: Arc<Ring>,
}

/// The Mac wants so many frames, now.
unsafe extern "C-unwind" fn wants(
    waiting: NonNull<c_void>,
    _: NonNull<AudioUnitRenderActionFlags>,
    _: NonNull<AudioTimeStamp>,
    _: u32,
    count: u32,
    sound: *mut AudioBufferList,
) -> i32 {
    // SAFETY: the Mac hands over one place with room for `count` frames of two numbers each, as it was told to, and
    // `waiting` is kept until the Mac has stopped asking.
    unsafe {
        let Some(sound) = sound.as_mut().filter(|sound| sound.mNumberBuffers == 1 && !sound.mBuffers[0].mData.is_null()) else { return 0 };
        let room = (sound.mBuffers[0].mDataByteSize as usize / size_of::<[f32; 2]>()).min(count as usize);
        let out = std::slice::from_raw_parts_mut(sound.mBuffers[0].mData.cast::<[f32; 2]>(), room);
        // Where nothing waits there is silence.
        out.fill([0.0; 2]);
        let mut next = out.iter_mut();
        waiting.cast::<Ring>().as_ref().read(room, |frame| {
            // A test goes the whole way and stays silent.
            if let Some(place) = next.next().filter(|_| !cfg!(feature = "rehearsal")) {
                *place = frame;
            }
        });
    }
    0
}

impl Device {
    /// Nothing when there is nothing to play on.
    fn open(rate: u32) -> Option<Self> {
        let mut kind = AudioComponentDescription {
            componentType: kAudioUnitType_Output,
            componentSubType: kAudioUnitSubType_DefaultOutput,
            componentManufacturer: kAudioUnitManufacturer_Apple,
            componentFlags: 0,
            componentFlagsMask: 0,
        };
        let waiting = Arc::new(Ring::new());
        // Two numbers a frame, left and right, each between minus one and one.
        let format = AudioStreamBasicDescription {
            mSampleRate: f64::from(rate),
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 8,
            mFramesPerPacket: 1,
            mBytesPerFrame: 8,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 32,
            mReserved: 0,
        };
        let asks = AURenderCallbackStruct { inputProc: Some(wants), inputProcRefCon: Arc::as_ptr(&waiting).cast_mut().cast() };
        // SAFETY: everything handed over lives until the calls return, except `waiting`, which this keeps for as long as
        // the Mac may ask for sound.
        unsafe {
            let found = AudioComponentFindNext(std::ptr::null_mut(), NonNull::from(&mut kind));
            if found.is_null() {
                return None;
            }
            let mut unit: AudioUnit = std::ptr::null_mut();
            if AudioComponentInstanceNew(found, NonNull::from(&mut unit)) != 0 || unit.is_null() {
                return None;
            }
            let device = Self { unit, waiting };
            let set = |what, value: *const c_void, size: usize| AudioUnitSetProperty(unit, what, kAudioUnitScope_Input, 0, value, size as u32) == 0;
            let ready = set(kAudioUnitProperty_StreamFormat, (&raw const format).cast(), size_of_val(&format))
                && set(kAudioUnitProperty_SetRenderCallback, (&raw const asks).cast(), size_of_val(&asks))
                && AudioUnitInitialize(unit) == 0
                && AudioOutputUnitStart(unit) == 0;
            ready.then_some(device)
        }
    }
}

impl Speakers for Device {
    fn waiting(&self) -> Result<usize, ()> {
        Ok(self.waiting.left())
    }

    fn write(&self, frames: &[[f32; 2]]) -> Result<(), ()> {
        self.waiting.write(frames.iter().copied());
        Ok(())
    }

    fn flush(&self) {
        self.waiting.forget();
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: once it is stopped the Mac no longer asks, and only then what it asked for is let go.
        unsafe {
            AudioOutputUnitStop(self.unit);
            AudioUnitUninitialize(self.unit);
            AudioComponentInstanceDispose(self.unit);
        }
    }
}
