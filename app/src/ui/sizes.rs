//! Every panel in every size of window, with nobody looking: is each button in the window, and beside the others?

use super::Face;
use crate::app::{App, Ask, Offer, Panel};
use crate::playing::Song;
use crate::sound::{Device, Source, Way};
use egui::accesskit::Role;
use egui::{pos2, vec2, Event, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, ViewportId};
use studio::queue::{Kind, Track};

const LONG: &str = "A Very Long Song Title That Goes On And On Past Every Edge Of The Window (Extended Midnight Version)";
/// The least window, narrow and low ones, the usual, and the least phone.
const SIZES: [Vec2; 7] =
    [vec2(380.0, 480.0), vec2(480.0, 480.0), vec2(640.0, 480.0), vec2(380.0, 900.0), vec2(900.0, 480.0), vec2(1100.0, 700.0), vec2(320.0, 640.0)];

struct Test {
    app: App,
    face: Face,
    context: egui::Context,
    screen: Rect,
    now: f64,
}

type Seen = Vec<(String, Rect)>;

impl Test {
    fn new(size: Vec2) -> Self {
        let app = App::new(crate::native::store::Store::temporary(), vec![]);
        let context = egui::Context::default();
        crate::theme::fonts(&context);
        context.enable_accesskit();
        Self { app, face: Face::new(), context, screen: Rect::from_min_size(Pos2::ZERO, size), now: 0.0 }
    }

    fn plays(size: Vec2) -> Self {
        let mut test = Self::new(size);
        let song = Song::made_up(&format!("{LONG}/An Artist With A Rather Long Name And Many Friends/214"));
        let device = |name: &str, way| Device { id: name.into(), name: name.into(), way };
        let devices = vec![device("Record player (USB Turntable)", Way::In), device("Speakers (A)", Way::Out), device("Headphones (B)", Way::Out)];
        test.app.pose(Source::Everything, song, vec![], devices);
        test
    }

    fn songs(mut self, many: u64) -> Self {
        self.app.turn_to_songs();
        let track = |id| Track {
            id: 0,
            kind: Kind::File(format!("/{id}.wav")),
            title: format!("{id} {LONG}"),
            artist: "Somebody".into(),
            album: String::new(),
            seconds: 61.0,
        };
        for id in self.app.songs.queue.tracks().iter().map(|track| track.id).collect::<Vec<_>>() {
            self.app.songs.queue.remove(id);
        }
        self.app.songs.queue.add((0..many).map(track).collect());
        self
    }

    fn step(&mut self, events: Vec<Event>) -> Seen {
        self.now += 0.05;
        let mut input = RawInput { screen_rect: Some(self.screen), time: Some(self.now), events, focused: true, ..RawInput::default() };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
        let mut output = self.context.run_ui(input, |ui| self.face.show(&mut self.app, ui));
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("it was asked for");
        let nodes = tree.nodes.iter().filter(|(_, node)| matches!(node.role(), Role::Button | Role::Slider));
        nodes
            .filter_map(|(_, node)| {
                let area = node.bounds()?;
                let area = Rect::from_min_max(pos2(area.x0 as f32, area.y0 as f32), pos2(area.x1 as f32, area.y1 as f32));
                Some((node.label().or(node.value()).unwrap_or_default().to_string(), area))
            })
            .collect()
    }

    /// Everything has arrived.
    fn rest(&mut self) -> Seen {
        (0..20).for_each(|_| drop(self.step(vec![])));
        self.step(vec![])
    }

    fn finger(&mut self, from: Pos2, by: Vec2) -> Seen {
        let touch = |phase, pos| Event::Touch { device_id: TouchDeviceId(0), id: TouchId(1), phase, pos, force: None };
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        self.step(vec![touch(TouchPhase::Start, from), Event::PointerMoved(from), button(from, true)]);
        for part in 1..=8 {
            self.step(vec![Event::PointerMoved(from + by * part as f32 / 8.0)]);
        }
        self.step(vec![touch(TouchPhase::End, from + by), button(from + by, false), Event::PointerGone]);
        self.rest()
    }
}

/// What stands out of the window, and what lies on something else.
fn wrong(seen: &Seen, within: Rect) -> Vec<String> {
    let mut all = vec![];
    for (i, (name, area)) in seen.iter().enumerate() {
        if !within.expand(0.5).contains_rect(*area) {
            all.push(format!("{name} stands out: {area:?}"));
        }
        for (other, place) in &seen[i + 1..] {
            let both = area.intersect(*place);
            if both.width() > 1.0 && both.height() > 1.0 {
                all.push(format!("{name} {area:?} lies on {other} {place:?}"));
            }
        }
    }
    all
}

/// What came with this: everything that was not there before.
fn new(seen: Seen, before: &Seen) -> Seen {
    seen.into_iter().filter(|(name, _)| !before.iter().any(|(old, _)| old == name)).collect()
}

#[test]
fn every_button_has_its_place() {
    let mut bad = vec![];
    for size in SIZES {
        let mut say = |what: String, seen: &Seen, within: Rect| bad.extend(wrong(seen, within).into_iter().map(|line| format!("{size:?} {what}: {line}")));
        let mut test = Test::new(size);
        say("start".into(), &test.rest(), test.screen);
        let mut test = Test::plays(size);
        let before = test.rest();
        say("song".into(), &before, test.screen);
        for panel in [Panel::Look, Panel::Mix, Panel::Hear, Panel::Queue, Panel::Settings, Panel::Keys] {
            let mut test = Test::plays(size);
            test.app.panel = panel;
            let mut seen = new(test.rest(), &before);
            // The list goes on under the foot of the panel and below the window, and is cut off there.
            seen.retain(|(name, _)| !name.starts_with("Auto-switch"));
            let place = super::panel::place(&test.app, test.screen).shrink2(vec2(8.0, 0.0));
            say(format!("panel {}", panel as u8), &seen, place.with_max_y(f32::INFINITY));
        }
        use super::panel::Setting;
        for which in [Setting::Listen, Setting::Scene, Setting::Skin, Setting::Colors, Setting::Trails, Setting::Texture, Setting::Auto, Setting::More] {
            let mut test = Test::plays(size);
            test.app.panel = Panel::Settings;
            test.face.setting = Some(which);
            let seen = new(test.rest(), &before);
            let place = super::panel::place(&test.app, test.screen).shrink2(vec2(8.0, 0.0));
            say(format!("settings {which:?}"), &seen, place.with_max_y(f32::INFINITY));
        }
        for ask in [Ask::Dark(None), Ask::Dark(Some(30)), Ask::Strobe, Ask::Wall] {
            let mut test = Test::plays(size);
            test.app.ask = Some(ask);
            let seen = new(test.rest(), &before);
            assert_eq!(seen.len(), 2);
            say("question".into(), &seen, test.screen);
        }
        let mut test = Test::plays(size);
        test.app.show.set_dark(true);
        say("TV".into(), &test.rest(), test.screen);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn an_external_player_has_no_local_queue_controls() {
    let mut test = Test::plays(vec2(1100.0, 850.0));
    test.app.panel = Panel::Queue;
    let buttons = test.rest();
    assert!(buttons.iter().any(|(name, _)| name == "Play your files"));
    assert!(!buttons.iter().any(|(name, _)| name == "Shuffle" || name == "Add songs"));
    assert!(buttons.iter().any(|(name, _)| name == "Open Spotify"));
}

#[test]
fn a_finger_moves_the_list_and_not_a_song() {
    let mut test = Test::plays(vec2(380.0, 700.0)).songs(30);
    test.finger(pos2(200.0, 20.0), Vec2::ZERO);
    test.app.panel = Panel::Queue;
    test.rest();
    let order: Vec<u64> = test.app.songs.queue.tracks().iter().map(|track| track.id).collect();
    let top = |seen: &Seen| seen.iter().find(|(name, _)| name.starts_with("Add songs")).map(|(_, area)| area.top());
    let before = top(&test.rest()).expect("the top of the list");
    let after = top(&test.finger(pos2(200.0, 600.0), vec2(0.0, -180.0)));
    assert!(after.is_none_or(|after| after < before - 100.0), "{before} {after:?}");
    assert_eq!(test.app.songs.queue.tracks().iter().map(|track| track.id).collect::<Vec<_>>(), order);
    // By its cover a song comes along.
    test.finger(pos2(45.0, 500.0), vec2(0.0, 120.0));
    assert_ne!(test.app.songs.queue.tracks().iter().map(|track| track.id).collect::<Vec<_>>(), order);
}

#[test]
fn a_song_let_go_outside_the_list_stays_there() {
    let mut test = Test::plays(vec2(1100.0, 700.0)).songs(40);
    test.app.panel = Panel::Queue;
    let order = |test: &Test| test.app.songs.queue.tracks().iter().map(|track| track.id).collect::<Vec<_>>();
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let row = test.rest().iter().find(|(name, _)| name.starts_with(&format!("1 {LONG}"))).expect("the second song").1;
    let (from, below) = (row.center(), pos2(row.center().x, 690.0));
    let moved = order(&test)[1];
    test.step(vec![Event::PointerMoved(from)]);
    test.step(vec![button(from, true)]);
    for part in 1..=4 {
        test.step(vec![Event::PointerMoved(from.lerp(below, part as f32 / 4.0))]);
    }
    // Held below the list it goes on to songs that were not in sight.
    (0..40).for_each(|_| drop(test.step(vec![])));
    let at = order(&test).iter().position(|id| *id == moved).expect("it is still there");
    assert!(at > 15, "it came to {at}");
    test.step(vec![button(below, false)]);
    let after = order(&test);
    test.step(vec![Event::PointerMoved(from)]);
    test.rest();
    assert_eq!(order(&test), after, "it still hangs on the pointer");
}

#[test]
fn an_undo_is_in_the_window() {
    for size in SIZES {
        let mut test = Test::plays(size).songs(3);
        test.app.panel = Panel::Queue;
        test.app.remove(test.app.songs.queue.tracks()[0].id);
        assert!(matches!(test.app.note.as_ref().and_then(|note| note.offer.as_ref()), Some(Offer::Undo)));
        let seen = test.rest();
        let undo = seen.iter().find(|(name, _)| name == "Undo").expect("a way back").1;
        let close = seen.iter().find(|(name, area)| name == "Close" && area.top() > 50.0).expect("a way out").1;
        assert!(test.screen.contains_rect(undo) && !undo.intersects(close), "{size:?} {undo:?} {close:?}");
    }
}
