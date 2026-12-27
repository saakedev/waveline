//! The planet alone, without Waveline around it, for a page that tells something about it. The page says how large it is,
//! where it belongs, what was pressed and how far somebody has read; everything else is the stage as it always is.

use stage::camera::{self, Camera};
use stage::song::{greeting, Lesson, Touch};
use stage::Engine;
use std::cell::RefCell;
use std::rc::Rc;
use studio::pace::Pace;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext, WebGlContextAttributes};

/// What the page asks for, and what the stage reads before every picture.
#[derive(Default)]
struct Asked {
    view: [f64; 3],
    at_once: bool,
    build: Option<f64>,
    touch: Touch,
    lesson: Lesson,
}

#[wasm_bindgen]
pub struct Planet {
    canvas: HtmlCanvasElement,
    engine: Engine,
    asked: Rc<RefCell<Asked>>,
    pace: Pace,
    last: Option<f64>,
}

#[wasm_bindgen]
impl Planet {
    /// `calm` for whoever asked for less motion: everything still moves, and the picture itself is never pushed about.
    /// Where there is no graphics card this fails, and the page keeps its picture.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, light: &str, trail: &str, calm: bool) -> Result<Planet, JsValue> {
        let wish = WebGlContextAttributes::new();
        wish.set_alpha(false);
        wish.set_antialias(false);
        wish.set_depth(false);
        wish.set_stencil(false);
        wish.set_fail_if_major_performance_caveat(true);
        js_sys::Reflect::set(&wish, &"powerPreference".into(), &"high-performance".into())?;
        let hand = canvas.get_context_with_context_options("webgl2", &wish)?.ok_or("no graphics card for this page")?;
        let gl: WebGl2RenderingContext = hand.unchecked_into();
        gl.get_extension("EXT_color_buffer_float")?.ok_or("no pictures brighter than white")?;
        let asked = Rc::new(RefCell::new(Asked { at_once: true, ..Asked::default() }));
        let (reads, mut greets, mut flight) = (asked.clone(), greeting(), Camera::default());
        let read = move |frame: &mut stage::Frame, now: f64| {
            let asked = &mut *reads.borrow_mut();
            frame.view = flight.fly(asked.view, now, asked.at_once);
            let heard = greets(frame, now);
            frame.ahead = f64::INFINITY;
            asked.lesson.lay(frame, now, asked.build);
            asked.touch.lay(frame, now);
            heard
        };
        // The stage only asks for chance when somebody comes to visit, and here nobody does.
        let mut engine = Engine::new(glow::Context::from_webgl2_context(gl), read, Box::new(|| 0.5));
        engine.set_light(light);
        engine.set_trail(trail);
        engine.set_instant(calm);
        engine.set_intensity(if calm { 0.35 } else { 0.5 });
        engine.set_scene("planet");
        Ok(Self { canvas, engine, asked, pace: Pace::default(), last: None })
    }

    /// Where it belongs in the window, in parts of it: its middle from the left and from the top, and how high it is.
    pub fn hang(&self, x: f64, y: f64, size: f64, wide: f64, high: f64, at_once: bool) {
        let mut asked = self.asked.borrow_mut();
        asked.view = camera::fill([x * 2.0 - 1.0, 1.0 - y * 2.0], size, wide, high);
        asked.at_once = at_once;
    }

    /// How far a build-up is, 0 to 1. Less than nothing: there is none.
    pub fn build(&self, climb: f64) {
        self.asked.borrow_mut().build = (climb >= 0.0).then_some(climb.min(1.0));
    }

    /// Whether it has let go.
    pub fn fell(&self) -> bool {
        self.asked.borrow().lesson.fell()
    }

    /// A kick, a hat or a bass note, in this order.
    pub fn strike(&self, what: usize) {
        self.asked.borrow_mut().lesson.strike(what);
    }

    /// Holds up the circle where a pitch lives, from the lowest at 0 to the highest at 1. Less than nothing lets it go.
    pub fn point(&self, pitch: f64) {
        self.asked.borrow_mut().touch.point((pitch >= 0.0).then_some(pitch));
    }

    /// Strikes that circle.
    pub fn ring(&self, pitch: f64) {
        self.asked.borrow_mut().touch.strike(pitch);
    }

    /// One picture for a window of so many dots. `now` in milliseconds; time stands still while nothing is asked for.
    pub fn draw(&mut self, now: f64, wide: f64, high: f64) {
        let took = now - self.last.replace(now).unwrap_or(now);
        self.pace.push(now, took);
        let [w, h] = self.pace.size([wide, high]);
        if (self.canvas.width(), self.canvas.height()) != (w as u32, h as u32) {
            self.canvas.set_width(w as u32);
            self.canvas.set_height(h as u32);
            self.engine.set_size(w, h);
        }
        self.engine.step(now, (took / 1000.0).clamp(0.0, 0.1));
    }
}
