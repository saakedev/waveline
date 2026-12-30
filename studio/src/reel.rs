//! Opens song files and unwinds them, a little at a time: MP3, FLAC, AAC, ALAC, Vorbis, Opus, WAV and AIFF, in whatever
//! they are wrapped.

use crate::queue::{called, Kind, Track};
use std::io::{Read, Seek, SeekFrom};
use std::sync::LazyLock;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{MetadataOptions, StandardTag, StandardVisualKey};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, TimeBase};

/// The endings of files that may hold a song.
pub const ENDINGS: [&str; 17] = ["mp3", "flac", "wav", "wave", "m4a", "aac", "ogg", "oga", "opus", "aif", "aiff", "aifc", "caf", "mp4", "webm", "mka", "alac"];

pub fn is_song(path: &str) -> bool {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    // Macs leave a `._song.mp3` next to each song on foreign drives. It holds no sound.
    !file.starts_with("._") && file.rsplit_once('.').is_some_and(|(_, ending)| ENDINGS.iter().any(|known| ending.eq_ignore_ascii_case(known)))
}

static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
    codecs
});

/// What a file says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub seconds: f64,
    /// Its cover, as a JPEG, PNG or whatever it came as.
    pub cover: Option<Vec<u8>>,
}

impl About {
    /// The song for the queue. What it doesn't say about itself is read from its name.
    pub fn track(self, path: String) -> Track {
        let (title, artist) = called(&path);
        // A title without an artist still trusts a name that agrees with it.
        let agrees = self.title.is_empty() || self.title.eq_ignore_ascii_case(&title);
        Track {
            id: 0,
            kind: Kind::File(path),
            title: if self.title.is_empty() { title } else { self.title },
            artist: if self.artist.is_empty() && agrees { artist } else { self.artist },
            album: self.album,
            seconds: self.seconds,
        }
    }
}

pub struct Reel {
    /// Only gone when a file could not be opened a second time.
    format: Option<Box<dyn FormatReader>>,
    name: String,
    /// The tags of a WAV, which the reader of those keeps to itself.
    noted: About,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    base: Option<TimeBase>,
    rate: u32,
    seconds: f64,
    all: Vec<f32>,
    /// The piece that was unwound last, and which frame of the song it begins with.
    out: Vec<[f32; 2]>,
    at: u64,
    /// It has not been handed out yet.
    fresh: bool,
    /// Everything before this frame is left out after a jump.
    from: u64,
    /// It was unwound to its end.
    over: bool,
}

fn probe(stream: MediaSourceStream<'static>, name: &str) -> Result<Box<dyn FormatReader>, String> {
    let mut hint = Hint::new();
    if let Some((_, ending)) = name.rsplit_once('.') {
        hint.with_extension(ending);
    }
    symphonia::default::get_probe().probe(&hint, stream, FormatOptions::default(), MetadataOptions::default()).map_err(|error| error.to_string())
}

/// What a WAV says about itself.
fn note(source: &mut (impl Read + Seek)) -> std::io::Result<About> {
    let mut about = About::default();
    let mut head = [0; 12];
    source.read_exact(&mut head)?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return Ok(about);
    }
    let mut head = [0; 8];
    while source.read_exact(&mut head).is_ok() {
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        // Every part begins at an even place.
        let next = i64::from(size) + i64::from(size % 2);
        if &head[..4] != b"LIST" || size > 1 << 20 {
            source.seek(SeekFrom::Current(next))?;
            continue;
        }
        let mut list = vec![0; next as usize];
        source.read_exact(&mut list)?;
        let mut rest = list.strip_prefix(b"INFO").unwrap_or_default();
        while let Some((head, more)) = rest.split_at_checked(8) {
            let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            let Some(text) = more.get(..size) else { break };
            let place = match &head[..4] {
                b"INAM" => Some(&mut about.title),
                b"IART" => Some(&mut about.artist),
                b"IPRD" => Some(&mut about.album),
                _ => None,
            };
            if let Some(place) = place {
                *place = trimmed(&String::from_utf8_lossy(text)).to_string();
            }
            rest = more.get(size + size % 2..).unwrap_or_default();
        }
    }
    Ok(about)
}

fn trimmed(text: &str) -> &str {
    text.trim_matches(|letter: char| letter.is_whitespace() || letter == '\0')
}

impl Reel {
    /// `name` is only a hint: what is inside counts.
    pub fn open(source: impl Read + Seek + Send + Sync + 'static, name: &str) -> Result<Self, String> {
        let mut source = source;
        let noted = note(&mut source).unwrap_or_default();
        let size = source.seek(SeekFrom::End(0)).and_then(|size| source.rewind().map(|()| size)).ok();
        let stream = MediaSourceStream::new(Box::new(Source { inner: source, size }), Default::default());
        let wrong = |error: Error| error.to_string();
        let format = probe(stream, name)?;
        let track = format.default_track(TrackType::Audio).ok_or("there is no sound in it")?;
        let (id, base) = (track.id, track.time_base);
        let about = track.codec_params.as_ref().and_then(|about| about.audio()).ok_or("there is no sound in it")?;
        let decoder = CODECS.make_audio_decoder(about, &AudioDecoderOptions::default()).map_err(wrong)?;
        let rate = about.sample_rate.unwrap_or(0);
        let seconds = match (track.num_frames, track.duration, base) {
            (_, Some(duration), Some(base)) => base.calc_duration(duration).map_or(0.0, |time| time.as_secs_f64()),
            (Some(frames), ..) if rate > 0 => frames as f64 / f64::from(rate),
            _ => 0.0,
        };
        // An HE-AAC file can name twice the sample rate of the AAC core that the decoder actually delivers.
        let rate = decoder.codec_params().sample_rate.unwrap_or(rate);
        let format = Some(format);
        let mut reel = Self {
            format,
            name: name.into(),
            noted,
            over: false,
            decoder,
            track: id,
            base,
            rate,
            seconds,
            all: vec![],
            out: vec![],
            at: 0,
            fresh: false,
            from: 0,
        };
        if reel.rate == 0 {
            // Some files only say so with their first sound.
            reel.fresh = reel.fill();
            if reel.rate == 0 {
                return Err("nobody can tell how fast it plays".into());
            }
        }
        Ok(reel)
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// How long it says it is, or nothing.
    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    pub fn about(&mut self) -> About {
        let mut about = About { seconds: self.seconds, ..Default::default() };
        let (mut band, mut front) = (String::new(), false);
        let Some(format) = &mut self.format else { return about };
        let mut metadata = format.metadata();
        while let Some(revision) = metadata.current().cloned() {
            let own = revision.per_track.iter().filter(|own| own.track_id == u64::from(self.track)).map(|own| &own.metadata);
            for part in std::iter::once(&revision.media).chain(own) {
                for tag in part.tags.iter().filter_map(|tag| tag.std.as_ref()) {
                    let (place, text) = match tag {
                        StandardTag::TrackTitle(text) => (&mut about.title, text),
                        StandardTag::Artist(text) => (&mut about.artist, text),
                        StandardTag::Album(text) => (&mut about.album, text),
                        StandardTag::AlbumArtist(text) => (&mut band, text),
                        _ => continue,
                    };
                    if place.is_empty() {
                        *place = trimmed(text).to_string();
                    }
                }
                for visual in &part.visuals {
                    let is_front = visual.usage == Some(StandardVisualKey::FrontCover);
                    if about.cover.is_none() || (is_front && !front) {
                        about.cover = Some(visual.data.to_vec());
                        front = is_front;
                    }
                }
            }
            if metadata.is_latest() {
                break;
            }
            metadata.pop();
        }
        if about.artist.is_empty() {
            about.artist = band;
        }
        for (place, noted) in [(&mut about.title, &self.noted.title), (&mut about.artist, &self.noted.artist), (&mut about.album, &self.noted.album)] {
            if place.is_empty() {
                place.clone_from(noted);
            }
        }
        about
    }

    /// The next piece of the song, left and right, and which frame it begins with. Nothing when it is over.
    pub fn next(&mut self) -> Option<(u64, &[[f32; 2]])> {
        if !std::mem::take(&mut self.fresh) && !self.fill() {
            return None;
        }
        Some((self.at, &self.out))
    }

    /// Goes to a moment of the song, in seconds. A file that can't jump stays where it is and says so.
    pub fn seek(&mut self, seconds: f64) -> bool {
        let Some(time) = Time::try_from_secs_f64(seconds.max(0.0)) else { return false };
        if std::mem::take(&mut self.over) {
            // Some readers never find their way back from the end, so the file is begun anew.
            let Some(mut stream) = self.format.take().map(|format| format.into_inner()) else { return false };
            self.format = stream.seek(SeekFrom::Start(0)).ok().and_then(|_| probe(stream, &self.name).ok());
        }
        let Some(format) = &mut self.format else { return false };
        let done = format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) }).is_ok();
        if done {
            self.decoder.reset();
            self.fresh = false;
            self.from = (seconds.max(0.0) * f64::from(self.rate)).round() as u64;
            self.at = self.from;
            self.out.clear();
        }
        done
    }

    /// Unwinds until there is something to hear.
    fn fill(&mut self) -> bool {
        // A few broken pieces are left out; a file of nothing else is given up on.
        let mut broken = 0;
        loop {
            let Some(Ok(Some(packet))) = self.format.as_mut().map(|format| format.next_packet()) else {
                self.over = true;
                return false;
            };
            if packet.track_id != self.track {
                continue;
            }
            let begins = self.begins(&packet);
            match self.decoder.decode(&packet) {
                Ok(sound) => {
                    let (rate, sides) = (sound.spec().rate(), sound.spec().channels().count());
                    if sound.is_empty() || sides == 0 {
                        continue;
                    }
                    if self.rate == 0 {
                        self.rate = rate;
                    }
                    sound.copy_to_vec_interleaved(&mut self.all);
                    let start = begins.unwrap_or(self.at + self.out.len() as u64);
                    // The jump lands a little early, on the last place a file can be picked up from.
                    let early = self.from.saturating_sub(start).min((self.all.len() / sides) as u64);
                    self.out.clear();
                    self.out.extend(self.all.chunks_exact(sides).skip(early as usize).map(two));
                    self.at = start + early;
                    if !self.out.is_empty() {
                        return true;
                    }
                }
                Err(Error::DecodeError(_)) if broken < 200 => broken += 1,
                Err(_) => return false,
            }
        }
    }

    fn begins(&self, packet: &Packet) -> Option<u64> {
        let time = self.base?.calc_time(packet.pts)?.as_secs_f64();
        (self.rate > 0).then(|| (time.max(0.0) * f64::from(self.rate)).round() as u64)
    }
}

/// However many speakers it was made for, there are two here.
fn two(frame: &[f32]) -> [f32; 2] {
    const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match *frame {
        [] => [0.0; 2],
        [one] => [one, one],
        [left, right] => [left, right],
        [left, right, middle] => [left + middle * HALF, right + middle * HALF],
        [left, right, back_left, back_right] => [(left + back_left) * 0.5, (right + back_right) * 0.5],
        [left, right, middle, back_left, back_right] => [left + (middle + back_left) * HALF, right + (middle + back_right) * HALF],
        // The sixth is the rumble, which everything else carries as well.
        [left, right, middle, _, back_left, back_right, ..] => [left + (middle + back_left) * HALF, right + (middle + back_right) * HALF],
    }
}

/// A file, or anything else that can be read from any place.
struct Source<S> {
    inner: S,
    size: Option<u64>,
}

impl<S: Read> Read for Source<S> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(into)
    }
}

impl<S: Seek> Seek for Source<S> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

impl<S: Read + Seek + Send + Sync> MediaSource for Source<S> {
    fn is_seekable(&self) -> bool {
        self.size.is_some()
    }
    fn byte_len(&self) -> Option<u64> {
        self.size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Counts up, so that every frame says which one it is.
    fn wav(sides: u16, frames: u32) -> Vec<u8> {
        let mut file = vec![];
        let size = frames * u32::from(sides) * 2;
        for part in [&b"RIFF"[..], &(36 + size).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &sides.to_le_bytes()] {
            file.extend_from_slice(part);
        }
        for part in [&8000u32.to_le_bytes()[..], &(8000 * u32::from(sides) * 2).to_le_bytes(), &(sides * 2).to_le_bytes(), &16u16.to_le_bytes()] {
            file.extend_from_slice(part);
        }
        file.extend_from_slice(b"data");
        file.extend_from_slice(&size.to_le_bytes());
        for frame in 0..frames {
            (0..sides).for_each(|_| file.extend_from_slice(&((frame % 30_000) as i16).to_le_bytes()));
        }
        file
    }

    fn number(frame: &[f32; 2]) -> i64 {
        (f64::from(frame[0]) * 32_768.0).round() as i64
    }

    #[test]
    fn unwinds_a_song_and_jumps_in_it() {
        let mut reel = Reel::open(Cursor::new(wav(1, 24_000)), "song.wav").expect("a song");
        assert_eq!((reel.rate(), reel.seconds()), (8000, 3.0));
        let mut heard = 0;
        while let Some((at, piece)) = reel.next() {
            assert_eq!((at, number(&piece[0]), piece[0][0]), (heard, heard as i64, piece[0][1]));
            heard += piece.len() as u64;
        }
        assert_eq!(heard, 24_000);
        assert!(reel.seek(1.51));
        let (at, piece) = reel.next().expect("more of it");
        assert_eq!((at, number(&piece[0])), (12_080, 12_080));
    }

    #[test]
    fn says_no_to_what_is_no_song() {
        assert!(Reel::open(Cursor::new(b"Dear diary, today I heard a song.".repeat(100)), "diary.mp3").is_err());
        assert!(Reel::open(Cursor::new(vec![]), "nothing.wav").is_err());
        assert!(is_song("C:\\Music\\A.FLAC") && !is_song("cover.jpg") && !is_song("/x/._a.mp3") && !is_song("mp3"));
    }
}
