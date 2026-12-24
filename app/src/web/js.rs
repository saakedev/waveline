//! Small words for talking to the browser.

use js_sys::{Array, Object, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, EventTarget, Window};

pub fn window() -> Window {
    web_sys::window().expect("a window")
}

pub fn document() -> Document {
    window().document().expect("a page")
}

pub fn get(from: &JsValue, name: &str) -> JsValue {
    Reflect::get(from, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// Whether something has a part of that name that isn't empty.
pub fn has(from: &JsValue, name: &str) -> bool {
    from.is_object() && !get(from, name).is_falsy()
}

pub fn set(to: &JsValue, name: &str, value: impl Into<JsValue>) {
    let _ = Reflect::set(to, &name.into(), &value.into());
}

pub fn object<const N: usize>(parts: [(&str, JsValue); N]) -> Object {
    let all = Object::new();
    for (name, value) in parts {
        set(&all, name, value);
    }
    all
}

pub fn list<const N: usize>(parts: [JsValue; N]) -> Array {
    parts.into_iter().collect()
}

/// Calls something for as long as the page is open.
pub fn on<E: JsCast + 'static>(target: &EventTarget, name: &str, mut run: impl FnMut(E) + 'static) {
    let run = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| run(event.unchecked_into()));
    let _ = target.add_event_listener_with_callback(name, run.as_ref().unchecked_ref());
    run.forget();
}

/// The same for what may stop the browser from doing what it usually does.
pub fn on_active<E: JsCast + 'static>(target: &EventTarget, name: &str, mut run: impl FnMut(E) + 'static) {
    let run = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| run(event.unchecked_into()));
    let how = web_sys::AddEventListenerOptions::new();
    how.set_passive(false);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(name, run.as_ref().unchecked_ref(), &how);
    run.forget();
}

pub fn after(milliseconds: i32, run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), milliseconds);
}

/// What an error calls itself, such as `NotAllowedError`.
pub fn name_of(error: &JsValue) -> String {
    get(error, "name").as_string().unwrap_or_default()
}

pub fn numbers(from: &JsValue) -> Vec<f32> {
    from.unchecked_ref::<js_sys::Float32Array>().to_vec()
}

pub fn text(from: &JsValue) -> String {
    from.as_string().unwrap_or_default()
}

pub fn number(from: &JsValue) -> f64 {
    from.as_f64().unwrap_or(0.0)
}

/// Says where it went wrong, both to whoever looks after the page and to whoever sits in front of it.
pub fn own_up() {
    std::panic::set_hook(Box::new(|what| {
        web_sys::console::error_1(&what.to_string().into());
        // Beside the page there is nobody to tell.
        let Some(page) = web_sys::window().and_then(|window| window.document()) else { return };
        if let Some(broken) = page.get_element_by_id("broken") {
            let _ = broken.remove_attribute("hidden");
        }
    }));
}
