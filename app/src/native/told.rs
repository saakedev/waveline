//! Tells Windows which song Waveline plays, so that it stands in the panel with the volume and on the lock screen, and
//! the keys for music on a keyboard or on headphones work.

pub use platform::Told;

#[cfg(windows)]
mod platform {
    use crate::playing::{Cover, Press, Song, COVER};
    use std::io::Cursor;
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::time::{Duration, Instant};
    use windows::core::{factory, Result, HSTRING};
    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs, SystemMediaTransportControls as Controls,
        SystemMediaTransportControlsButton as Button, SystemMediaTransportControlsButtonPressedEventArgs, SystemMediaTransportControlsTimelineProperties,
    };
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

    /// Windows counts in tenths of a microsecond.
    const TICKS: f64 = 1e7;
    /// How often the place in the song is told again.
    const OFTEN: Duration = Duration::from_secs(4);

    pub struct Told {
        controls: Controls,
        pressed: Receiver<Press>,
        /// The song that Windows knows of, and whether with its cover.
        song: Option<(String, bool)>,
        playing: Option<bool>,
        /// The place that was told last, and when.
        place: (f64, Instant),
    }

    impl Told {
        /// `window` is the handle of the window the keys belong to.
        pub fn new(window: isize) -> Result<Self> {
            let maker = factory::<Controls, ISystemMediaTransportControlsInterop>()?;
            // SAFETY: the handle is of a window of this thread that is still open.
            let controls: Controls = unsafe { maker.GetForWindow(HWND(window as *mut _)) }?;
            controls.SetIsEnabled(false)?;
            let (sender, pressed) = channel();
            listen(&controls, &sender)?;
            Ok(Self { controls, pressed, song: None, playing: None, place: (0.0, Instant::now()) })
        }

        /// The keys somebody has pressed since the last time.
        pub fn pressed(&self) -> Vec<Press> {
            self.pressed.try_iter().collect()
        }

        /// Once a picture. Without a song of its own Waveline leaves the keys to whoever plays.
        pub fn tell(&mut self, song: Option<&Song>) {
            let done = self.tell_all(song);
            if let (true, Err(error)) = (cfg!(feature = "rehearsal"), done) {
                println!("Windows was not told: {error}");
            }
        }

        fn tell_all(&mut self, song: Option<&Song>) -> Result<()> {
            let Some(song) = song else {
                if self.song.take().is_some() {
                    self.playing = None;
                    self.controls.SetIsEnabled(false)?;
                }
                return Ok(());
            };
            let known = (song.id.clone(), song.cover.is_some());
            let new = self.song.as_ref() != Some(&known);
            if new {
                self.song = Some(known);
                self.controls.SetIsEnabled(true)?;
                self.controls.SetIsPlayEnabled(true)?;
                self.controls.SetIsPauseEnabled(true)?;
                self.controls.SetIsPreviousEnabled(true)?;
                self.controls.SetIsNextEnabled(song.next)?;
                let words = self.controls.DisplayUpdater()?;
                words.ClearAll()?;
                words.SetType(MediaPlaybackType::Music)?;
                words.MusicProperties()?.SetTitle(&HSTRING::from(&song.title))?;
                words.MusicProperties()?.SetArtist(&HSTRING::from(&song.artist))?;
                if let Some(art) = song.cover.as_ref().and_then(|cover| art(cover).ok()) {
                    words.SetThumbnail(&art)?;
                }
                words.Update()?;
            }
            let turned = self.playing != Some(song.playing);
            if turned {
                self.playing = Some(song.playing);
                self.controls.SetPlaybackStatus(if song.playing { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused })?;
            }
            let now = song.position();
            let (told, at) = self.place;
            let expected = told + if song.playing { at.elapsed().as_secs_f64() } else { 0.0 };
            if new || turned || at.elapsed() > OFTEN || (now - expected).abs() > 1.0 {
                self.place = (now, Instant::now());
                let span = |seconds: f64| TimeSpan { Duration: (seconds * TICKS) as i64 };
                let line = SystemMediaTransportControlsTimelineProperties::new()?;
                line.SetStartTime(span(0.0))?;
                line.SetMinSeekTime(span(0.0))?;
                line.SetPosition(span(now.min(song.duration)))?;
                line.SetMaxSeekTime(span(song.duration))?;
                line.SetEndTime(span(song.duration))?;
                self.controls.UpdateTimelineProperties(&line)?;
            }
            Ok(())
        }
    }

    fn listen(controls: &Controls, sender: &Sender<Press>) -> Result<()> {
        let keys = sender.clone();
        controls.ButtonPressed(&TypedEventHandler::<Controls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, what| {
            let press = match what.ok()?.Button()? {
                Button::Play => Press::Play(true),
                Button::Pause | Button::Stop => Press::Play(false),
                Button::Next => Press::Next,
                Button::Previous => Press::Previous,
                _ => return Ok(()),
            };
            let _ = keys.send(press);
            Ok(())
        }))?;
        let places = sender.clone();
        controls.PlaybackPositionChangeRequested(&TypedEventHandler::<Controls, PlaybackPositionChangeRequestedEventArgs>::new(move |_, what| {
            let _ = places.send(Press::Seek(what.ok()?.RequestedPlaybackPosition()?.Duration as f64 / TICKS));
            Ok(())
        }))?;
        Ok(())
    }

    /// The cover as a picture Windows can read.
    fn art(cover: &Cover) -> Result<RandomAccessStreamReference> {
        let mut bytes = Cursor::new(vec![]);
        image::write_buffer_with_format(&mut bytes, &cover.dots, COVER, COVER, image::ExtendedColorType::Rgba8, image::ImageFormat::Png)
            .map_err(|_| windows::core::Error::empty())?;
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(bytes.get_ref())?;
        writer.StoreAsync()?.join()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        RandomAccessStreamReference::CreateFromStream(&stream)
    }
}

#[cfg(target_os = "linux")]
mod platform {
    pub use crate::native::bus::Told;
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use crate::playing::{Press, Song};

    pub struct Told;

    impl Told {
        pub fn pressed(&self) -> Vec<Press> {
            vec![]
        }
        pub fn tell(&mut self, _: Option<&Song>) {}
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::Told;
    use crate::playing::{Cover, Press, Song, COVER};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use windows::core::{h, w, Result};
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DispatchMessageW, PeekMessageW, MSG, PM_REMOVE, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW};

    /// For a few seconds Windows' own panel shows this song, so it only runs when it is asked for:
    /// `cargo test -p waveline told -- --ignored`
    #[test]
    #[ignore]
    fn windows_knows_the_song_and_passes_the_keys_on() -> Result<()> {
        // SAFETY: a plain window that is never shown, used on the thread that made it.
        let window = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("told"), WS_OVERLAPPEDWINDOW, 0, 0, 100, 100, None, None, None, None) }?;
        let mut told = Told::new(window.0 as isize)?;
        let cover = Arc::new(Cover { dots: vec![200; (COVER * COVER * 4) as usize], light: None });
        let mut song = Song::own(7, "Waveline’s own test".into(), "Nobody".into(), Some(cover), true, [12.0, 90.0], true);
        let mut turn = |song: &Song, what: &mut dyn FnMut(&Told) -> bool| {
            let from = Instant::now();
            while from.elapsed() < Duration::from_secs(5) {
                let mut message = MSG::default();
                // SAFETY: the messages of this thread, for the window above.
                unsafe {
                    while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&message);
                    }
                }
                told.tell(Some(song));
                if what(&told) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
        let manager = Manager::RequestAsync()?.join()?;
        let mut mine = None;
        assert!(turn(&song, &mut |_| {
            let all = manager.GetSessions().map(|all| all.into_iter().collect::<Vec<_>>()).unwrap_or_default();
            mine = all.into_iter().find(|one| {
                one.TryGetMediaPropertiesAsync()
                    .and_then(|asked| asked.join())
                    .and_then(|words| words.Title())
                    .is_ok_and(|title| title == *h!("Waveline’s own test"))
            });
            mine.is_some()
        }));
        let mine = mine.expect("the song is there");
        let words = mine.TryGetMediaPropertiesAsync()?.join()?;
        assert_eq!((words.Artist()?.to_string(), words.Thumbnail().is_ok()), ("Nobody".to_string(), true));
        assert_eq!(mine.GetTimelineProperties()?.EndTime()?.Duration, 900_000_000);
        let orders = [mine.TryPauseAsync()?, mine.TrySkipNextAsync()?, mine.TrySkipPreviousAsync()?, mine.TryChangePlaybackPositionAsync(300_000_000)?];
        let mut came = vec![];
        turn(&song, &mut |told| {
            came.extend(told.pressed());
            came.len() == orders.len()
        });
        for press in [Press::Play(false), Press::Next, Press::Previous, Press::Seek(30.0)] {
            assert!(came.contains(&press), "{press:?} is not among {came:?}");
        }
        song.playing = false;
        assert!(turn(&song, &mut |_| mine.GetPlaybackInfo().and_then(|info| info.PlaybackStatus()).is_ok_and(|status| status.0 == 5)));
        Ok(())
    }
}
