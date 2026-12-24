//! Makes one of the built-in songs and writes it down as a WAV file: `demo <id> <file> [rate]`. Plays nothing.

use std::io::Write;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(id), Some(file)) = (args.next(), args.next()) else {
        eprintln!("demo <id> <file> [rate]");
        return Ok(());
    };
    let rate: u32 = args.next().and_then(|rate| rate.parse().ok()).unwrap_or(48_000);
    let Some(demo) = studio::demo::find(&id) else {
        eprintln!("There is no song called {id}.");
        return Ok(());
    };
    let start = std::time::Instant::now();
    let mut making = studio::demo::Making::new(demo, f64::from(rate));
    let mut slowest = 0.0_f64;
    let mut sound: Vec<u8> = vec![];
    let first = start.elapsed();
    while !making.done() {
        let step = std::time::Instant::now();
        let [left, right] = making.step();
        slowest = slowest.max(step.elapsed().as_secs_f64());
        left.iter().zip(right).for_each(|(left, right)| sound.extend([left.to_le_bytes(), right.to_le_bytes()].concat()));
    }
    println!("{id}: ready to start after {first:?}, all of it after {:?}, slowest step {:.0} ms", start.elapsed(), slowest * 1000.0);
    let mut out = std::io::BufWriter::new(std::fs::File::create(file)?);
    let size = sound.len() as u32;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + size).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16_u32.to_le_bytes())?;
    out.write_all(&3_u16.to_le_bytes())?;
    out.write_all(&2_u16.to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?;
    out.write_all(&(rate * 8).to_le_bytes())?;
    out.write_all(&8_u16.to_le_bytes())?;
    out.write_all(&32_u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&size.to_le_bytes())?;
    out.write_all(&sound)
}
