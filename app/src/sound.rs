//! What can be listened to, and how that goes.

/// Sounds are asked for at this many samples a second; Windows converts whatever the device runs at.
pub const RATE: u32 = 48_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Desktop default, following a player if possible.
    Everything,
    /// Explicitly keep the entire output mix.
    Mix,
    /// One tab of the browser. Only a page can be handed one.
    Tab,
    /// This very page, for what Spotify plays in it.
    Here,
    /// One app and everything it started, by the name of its program: `spotify.exe`.
    App(String),
    Microphone,
    /// One of the devices that are plugged in, chosen by hand.
    Device(Device),
}

impl Source {
    /// Whether it comes in from outside, so that nothing here knows which song it is.
    pub fn comes_in(&self) -> bool {
        match self {
            Self::Microphone => true,
            Self::Device(device) => device.way != Way::Out,
            _ => false,
        }
    }

    /// What is written down, to go on with it next time. Nothing for whatever may only begin when somebody asks for it:
    /// a microphone never opens by itself.
    pub fn kept(&self) -> String {
        match self {
            Self::Everything => "everything".into(),
            Self::Mix => "mix".into(),
            Self::App(program) => program.clone(),
            Self::Device(Device { way: Way::Out, id, name }) => format!("out|{id}|{name}"),
            Self::Device(Device { way: Way::In, id, name }) => format!("in|{id}|{name}"),
            Self::Device(_) | Self::Tab | Self::Here | Self::Microphone => String::new(),
        }
    }

    pub fn from_kept(kept: &str) -> Option<Self> {
        // No name of a program holds such a line.
        let mut parts = kept.splitn(3, '|');
        let first = parts.next().filter(|first| !first.is_empty())?;
        match (parts.next(), parts.next()) {
            (Some(id), Some(name)) => {
                let way = [("out", Way::Out), ("in", Way::In)].into_iter().find(|(word, _)| *word == first)?.1;
                Some(Self::Device(Device { id: id.into(), name: name.into(), way }))
            }
            (None, _) if first == "mix" => Some(Self::Mix),
            (None, _) if first == "everything" => Some(Self::Everything),
            (None, _) => Some(Self::App(first.into())),
            _ => None,
        }
    }
}

/// Something that is plugged in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// What Windows knows it by. It can change with the socket it is plugged into; the name stays.
    pub id: String,
    /// What people read: `Line In (USB Audio)`.
    pub name: String,
    pub way: Way,
}

impl Device {
    /// `Line In`, and `USB Audio`.
    pub fn parts(&self) -> (&str, &str) {
        let parts = self.name.strip_suffix(')').and_then(|name| name.split_once(" ("));
        parts.filter(|(name, _)| !name.is_empty()).unwrap_or((&self.name, ""))
    }

    /// Whether it is this one, even when it moved to another socket.
    pub fn is(&self, other: &Self) -> bool {
        self.id == other.id || self.name == other.name && (self.way == Way::Out) == (other.way == Way::Out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Speakers and headphones: what plays there is heard.
    Out,
    /// A mixer, a turntable, a guitar.
    In,
    /// A microphone, which hears whoever is near.
    Room,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    /// Asked for just now. A Mac may be asking whether it is allowed.
    Asked,
    /// Asked for, and not there yet: the app is closed, or nothing is plugged in.
    Waiting,
    Hearing,
}

/// Why nothing is heard, where somebody has to be asked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Nobody has been told yet what is about to be asked.
    First,
    /// Somebody said no, or the browser did.
    Refused,
    /// It came without its sound.
    Silent,
    /// There is no microphone.
    Missing,
    /// Another app has it.
    Taken,
    Failed,
    /// It was heard, and isn't any more.
    Ended,
}

/// An app that has a sound of its own open right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// What people call it: `Spotify`.
    pub name: String,
    /// What Windows calls it, in small letters: `spotify.exe`.
    pub program: String,
    pub plays: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(way: Way) -> Source {
        Source::Device(Device { id: "{0.0.1.00000000}.{1b2c}".into(), name: "Line In (USB | Audio (2))".into(), way })
    }

    #[test]
    fn what_was_heard_is_heard_again() {
        for source in [Source::Everything, Source::Mix, Source::App("spotify.exe".into()), device(Way::Out), device(Way::In)] {
            assert_eq!(Source::from_kept(&source.kept()), Some(source));
        }
        // As it was written down before there were devices.
        assert_eq!(Source::from_kept("everything"), Some(Source::Everything));
        assert_eq!(Source::from_kept("vlc.exe"), Some(Source::App("vlc.exe".into())));
        for nothing in ["", "in|", "in|a", "up|a|b", "|a|b"] {
            assert_eq!(Source::from_kept(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn a_microphone_never_opens_by_itself() {
        assert_eq!(device(Way::Room).kept(), "");
        assert_eq!(Source::Microphone.kept(), "");
        assert!(device(Way::Room).comes_in() && device(Way::In).comes_in() && !device(Way::Out).comes_in());
    }

    #[test]
    fn a_device_is_known_by_its_name() {
        let named = |id: &str, name: &str, way| Device { id: id.into(), name: name.into(), way };
        assert_eq!(named("", "Line In (USB Audio (2))", Way::In).parts(), ("Line In", "USB Audio (2)"));
        assert_eq!(named("", "Speakers", Way::Out).parts(), ("Speakers", ""));
        let here = named("a", "Mixer", Way::In);
        assert!(here.is(&named("b", "Mixer", Way::Room)) && here.is(&named("a", "Renamed", Way::In)));
        assert!(!here.is(&named("b", "Mixer", Way::Out)));
    }
}
