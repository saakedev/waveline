//! What the planet sounds like when somebody plays it by hand.

use wasm_bindgen::JsValue;
use web_sys::{AudioContext, GainNode, OscillatorType};

/// Five notes that sound good together whatever is pressed, over four octaves.
const SCALE: [i32; 5] = [0, 3, 5, 7, 10];
pub const NOTES: usize = 20;
/// The lowest of them, an A.
const LOWEST: f64 = 110.0;
/// How loud one is. Several at once still leave room.
const LOUD: f64 = 0.16;

pub struct Notes {
    context: AudioContext,
    out: GainNode,
}

/// Which note a height on the planet is, from 0 at the bottom to 1 at the top.
pub fn note(height: f64) -> usize {
    ((height * NOTES as f64) as usize).min(NOTES - 1)
}

fn pitch(note: usize) -> f64 {
    let half_tones = SCALE[note % SCALE.len()] + 12 * (note / SCALE.len()) as i32;
    LOWEST * (f64::from(half_tones) / 12.0).exp2()
}

impl Notes {
    /// A browser only lets a page make a sound once somebody has pressed something, so this waits for that.
    pub fn new() -> Result<Self, JsValue> {
        let context = AudioContext::new()?;
        let (out, echo, back) = (context.create_gain()?, context.create_delay()?, context.create_gain()?);
        // Many at once are held together instead of cracking.
        let hold = context.create_dynamics_compressor()?;
        out.connect_with_audio_node(&hold)?;
        hold.connect_with_audio_node(&context.destination())?;
        // A room around it.
        echo.delay_time().set_value(0.27);
        back.gain().set_value(0.34);
        out.connect_with_audio_node(&echo)?;
        echo.connect_with_audio_node(&back)?;
        back.connect_with_audio_node(&echo)?;
        back.connect_with_audio_node(&hold)?;
        Ok(Self { context, out })
    }

    pub fn strike(&self, note: usize, volume: f64) -> Result<(), JsValue> {
        let _ = self.context.resume()?;
        let (now, height) = (self.context.current_time() + 0.005, pitch(note));
        // High ones are gone sooner, as on anything with strings.
        let long = 1.9 - 1.1 * note as f64 / NOTES as f64;
        for (times, part, kind) in [(1.0, 1.0, OscillatorType::Triangle), (2.0, 0.28, OscillatorType::Sine), (3.01, 0.09, OscillatorType::Sine)] {
            let (string, gain) = (self.context.create_oscillator()?, self.context.create_gain()?);
            string.set_type(kind);
            string.frequency().set_value((height * times) as f32);
            let loud = (LOUD * part * volume) as f32;
            gain.gain().set_value_at_time(0.0, now)?;
            gain.gain().linear_ramp_to_value_at_time(loud, now + 0.008)?;
            gain.gain().set_target_at_time(0.0, now + 0.008, long / 5.0 / f64::sqrt(times))?;
            string.connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(&self.out)?;
            string.start_with_when(now)?;
            string.stop_with_when(now + long)?;
        }
        Ok(())
    }

    pub fn close(self) {
        let _ = self.context.close();
    }
}
