//! Every key and what it does, in one list: pressing and the help both read it.

use crate::app::{App, Panel, Wish};
use crate::here::ear::{can, USUAL};
use crate::here::CAN;
use crate::playing::Press;
use crate::sound::Source;
use crate::{MAC, WEB};
use egui::{Key, Modifiers};
use stage::scenes::SCENES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Play,
    Next,
    Previous,
    Seek(i8),
    Loud(i8),
    Add,
    Computer,
    Spotify,
    Scene(i8),
    Pick(u8),
    Skin(i8),
    Dark,
    Hold,
    Clip,
    Before,
    Small,
    FullScreen,
    Look,
    Hear,
    Queue,
    Keys,
    Close,
    /// From anywhere, even without a window.
    Window,
}

pub struct Shortcut {
    pub group: &'static str,
    label: &'static str,
    /// How the help writes it.
    pub shown: &'static str,
    keys: &'static [(Key, bool)],
    what: Do,
}

impl Shortcut {
    pub fn label(&self) -> &'static str {
        if WEB && self.what == Do::Computer {
            "Listen to a tab"
        } else if MAC && self.what == Do::Computer {
            "Listen to this Mac"
        } else {
            self.label
        }
    }

    /// Whether there is such a thing where Waveline runs now.
    pub fn is_here(&self) -> bool {
        match self.what {
            Do::Spotify => !WEB,
            Do::Clip => CAN.clip,
            Do::Before => !WEB && CAN.clip && (CAN.stays || self.group != ANYWHERE),
            Do::Small => CAN.small,
            Do::Window => CAN.stays,
            // Only some browsers share the sound of a tab.
            Do::Computer => can(&USUAL),
            _ => true,
        }
    }
}

/// What is said over the shortcuts that work without the window. They come with the icon it leaves behind when closed.
const ANYWHERE: &str = "From any app";

const fn key(group: &'static str, label: &'static str, shown: &'static str, keys: &'static [(Key, bool)], what: Do) -> Shortcut {
    Shortcut { group, label, shown, keys, what }
}

pub static SHORTCUTS: [Shortcut; 27] = [
    key("Music", "Play or pause", "Space", &[(Key::Space, false), (Key::K, false)], Do::Play),
    key("Music", "Next song", "Shift →", &[(Key::ArrowRight, true), (Key::N, false)], Do::Next),
    key("Music", "Previous song", "Shift ←", &[(Key::ArrowLeft, true)], Do::Previous),
    key("Music", "Ten seconds on", "→", &[(Key::ArrowRight, false)], Do::Seek(10)),
    key("Music", "Ten seconds back", "←", &[(Key::ArrowLeft, false)], Do::Seek(-10)),
    key("Music", "Louder", "↑", &[(Key::ArrowUp, false)], Do::Loud(5)),
    key("Music", "Quieter", "↓", &[(Key::ArrowDown, false)], Do::Loud(-5)),
    key("Music", "Add songs", "A", &[(Key::A, false)], Do::Add),
    key("Music", "Listen to this computer", "T", &[(Key::T, false)], Do::Computer),
    key("Music", "Listen to only Spotify", "P", &[(Key::P, false)], Do::Spotify),
    key("Stage", "Next scene", "V", &[(Key::V, false), (Key::CloseBracket, false)], Do::Scene(1)),
    key("Stage", "Previous scene", "Shift V", &[(Key::V, true), (Key::OpenBracket, false)], Do::Scene(-1)),
    key("Stage", "Next skin", "S", &[(Key::S, false)], Do::Skin(1)),
    key("Stage", "Previous skin", "Shift S", &[(Key::S, true)], Do::Skin(-1)),
    key("Stage", "TV mode", "M", &[(Key::M, false)], Do::Dark),
    key("Stage", "Hold the picture still", "H", &[(Key::H, false)], Do::Hold),
    key("Stage", "Save a clip of 15 seconds", "R", &[(Key::R, false)], Do::Clip),
    key("Stage", "Save the last 30 seconds", "B", &[(Key::B, false)], Do::Before),
    key("Stage", "Small player", "W", &[(Key::W, false)], Do::Small),
    key("Stage", "Full screen", "F", &[(Key::F, false), (Key::F11, false)], Do::FullScreen),
    key("Open", "Queue", "Q", &[(Key::Q, false)], Do::Queue),
    key("Open", "Scenes and skins", "L", &[(Key::L, false)], Do::Look),
    key("Open", "What to listen to", "O", &[(Key::O, false)], Do::Hear),
    key("Open", "Shortcuts", "?", &[(Key::Questionmark, false), (Key::Questionmark, true), (Key::Slash, true)], Do::Keys),
    key("Open", "Close", "Esc", &[(Key::Escape, false)], Do::Close),
    key(ANYWHERE, "Open or hide Waveline", "Ctrl Alt W", &[], Do::Window),
    key(ANYWHERE, "Save the last 30 seconds", "Ctrl Alt B", &[], Do::Before),
];

const DIGITS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

/// What a key means now. In the dark it is a remote control: the arrows change the picture.
pub fn meaning(key: Key, held: Modifiers, dark: bool) -> Option<Do> {
    if held.ctrl || held.alt || held.mac_cmd {
        return None;
    }
    if dark {
        match key {
            Key::ArrowRight => return Some(Do::Scene(1)),
            Key::ArrowLeft => return Some(Do::Scene(-1)),
            Key::ArrowUp => return Some(Do::Skin(1)),
            Key::ArrowDown => return Some(Do::Skin(-1)),
            Key::Enter => return Some(Do::Play),
            Key::BrowserBack | Key::Backspace => return Some(Do::Close),
            _ => {}
        }
    }
    if let Some(at) = DIGITS.iter().position(|digit| *digit == key).filter(|_| !held.shift) {
        return Some(Do::Pick(at as u8));
    }
    SHORTCUTS.iter().filter(|shortcut| shortcut.is_here()).find(|shortcut| shortcut.keys.contains(&(key, held.shift))).map(|shortcut| shortcut.what)
}

impl App {
    pub fn run(&mut self, what: Do) {
        // With a question open, nothing moves behind it.
        if self.ask.is_some() {
            if what == Do::Close {
                self.ask = None;
            }
            return;
        }
        let song = self.on().and_then(|on| on.song);
        match what {
            Do::Play => match song {
                Some(song) if song.toggles => self.press(Press::Toggle),
                _ if self.is_on() => self.leave(),
                _ if can(&USUAL) => self.listen(USUAL),
                _ if self.songs.queue.current().is_some() => self.play_songs(),
                _ => self.choose(false),
            },
            Do::Next => self.press(Press::Next),
            Do::Previous => self.press(Press::Previous),
            Do::Seek(by) => {
                if let Some(song) = song.filter(|song| song.seeks) {
                    self.press(Press::Seek((song.position() + f64::from(by)).max(0.0)));
                }
            }
            Do::Loud(by) => {
                if self.is_own() || self.ear.has_volume() {
                    self.loud(self.show.settings.volume + f64::from(by) / 100.0);
                }
            }
            Do::Add => self.choose(false),
            Do::Computer => self.listen(USUAL),
            Do::Spotify => self.listen(Source::App(crate::app::SPOTIFY.into())),
            Do::Scene(by) => {
                if self.show.dark && by == 1 {
                    self.show.next_scene();
                } else {
                    self.show.step_scene(isize::from(by));
                }
                self.name_it(self.show.scene().name);
            }
            Do::Pick(at) => {
                if let Some(scene) = SCENES.get(usize::from(at)) {
                    self.show.set_scene(scene.id);
                }
            }
            Do::Skin(by) => {
                self.show.step_skin(isize::from(by));
                self.name_it(self.show.skin().map_or("Custom", |skin| skin.name));
            }
            Do::Dark => {
                if self.show.dark {
                    self.go_light()
                } else {
                    self.go_dark(None)
                }
            }
            Do::Hold => {
                self.show.settings.held = !self.show.settings.held;
                // Whoever hit it by accident would look for the fault somewhere else.
                if self.show.settings.held {
                    self.say("The picture is frozen. Press H to let it move.");
                }
            }
            Do::Clip => self.toggle_clip(),
            Do::Before => self.save_before(),
            Do::Small => self.wishes.push(Wish::Small),
            Do::Window => {}
            Do::FullScreen => self.wishes.push(Wish::ToggleFullScreen),
            Do::Look => self.open(Panel::Look),
            Do::Hear => self.open(Panel::Hear),
            Do::Queue => self.open(Panel::Queue),
            Do::Keys => self.open(Panel::Keys),
            Do::Close => {
                if self.show.dark {
                    self.go_light();
                } else if self.home.small {
                    self.wishes.push(Wish::Small);
                } else if self.panel != Panel::None {
                    self.panel = Panel::None;
                } else if WEB && self.is_own() {
                    // The browser takes Esc for itself while it fills the screen, so this one means the song.
                    self.wishes.push(Wish::Home);
                } else {
                    self.wishes.push(Wish::FullScreen(false));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_means_two_things() {
        let all: Vec<_> = SHORTCUTS.iter().flat_map(|shortcut| shortcut.keys).collect();
        assert!(all.iter().enumerate().all(|(i, key)| !all[..i].contains(key)));
    }

    #[test]
    fn arrows_are_a_remote_in_the_dark() {
        assert_eq!(meaning(Key::ArrowRight, Modifiers::NONE, false), Some(Do::Seek(10)));
        assert_eq!(meaning(Key::ArrowRight, Modifiers::NONE, true), Some(Do::Scene(1)));
        assert_eq!(meaning(Key::ArrowRight, Modifiers::SHIFT, false), Some(Do::Next));
        assert_eq!(meaning(Key::V, Modifiers::CTRL, false), None);
        assert_eq!(meaning(Key::Num3, Modifiers::NONE, false), Some(Do::Pick(2)));
    }
}
