//! What Windows knows about the song Waveline plays, and whether Waveline does as it is told by the keys for music.
//! Only ever touches Waveline's own entry: cargo run -p waveline --example keys [play|pause|next|previous|<seconds>]

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    let manager = Manager::RequestAsync()?.join()?;
    println!("{} apps play or could", manager.GetSessions()?.Size()?);
    for session in manager.GetSessions()? {
        let app = session.SourceAppUserModelId()?.to_string();
        if !app.to_lowercase().contains("waveline") {
            continue;
        }
        let words = session.TryGetMediaPropertiesAsync()?.join()?;
        let (state, line) = (session.GetPlaybackInfo()?.PlaybackStatus()?, session.GetTimelineProperties()?);
        let place = [line.Position()?, line.EndTime()?].map(|time| time.Duration as f64 / 1e7);
        println!(
            "{app}: {} by {}, state {}, {:.1} of {:.1} s, cover {}",
            words.Title()?,
            words.Artist()?,
            state.0,
            place[0],
            place[1],
            words.Thumbnail().is_ok()
        );
        for what in std::env::args().skip(1) {
            let done = match what.as_str() {
                "play" => session.TryPlayAsync(),
                "pause" => session.TryPauseAsync(),
                "next" => session.TrySkipNextAsync(),
                "previous" => session.TrySkipPreviousAsync(),
                seconds => session.TryChangePlaybackPositionAsync((seconds.parse::<f64>().unwrap_or(0.0) * 1e7) as i64),
            }?;
            println!("{what}: {}", done.join()?);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
