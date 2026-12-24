//! Says what can be heard and how loud it is, for a few seconds, without making a sound:
//!   cargo run -p waveline --example hear -- [everything | mic | spotify.exe]
use waveline_app::native::ear::{Ear, Players};
use waveline_app::sound::{self, Source};

fn main() {
    let mut players = Players::default();
    players.look();
    std::thread::sleep(std::time::Duration::from_secs(1));
    for player in players.known() {
        println!("{:40} {:24} {}", player.name, player.program, if player.plays { "plays" } else { "quiet" });
    }
    let source = match std::env::args().nth(1).as_deref() {
        None | Some("everything") => Source::Everything,
        Some("mic") => Source::Microphone,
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
