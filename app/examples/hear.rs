//! Says what can be heard and how loud it is, for a few seconds, without making a sound:
//!   cargo run -p waveline --example hear -- [everything | mic | spotify.exe | part of the name of a device]
use waveline_app::native::ear::{Ear, Players};
use waveline_app::sound::{self, Source};

fn main() {
    let mut players = Players::default();
    players.look();
    std::thread::sleep(std::time::Duration::from_secs(1));
    for player in players.known() {
        println!("{:40} {:24} {}", player.name, player.program, if player.plays { "plays" } else { "quiet" });
    }
    for device in players.devices() {
        println!("{:40} {:?} {}", device.name, device.way, device.id);
    }
    let source = match std::env::args().nth(1).as_deref() {
        None | Some("everything") => Source::Everything,
        Some("mic") => Source::Microphone,
        Some(name) if !name.ends_with(".exe") => {
            let device = players.devices().into_iter().find(|device| device.name.contains(name));
            Source::Device(device.expect("no such device"))
        }
        Some(program) => Source::App(program.to_lowercase()),
    };
    println!("listening to {source:?}");
    let mut ear = Ear::new();
    ear.listen(source);
    let mut before = 0;
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let mut frame = stage::Frame { dt: 0.5, ..stage::Frame::default() };
        let tail = ear.share().lock().expect("the sound").clone();
        studio::hearing::Hearing::new(f64::from(sound::RATE)).read(&tail, &mut frame, 0.0);
        println!("{:?}, {} samples more, level {:.3}", ear.state(), tail.count - before, frame.level);
        before = tail.count;
    }
}
