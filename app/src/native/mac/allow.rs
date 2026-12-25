//! What Waveline says when a Mac does not let it listen, or press the buttons of the app that plays, and the way to the
//! place where that is changed.

use crate::app::{App, Note, Offer};
use crate::sound::Trouble;
use std::time::{Duration, Instant};

/// Where somebody says which apps may hear what the Mac plays.
const PLAYS: &str = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_AudioCapture";
/// The same for the microphone, and everything else that comes in.
const COMES_IN: &str = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Microphone";

/// And which apps may press the buttons of which other apps.
const PRESSES: &str = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Automation";

/// Says once why nothing is heard. Somebody who said no is not asked again and again: listening is over, and the way
/// to change their mind is one press away.
pub fn explain(app: &mut App) {
    if let Some(player) = super::super::desk::refused() {
        let text = format!("This Mac doesn’t let Waveline press the buttons of {player} yet. You can allow it in System Settings.");
        app.note = Some(Note { text, until: Instant::now() + Duration::from_secs(14), offer: Some(Offer::Allow(PRESSES)) });
    }
    let Some((source, why)) = app.trouble.take() else { return };
    let (text, offer) = match (why, source.comes_in()) {
        (Trouble::Refused, false) => ("This Mac doesn’t let Waveline listen yet. You can allow it in System Settings.", Some(Offer::Allow(PLAYS))),
        (Trouble::Refused, true) => {
            ("This Mac doesn’t let Waveline use the microphone yet. You can allow it in System Settings.", Some(Offer::Allow(COMES_IN)))
        }
        (Trouble::Failed, _) => ("Waveline can’t listen to that right now.", None),
        _ => return,
    };
    app.note = Some(Note { text: text.into(), until: Instant::now() + Duration::from_secs(14), offer });
}
