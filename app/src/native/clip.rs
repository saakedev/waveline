//! Saves fifteen seconds of the picture as a video. A song of one's own keeps its sound. What another app plays belongs to
//! somebody else, so a clip of that is silent, and there is no way in here for it to be anything else.

use super::player::Sound;
use super::window::cover;
use glow::HasContext;
use stage::gl::{Gl, Kind, Target};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError};
use std::time::{Duration, Instant};
use studio::queue::file_name;

pub const SECONDS: f64 = 15.0;
/// The longer and the shorter side of a video, at most, and its pictures a second.
const LONGER: f64 = 1920.0;
const SHORTER: f64 = 1080.0;
pub(super) const PACE: f64 = 60.0;
/// Pictures on their way from the graphics card, and pictures waiting to be written.
const READING: usize = 4;
const WAITING: usize = 24;
/// The stage looks at a slice of sound before it draws, so its picture is this much behind what was heard.
const LISTENING: f64 = 0.03;
/// How long the sound takes to fade out at the end.
const FADE: f64 = 0.7;

/// A picture that is being read back, and when it was shown.
struct Reading {
    buffer: glow::Buffer,
    fence: glow::Fence,
    at: f64,
}

pub(super) struct Shot {
    /// When the first picture was shown, and how long after it this one was.
    pub began: Instant,
    pub at: f64,
    pub dots: Vec<u8>,
}

/// Fetches pictures from the graphics card without making it wait, and hands them to whoever writes them down.
pub(super) struct Camera {
    gl: Gl,
    /// The picture in the size of the video.
    small: Target,
    reading: VecDeque<Reading>,
    buffers: Vec<glow::Buffer>,
    /// Gone once there are pictures enough.
    pictures: Option<SyncSender<Shot>>,
    empty: Receiver<Vec<u8>>,
    /// Rings once there is something to write to. Waking an encoder can take seconds the first time.
    ready: Receiver<()>,
    began: Option<Instant>,
    /// The number of the next picture, sixty to a second.
    next: f64,
}

/// The other end of a camera: the pictures, where they go when they are written down, and what to ring once that can begin.
pub(super) struct Desk {
    pub shots: Receiver<Shot>,
    pub back: Sender<Vec<u8>>,
    pub wake: Sender<()>,
    pub size: [usize; 2],
}

pub struct Clip {
    camera: Camera,
    done: Receiver<Result<PathBuf, String>>,
    pub silent: bool,
}

/// Even sides, which a video needs, and no more dots than it should have.
fn fit([width, height]: [f64; 2]) -> [f64; 2] {
    let scale = (LONGER / width.max(height)).min(SHORTER / width.min(height)).min(1.0);
    [width, height].map(|side| ((side * scale / 2.0).round() * 2.0).max(64.0))
}

impl Clip {
    /// Starts one. `sound` brings what is heard of a song of one's own.
    pub fn new(gl: Gl, size: [f64; 2], sound: Option<Receiver<Sound>>, place: PathBuf) -> std::io::Result<Self> {
        let (camera, desk) = Camera::new(gl, fit(size))?;
        let (tell, done) = channel();
        let silent = sound.is_none();
        std::thread::Builder::new().name("clip".into()).spawn(move || {
            let _ = tell.send(write(&desk, sound.as_ref(), &place));
        })?;
        Ok(Self { camera, done, silent })
    }

    /// Seconds that are still to come, or none while it is being finished.
    pub fn left(&self, now: Instant) -> Option<f64> {
        self.camera.pictures.as_ref().map(|_| (SECONDS - self.camera.since(now)).max(0.0))
    }

    /// Takes the picture that has just been drawn, until there are enough.
    pub fn take(&mut self, from: Option<glow::Framebuffer>, size: [i32; 2], now: Instant) {
        if self.camera.since(now) >= SECONDS {
            self.finish();
        } else {
            self.camera.take(from, size, now);
        }
    }

    /// Nothing new comes in from here on.
    pub fn finish(&mut self) {
        self.camera.finish();
    }

    /// The video, once it is written.
    pub fn done(&self) -> Option<Result<PathBuf, String>> {
        match self.done.try_recv() {
            Ok(done) => Some(done),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("it stopped".into())),
        }
    }

    /// Waits for it, but not for ever.
    pub fn wait(mut self) {
        self.finish();
        let _ = self.done.recv_timeout(Duration::from_secs(6));
    }
}

impl Camera {
    pub fn new(gl: Gl, [width, height]: [f64; 2]) -> std::io::Result<(Self, Desk)> {
        let small = Target::new(&gl, width, height, Kind::Plain);
        let bytes = small.width * small.height * 4;
        let mut buffers = vec![];
        for _ in 0..READING {
            // SAFETY: the buffer is made and measured in the context that is current.
            unsafe {
                let buffer = gl.create_buffer().map_err(std::io::Error::other)?;
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
                gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, bytes, glow::STREAM_READ);
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
                buffers.push(buffer);
            }
        }
        let (pictures, shots) = sync_channel(WAITING);
        let (back, empty) = channel();
        let (wake, ready) = channel();
        let desk = Desk { shots, back, wake, size: [small.width as usize, small.height as usize] };
        Ok((Self { gl, small, reading: VecDeque::new(), buffers, pictures: Some(pictures), empty, ready, began: None, next: 0.0 }, desk))
    }

    /// Seconds since the first picture.
    pub fn since(&self, now: Instant) -> f64 {
        self.began.map_or(0.0, |began| (now - began).as_secs_f64())
    }

    /// Takes the picture that has just been drawn, and passes on the ones that have arrived.
    pub fn take(&mut self, from: Option<glow::Framebuffer>, size: [i32; 2], now: Instant) {
        self.arrive(false);
        if self.began.is_none() && self.ready.try_recv().is_err() {
            return;
        }
        let at = (now - *self.began.get_or_insert(now)).as_secs_f64();
        // A faster screen gives more pictures than a video needs.
        if self.pictures.is_none() || at * PACE + 0.5 < self.next {
            return;
        }
        // When the graphics card is behind, one picture is left out.
        let Some(buffer) = self.buffers.pop() else { return };
        // Pictures come a little early or late. In the video each has a place of its own, a sixtieth of a second apart.
        let number = self.next.max((at * PACE).round());
        self.next = number + 1.0;
        let at = number / PACE;
        let gl = &self.gl;
        cover(gl, from, size, Some(self.small.fbo), [self.small.width, self.small.height]);
        // SAFETY: the buffer has room for every dot of the small picture, and is left alone until the fence has passed.
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.small.fbo));
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
            gl.read_pixels(0, 0, self.small.width, self.small.height, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::BufferOffset(0));
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            match gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0) {
                Ok(fence) => self.reading.push_back(Reading { buffer, fence, at }),
                Err(_) => self.buffers.push(buffer),
            }
        }
    }

    pub fn finish(&mut self) {
        self.arrive(true);
        self.pictures = None;
    }

    /// Fetches the pictures the graphics card is done with, or all of them.
    pub fn arrive(&mut self, all: bool) {
        let bytes = (self.small.width * self.small.height * 4) as usize;
        let gl = &self.gl;
        while let Some(first) = self.reading.front() {
            // SAFETY: the buffer is only looked at after its fence, for exactly the bytes it holds, and closed again.
            let dots = unsafe {
                let wait = if all { 200_000_000 } else { 0 };
                let state = gl.client_wait_sync(first.fence, if all { glow::SYNC_FLUSH_COMMANDS_BIT } else { 0 }, wait);
                if state != glow::ALREADY_SIGNALED && state != glow::CONDITION_SATISFIED && !all {
                    return;
                }
                gl.delete_sync(first.fence);
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(first.buffer));
                let from = gl.map_buffer_range(glow::PIXEL_PACK_BUFFER, 0, bytes as i32, glow::MAP_READ_BIT);
                let mut dots = self.empty.try_recv().unwrap_or_default();
                dots.clear();
                if !from.is_null() {
                    dots.extend_from_slice(std::slice::from_raw_parts(from, bytes));
                    gl.unmap_buffer(glow::PIXEL_PACK_BUFFER);
                }
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
                dots
            };
            let Some(Reading { buffer, at, .. }) = self.reading.pop_front() else { return };
            self.buffers.push(buffer);
            if let (Some(pictures), Some(began), true) = (&self.pictures, self.began, dots.len() == bytes) {
                // A computer that can't keep up leaves pictures out; it never makes the stage wait.
                let _ = pictures.try_send(Shot { began, at, dots });
            }
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        // SAFETY: nobody uses these any more, and the context is still there.
        unsafe {
            for reading in self.reading.drain(..) {
                self.gl.delete_sync(reading.fence);
                self.gl.delete_buffer(reading.buffer);
            }
            self.buffers.drain(..).for_each(|buffer| self.gl.delete_buffer(buffer));
        }
    }
}

/// A place in the folder nothing is at yet: `…-2.mp4` when there is one already.
fn free(folder: &Path, name: &str) -> PathBuf {
    let numbered = |i: u32| folder.join(if i == 1 { format!("{name}.mp4") } else { format!("{name}-{i}.mp4") });
    (1..).map(numbered).find(|place| !place.exists()).unwrap_or_else(|| numbered(1))
}

/// Writes pictures and sound for as long as they come. `place` is the folder and the name without its ending.
fn write(desk: &Desk, sound: Option<&Receiver<Sound>>, place: &Path) -> Result<PathBuf, String> {
    settle("clip", place, |half| film(desk, sound, half))
}

/// Has a video made, and puts it where it belongs. Nobody should find half a video, so that only happens when it is whole.
pub(super) fn settle(kind: &str, place: &Path, make: impl FnOnce(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    let half = std::env::temp_dir().join(format!("waveline-{kind}-{}.mp4", std::process::id()));
    let written = make(&half).and_then(|()| {
        let folder = place.parent().ok_or("no folder")?;
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        let to = free(folder, &place.file_name().unwrap_or_default().to_string_lossy());
        // Moving doesn't work from one drive to another, copying does.
        std::fs::rename(&half, &to).or_else(|_| std::fs::copy(&half, &to).map(drop)).map_err(|error| error.to_string())?;
        Ok(to)
    });
    let _ = std::fs::remove_file(&half);
    written
}

fn film(Desk { shots, back, wake, size }: &Desk, sound: Option<&Receiver<Sound>>, file: &Path) -> Result<(), String> {
    let mut film = platform::Film::new(Some(file), *size, sound.map(|_| Track::RATE)).map_err(|error| error.to_string())?;
    let _ = wake.send(());
    let (mut track, mut told, mut end, mut first) = (Track::new(), 0, 0.0, None);
    while let Ok(Shot { began, at, dots }) = shots.recv() {
        first = Some(began);
        film.picture(at, &dots).map_err(|error| error.to_string())?;
        let _ = back.send(dots);
        end = at + 1.0 / PACE;
        if let Some(sound) = sound {
            sound.try_iter().for_each(|sound| track.take(&sound, began));
            // The last second stays here, because it may turn out to be the end, and that fades.
            told = film.sound(&track.frames, told, ((end - 1.0) * f64::from(Track::RATE)) as usize).map_err(|error| error.to_string())?;
        }
    }
    let began = first.ok_or("there was no picture")?;
    if let Some(sound) = sound {
        sound.try_iter().for_each(|sound| track.take(&sound, began));
        track.close(end);
        film.sound(&track.frames, told, track.frames.len()).map_err(|error| error.to_string())?;
    }
    film.close().map_err(|error| error.to_string())
}

/// The sound of a clip from its first picture on.
pub(super) struct Track {
    pub frames: Vec<[f32; 2]>,
    /// The last sound that came ran at another speed, and is fitted to this one.
    other: Option<Fitted>,
    /// How far it has come up after a silence, in frames.
    risen: usize,
}

impl Track {
    pub const RATE: u32 = 48_000;
    /// A sound that starts or stops at once would click.
    const EDGE: usize = 240;

    pub fn new() -> Self {
        Self { frames: vec![], other: None, risen: 0 }
    }

    pub fn take(&mut self, sound: &Sound, began: Instant) {
        let rate = f64::from(Self::RATE);
        let ended = sound.at.saturating_duration_since(began).as_secs_f64() - began.saturating_duration_since(sound.at).as_secs_f64() + LISTENING;
        let start = ((ended - sound.frames.len() as f64 / f64::from(sound.rate)) * rate) as i64;
        // It comes in pieces that follow each other. Only a real gap is one: a pause, or the next song.
        if start > self.frames.len() as i64 + Self::RATE as i64 / 20 {
            self.fall();
            self.frames.resize(start as usize, [0.0; 2]);
            (self.risen, self.other) = (0, None);
        }
        let from = self.frames.len();
        if sound.rate == Self::RATE {
            self.other = None;
            self.frames.extend_from_slice(&sound.frames);
        } else {
            let ratio = f64::from(sound.rate) / rate;
            if self.other.as_ref().is_none_or(|other| other.ratio != ratio) {
                self.other = Some(Fitted { ratio, kept: vec![], at: 0.0 });
            }
            if let Some(other) = &mut self.other {
                other.take(&sound.frames, &mut self.frames);
            }
        }
        // What was heard before the first picture is not part of it.
        if start < 0 && from == 0 {
            self.frames.drain(..self.frames.len().min(start.unsigned_abs() as usize));
        }
        for frame in &mut self.frames[from..] {
            if self.risen >= Self::EDGE {
                break;
            }
            self.risen += 1;
            *frame = frame.map(|value| value * self.risen as f32 / Self::EDGE as f32);
        }
    }

    /// Goes down softly at the end of what there is.
    fn fall(&mut self) {
        let count = self.frames.len().min(Self::EDGE);
        for (i, frame) in self.frames.iter_mut().rev().take(count).enumerate() {
            *frame = frame.map(|value| value * i as f32 / count as f32);
        }
    }

    /// Exactly as long as the pictures, and quiet at the end.
    pub fn close(&mut self, seconds: f64) {
        let end = (seconds * f64::from(Self::RATE)) as usize;
        if self.frames.len() < end {
            self.fall();
        }
        self.frames.resize(end, [0.0; 2]);
        let fade = (FADE.min(seconds) * f64::from(Self::RATE)) as usize;
        for (i, frame) in self.frames.iter_mut().rev().take(fade).enumerate() {
            *frame = frame.map(|value| value * i as f32 / fade as f32);
        }
    }
}

/// Sound made for one speed, turned into another.
struct Fitted {
    /// How many frames go in for one that comes out.
    ratio: f64,
    kept: Vec<[f32; 2]>,
    /// Where the next frame to come out lies among the ones kept.
    at: f64,
}

impl Fitted {
    fn take(&mut self, new: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        use std::f64::consts::PI;
        self.kept.extend_from_slice(new);
        // Going down, everything too high for the new speed has to go, or it would come back as another tone.
        let slow = self.ratio.max(1.0);
        let reach = 24.0 * slow;
        while self.at + reach < self.kept.len() as f64 {
            let from = (self.at - reach).ceil().max(0.0) as usize;
            let mut sum = [0.0f64; 2];
            for (i, frame) in self.kept[from..=(self.at + reach) as usize].iter().enumerate() {
                let x = ((from + i) as f64 - self.at) / slow;
                let wave = if x.abs() < 1e-9 { 1.0 } else { (PI * x).sin() / (PI * x) };
                let part = wave * (0.5 + 0.5 * (PI * x / 24.0).cos()) / slow;
                sum = [sum[0] + f64::from(frame[0]) * part, sum[1] + f64::from(frame[1]) * part];
            }
            out.push(sum.map(|value| value as f32));
            self.at += self.ratio;
        }
        let over = (self.at - reach).max(0.0) as usize;
        self.kept.drain(..over);
        self.at -= over as f64;
    }
}

/// From the dots of the graphics card, which start at the bottom, to what a video holds: light for every dot and colour
/// for every four, by the numbers of BT.709.
fn split(dots: &[u8], [width, height]: [usize; 2], out: &mut [u8]) {
    let (light, colour) = out.split_at_mut(width * height);
    for (row, line) in dots.chunks_exact(width * 4).rev().zip(light.chunks_exact_mut(width)) {
        for (dot, light) in row.chunks_exact(4).zip(line) {
            let [r, g, b] = [dot[0], dot[1], dot[2]].map(u32::from);
            *light = (((11_966 * r + 40_254 * g + 4_064 * b + 32_768) >> 16) + 16) as u8;
        }
    }
    for (rows, line) in dots.chunks_exact(width * 8).rev().zip(colour.chunks_exact_mut(width)) {
        let (one, two) = rows.split_at(width * 4);
        for ((one, two), pair) in one.chunks_exact(8).zip(two.chunks_exact(8)).zip(line.chunks_exact_mut(2)) {
            let sum = |i: usize| i32::from(one[i]) + i32::from(one[i + 4]) + i32::from(two[i]) + i32::from(two[i + 4]);
            let (r, g, b) = (sum(0), sum(1), sum(2));
            let half = 1 << 17;
            pair[0] = (((-6_596 * r - 22_189 * g + 28_785 * b + half) >> 18) + 128) as u8;
            pair[1] = (((28_785 * r - 26_145 * g - 2_640 * b + half) >> 18) + 128) as u8;
        }
    }
}

#[cfg(windows)]
pub(super) mod platform {
    use super::{split, PACE};
    use std::path::Path;
    use windows::core::{Result, HSTRING, PCWSTR};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, IStream, COINIT_MULTITHREADED, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
    use windows::Win32::UI::Shell::SHCreateMemStream;

    /// Windows counts time in tenths of a microsecond.
    const SECOND: f64 = 10_000_000.0;

    /// The encoder that comes with Windows, on the graphics card where there is one.
    pub struct Film {
        writer: IMFSinkWriter,
        pictures: u32,
        sound: Option<(u32, u32)>,
        size: [usize; 2],
        /// Where it goes when it doesn't go into a file.
        memory: Option<IStream>,
        _open: Library,
    }

    /// Open for as long as something of it is in use.
    pub struct Library;

    impl Library {
        pub fn open() -> Result<Self> {
            // SAFETY: both are closed again in `drop`, on the same thread.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                MFStartup(MF_VERSION, MFSTARTUP_LITE).map(|()| Self)
            }
        }
    }

    impl Drop for Library {
        fn drop(&mut self) {
            // SAFETY: opened in `open`, and everything made with it is gone.
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }

    impl Film {
        /// `rate` is the speed of the sound, when there is any.
        /// Without a file it stays in memory: see [`Film::bytes`].
        pub fn new(file: Option<&Path>, size: [usize; 2], rate: Option<u32>) -> Result<Self> {
            // An encoder of a graphics card can refuse what the one of Windows takes.
            Self::open(file, size, rate, true).or_else(|_| Self::open(file, size, rate, false))
        }

        fn open(file: Option<&Path>, size: [usize; 2], rate: Option<u32>, card: bool) -> Result<Self> {
            let open = Library::open()?;
            // SAFETY: plain calls with values that live as long as the calls.
            unsafe {
                let mut wishes = None;
                MFCreateAttributes(&mut wishes, 4)?;
                if let Some(wishes) = &wishes {
                    wishes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, card.into())?;
                    wishes.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
                }
                let (mut memory, mut to) = (None, None);
                if file.is_none() {
                    // The other stream Windows has for this says it can't be written to.
                    let stream = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_thread)?;
                    to = Some(MFCreateMFByteStreamOnStream(&stream)?);
                    memory = Some(stream);
                    if let Some(wishes) = &wishes {
                        wishes.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
                    }
                }
                let name = file.map(HSTRING::from);
                let writer = MFCreateSinkWriterFromURL(name.as_ref().map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr())), to.as_ref(), wishes.as_ref())?;
                let looks = |kind| -> Result<IMFMediaType> {
                    let looks = MFCreateMediaType()?;
                    looks.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                    looks.SetGUID(&MF_MT_SUBTYPE, kind)?;
                    looks.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                    looks.SetUINT64(&MF_MT_FRAME_SIZE, (size[0] as u64) << 32 | size[1] as u64)?;
                    looks.SetUINT64(&MF_MT_FRAME_RATE, (PACE as u64) << 32 | 1)?;
                    looks.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
                    looks.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                    looks.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
                    looks.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                    looks.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                    Ok(looks)
                };
                let out = looks(&MFVideoFormat_H264)?;
                out.SetUINT32(&MF_MT_AVG_BITRATE, 16_000_000)?;
                out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
                let pictures = writer.AddStream(&out)?;
                writer.SetInputMediaType(pictures, &looks(&MFVideoFormat_NV12)?, None)?;
                let sound = match rate {
                    Some(rate) => Some((sounds(&writer, rate)?, rate)),
                    None => None,
                };
                writer.BeginWriting()?;
                Ok(Self { writer, pictures, sound, size, memory, _open: open })
            }
        }

        /// The whole video, when it was made in memory.
        pub fn bytes(self) -> Result<Vec<u8>> {
            // SAFETY: as many bytes are read as there is room for.
            unsafe {
                self.writer.Finalize()?;
                let Some(stream) = &self.memory else { return Ok(vec![]) };
                let mut about = STATSTG::default();
                stream.Stat(&mut about, STATFLAG_NONAME)?;
                stream.Seek(0, STREAM_SEEK_SET, None)?;
                let mut bytes = vec![0u8; about.cbSize as usize];
                let mut read = 0;
                stream.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut read)).ok()?;
                bytes.truncate(read as usize);
                Ok(bytes)
            }
        }

        fn sample(&self, stream: u32, at: f64, long: f64, bytes: usize, fill: impl FnOnce(&mut [u8])) -> Result<()> {
            write(&self.writer, stream, at, long, bytes, fill)
        }

        pub fn picture(&mut self, at: f64, dots: &[u8]) -> Result<()> {
            let bytes = self.size[0] * self.size[1] * 3 / 2;
            self.sample(self.pictures, at, 1.0 / PACE, bytes, |out| split(dots, self.size, out))
        }

        /// Hands over the frames of the sound up to `to`, and says how far it got.
        pub fn sound(&mut self, frames: &[[f32; 2]], mut from: usize, to: usize) -> Result<usize> {
            let Some((stream, rate)) = self.sound else { return Ok(from) };
            let to = to.min(frames.len());
            while from < to {
                let piece = &frames[from..to.min(from + 4_800)];
                hear(&self.writer, stream, rate, from, piece)?;
                from += piece.len();
            }
            Ok(from)
        }

        pub fn close(self) -> Result<()> {
            // SAFETY: nothing is written after this.
            unsafe { self.writer.Finalize() }
        }
    }

    /// Makes room for sound in a video, and says under which number.
    unsafe fn sounds(writer: &IMFSinkWriter, rate: u32) -> Result<u32> {
        let looks = |kind| -> Result<IMFMediaType> {
            // SAFETY: plain calls with values that live as long as the calls.
            unsafe {
                let looks = MFCreateMediaType()?;
                looks.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                looks.SetGUID(&MF_MT_SUBTYPE, kind)?;
                looks.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                looks.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
                looks.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                Ok(looks)
            }
        };
        // SAFETY: the same.
        unsafe {
            let out = looks(&MFAudioFormat_AAC)?;
            out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?;
            let stream = writer.AddStream(&out)?;
            let plain = looks(&MFAudioFormat_PCM)?;
            plain.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            plain.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * 4)?;
            writer.SetInputMediaType(stream, &plain, None)?;
            Ok(stream)
        }
    }

    fn write(writer: &IMFSinkWriter, stream: u32, at: f64, long: f64, bytes: usize, fill: impl FnOnce(&mut [u8])) -> Result<()> {
        // SAFETY: the buffer is filled between lock and unlock, and exactly as many bytes as were asked for.
        unsafe {
            let buffer = MFCreateMemoryBuffer(bytes as u32)?;
            let mut place = std::ptr::null_mut();
            buffer.Lock(&mut place, None, None)?;
            fill(std::slice::from_raw_parts_mut(place, bytes));
            buffer.Unlock()?;
            buffer.SetCurrentLength(bytes as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime((at * SECOND) as i64)?;
            sample.SetSampleDuration((long * SECOND) as i64)?;
            writer.WriteSample(stream, &sample)
        }
    }

    /// Writes a piece of sound that begins at the frame `from`.
    fn hear(writer: &IMFSinkWriter, stream: u32, rate: u32, from: usize, piece: &[[f32; 2]]) -> Result<()> {
        let time = |count: usize| count as f64 / f64::from(rate);
        write(writer, stream, time(from), time(piece.len()), piece.len() * 4, |out| {
            for (value, two) in piece.iter().flatten().zip(out.chunks_exact_mut(2)) {
                two.copy_from_slice(&((value.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
            }
        })
    }

    /// Joins short videos that were made in memory to one, as they are. Each comes with how long it is.
    pub fn join(parts: &[(std::sync::Arc<Vec<u8>>, f64)], sound: Option<(&[[f32; 2]], u32)>, file: &Path) -> Result<()> {
        let _open = Library::open()?;
        // SAFETY: plain calls with values that live as long as the calls.
        unsafe {
            // Otherwise the writer lets nobody go on who is ahead with the pictures or the sound, and here both come from one hand.
            let mut wishes = None;
            MFCreateAttributes(&mut wishes, 1)?;
            if let Some(wishes) = &wishes {
                wishes.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            }
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(file), None, wishes.as_ref())?;
            let (mut pictures, mut heard, mut began, mut told) = (None, None, 0.0, 0);
            // The sound up to here, so that it lies next to its pictures in the file.
            let mut speak = |until: f64, stream: Option<u32>| -> Result<()> {
                let (Some((frames, rate)), Some(stream)) = (sound, stream) else { return Ok(()) };
                let end = ((until * f64::from(rate)) as usize).min(frames.len());
                while told < end {
                    let piece = &frames[told..end.min(told + 4_800)];
                    hear(&writer, stream, rate, told, piece)?;
                    told += piece.len();
                }
                Ok(())
            };
            for (bytes, long) in parts {
                let stream = SHCreateMemStream(Some(bytes)).ok_or_else(windows::core::Error::from_thread)?;
                let reader = MFCreateSourceReaderFromByteStream(&MFCreateMFByteStreamOnStream(&stream)?, None)?;
                let which = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
                let looks = reader.GetNativeMediaType(which, 0)?;
                reader.SetCurrentMediaType(which, None, &looks)?;
                let to = if let Some(to) = pictures {
                    to
                } else {
                    let to = writer.AddStream(&looks)?;
                    writer.SetInputMediaType(to, &looks, None)?;
                    if let Some((_, rate)) = sound {
                        heard = Some(sounds(&writer, rate)?);
                    }
                    writer.BeginWriting()?;
                    *pictures.insert(to)
                };
                loop {
                    let (mut flags, mut at, mut sample) = (0, 0, None);
                    reader.ReadSample(which, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample))?;
                    if let Some(sample) = sample {
                        let shift = (began * SECOND) as i64;
                        sample.SetSampleTime(at + shift)?;
                        // Pictures that are kept in another order carry a second time.
                        if let Ok(other) = sample.GetUINT64(&MFSampleExtension_DecodeTimestamp) {
                            sample.SetUINT64(&MFSampleExtension_DecodeTimestamp, (other as i64 + shift) as u64)?;
                        }
                        writer.WriteSample(to, &sample)?;
                        // In whole tenths of a second, or it would come in crumbs.
                        speak(((began + at as f64 / SECOND) * 10.0).floor() / 10.0, heard)?;
                    }
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        break;
                    }
                }
                began += long;
                speak(began, heard)?;
            }
            writer.Finalize()
        }
    }

    /// Where videos go: a folder of its own among the videos of whoever is signed in.
    pub fn folder() -> Option<std::path::PathBuf> {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
        // SAFETY: the name is copied before it is given back.
        unsafe {
            let name = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
            let folder = name.to_string().ok();
            CoTaskMemFree(Some(name.0.cast()));
            folder.map(|folder| std::path::PathBuf::from(folder).join("Waveline"))
        }
    }

    /// Opens the folder with this file picked out.
    pub fn reveal(file: &Path) {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    }
}

#[cfg(target_os = "macos")]
pub(super) use super::mac::film as platform;

// File recording is not advertised on these platforms. Do not create a partial clip
// or open a folder if a stale command still reaches the recorder.
#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use std::path::{Path, PathBuf};

    pub enum Film {}

    impl Film {
        pub fn new(_: Option<&Path>, _: [usize; 2], _: Option<u32>) -> Result<Self, String> {
            Err("Clip recording is unavailable on this platform.".into())
        }
        pub fn picture(&mut self, _: f64, _: &[u8]) -> Result<(), String> {
            match *self {}
        }
        pub fn sound(&mut self, _: &[[f32; 2]], _: usize, _: usize) -> Result<usize, String> {
            match *self {}
        }
        pub fn close(self) -> Result<(), String> {
            match self {}
        }
    }

    pub fn folder() -> Option<PathBuf> {
        None
    }

    pub fn reveal(_: &Path) {}
}

/// Where a clip of this song goes, without its ending. Tests keep theirs beside their settings.
pub fn place(title: &str) -> Option<PathBuf> {
    let test = std::env::var_os("WAVELINE_TEST_PROFILE").filter(|_| cfg!(feature = "rehearsal"));
    let folder = test.map(|folder| PathBuf::from(folder).join("clips")).or_else(platform::folder)?;
    Some(folder.join(file_name(title)))
}

pub fn reveal(file: &Path) {
    if cfg!(feature = "rehearsal") {
        println!("would show {}", file.display());
    } else {
        platform::reveal(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_is_never_too_large_and_always_even() {
        assert_eq!(fit([3840.0, 2160.0]), [1920.0, 1080.0]);
        assert_eq!(fit([2160.0, 3840.0]), [1080.0, 1920.0]);
        assert_eq!(fit([1441.0, 899.0]).map(|side| side % 2.0), [0.0; 2]);
        assert_eq!(fit([1440.0, 900.0]), [1440.0, 900.0]);
    }

    #[test]
    fn colours_come_out_as_a_video_wants_them() {
        // Two by two of one colour: white, black, red.
        for (dot, wants) in [([255, 255, 255], [235, 128, 128]), ([0, 0, 0], [16, 128, 128]), ([255, 0, 0], [63, 102, 240])] {
            let dots: Vec<u8> = (0..4).flat_map(|_| [dot[0], dot[1], dot[2], 255]).collect();
            let mut out = [0; 6];
            split(&dots, [2, 2], &mut out);
            assert_eq!([out[0], out[4], out[5]], wants);
        }
        // The first row in memory is the lowest one of the picture.
        let mut dots = [0u8; 16];
        dots[8..].fill(255);
        let mut out = [0; 6];
        split(&dots, [2, 2], &mut out);
        assert_eq!(out[..4], [235, 235, 16, 16]);
    }

    fn sound(began: Instant, end: f64, rate: u32, frames: Vec<[f32; 2]>) -> Sound {
        Sound { at: began + Duration::from_secs_f64(end - LISTENING), rate, frames }
    }

    #[cfg(windows)]
    #[test]
    fn videos_made_in_memory_become_one() {
        let part = || {
            let mut film = platform::Film::new(None, [640, 360], None).unwrap();
            let dots = vec![90; 640 * 360 * 4];
            (0..300).for_each(|i| film.picture(f64::from(i) / PACE, &dots).unwrap());
            (std::sync::Arc::new(film.bytes().unwrap()), 5.0)
        };
        let parts = [part(), part()];
        assert_eq!(&parts[0].0[4..8], b"ftyp");
        let file = std::env::temp_dir().join(format!("waveline-test-{}.mp4", std::process::id()));
        platform::join(&parts, Some((&vec![[0.1; 2]; 480_000], 48_000)), &file).unwrap();
        let joined = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(joined.windows(4).any(|word| word == b"moov"));
    }

    #[test]
    fn sound_lies_where_it_was_heard() {
        let began = Instant::now() + Duration::from_secs(1);
        let mut track = Track::new();
        // Half of the first piece was heard before the first picture.
        track.take(&sound(began, 0.05, 48_000, vec![[0.5; 2]; 4_800]), began);
        assert_eq!(track.frames.len(), 2_400);
        // A piece that comes a moment late still follows the one before.
        track.take(&sound(began, 0.12, 48_000, vec![[0.5; 2]; 2_400]), began);
        assert_eq!(track.frames.len(), 4_800);
        // After a pause it goes on where it should, and nothing jumps.
        track.take(&sound(began, 1.1, 48_000, vec![[0.5; 2]; 4_800]), began);
        assert!((track.frames.len() as i64 - 52_800).abs() < 3);
        let most = track.frames.windows(2).skip(300).map(|two| (two[0][0] - two[1][0]).abs()).fold(0.0, f32::max);
        assert!(most < 0.01, "{most}");
        track.close(2.0);
        assert_eq!((track.frames.len(), track.frames[95_999]), (96_000, [0.0; 2]));
    }

    #[test]
    fn another_speed_keeps_the_tone() {
        for rate in [44_100u32, 96_000, 192_000, 22_050] {
            let wave = |i: usize, rate: u32| (i as f64 / f64::from(rate) * 1_000.0 * std::f64::consts::TAU).sin() as f32 * 0.5;
            let mut fitted = Fitted { ratio: f64::from(rate) / 48_000.0, kept: vec![], at: 0.0 };
            let mut out = vec![];
            let all: Vec<[f32; 2]> = (0..rate as usize / 2).map(|i| [wave(i, rate); 2]).collect();
            all.chunks(441).for_each(|piece| fitted.take(piece, &mut out));
            assert!((out.len() as i64 - 24_000).abs() < 60, "{rate}: {}", out.len());
            let off = out.iter().enumerate().skip(200).map(|(i, frame)| (frame[0] - wave(i, 48_000)).abs()).fold(0.0, f32::max);
            assert!(off < 0.004, "{rate}: {off}");
        }
        // A tone too high for the new speed is gone, not turned into another one.
        let mut fitted = Fitted { ratio: 2.0, kept: vec![], at: 0.0 };
        let mut out = vec![];
        let high: Vec<[f32; 2]> = (0..48_000).map(|i| [(i as f64 / 96_000.0 * 30_000.0 * std::f64::consts::TAU).sin() as f32; 2]).collect();
        fitted.take(&high, &mut out);
        assert!(out.iter().skip(200).all(|frame| frame[0].abs() < 0.01));
    }

    /// Needs the encoder of Windows, which a computer without a screen may not have.
    /// The picture turns white at every full second, and the sound clicks at the same moment.
    #[test]
    #[cfg(any(windows, target_os = "macos"))]
    #[ignore = "writes a video"]
    fn a_video_with_its_sound() {
        let size = [640usize, 360];
        let file = std::env::temp_dir().join("waveline-test.mp4");
        let mut film = platform::Film::new(Some(&file), size, Some(48_000)).unwrap();
        for i in 0..240 {
            let bright = if i % 60 < 6 { 255 } else { 20 };
            film.picture(f64::from(i) / 60.0, &vec![bright; size[0] * size[1] * 4]).unwrap();
        }
        let frames: Vec<[f32; 2]> = (0..192_000).map(|i| if i % 48_000 < 2_400 { [((i as f32) * 0.13).sin() * 0.7; 2] } else { [0.0; 2] }).collect();
        film.sound(&frames, 0, frames.len()).unwrap();
        film.close().unwrap();
        println!("{}", file.display());
        assert!(std::fs::metadata(&file).unwrap().len() > 10_000);
    }
}
