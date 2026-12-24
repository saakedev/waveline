//! The browser's own window in which somebody picks songs or a folder.

use super::crew::Place;
use super::js;
use std::sync::mpsc::Sender;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{DataTransfer, Event, File, FileList, HtmlInputElement};

/// Has to run inside a tap or a key press, or the browser won't open anything.
pub fn choose(folder: bool, to: &Sender<Vec<Place>>) {
    let Ok(input) = js::document().create_element("input").map(|input| input.unchecked_into::<HtmlInputElement>()) else { return };
    input.set_type("file");
    input.set_multiple(true);
    if folder {
        let _ = input.set_attribute("webkitdirectory", "");
    } else {
        let endings: Vec<String> = studio::reel::ENDINGS.iter().map(|ending| format!(".{ending}")).collect();
        input.set_accept(&format!("audio/*,{}", endings.join(",")));
    }
    let (to, given) = (to.clone(), input.clone());
    js::on(&input, "change", move |_: Event| {
        let _ = to.send(given.files().map(|files| all(&files)).unwrap_or_default());
    });
    input.click();
}

/// What was let go over the page. Folders open one after another, so the songs in them come a little later.
pub fn dropped(data: &DataTransfer, give: impl FnOnce(Vec<Place>) + 'static) {
    let items = data.items();
    // Has to be asked before anything waits, or the browser forgets what was dropped.
    let entries: Vec<JsValue> =
        (0..items.length()).filter_map(|i| items.get(i)).filter_map(|item| item.webkit_get_as_entry().ok().flatten()).map(JsValue::from).collect();
    let files = data.files().map(|files| all(&files)).unwrap_or_default();
    if !entries.iter().any(|entry| js::has(entry, "isDirectory")) {
        return give(files);
    }
    spawn_local(async move {
        let (mut left, mut found) = (entries, vec![]);
        while let Some(entry) = left.pop() {
            if js::has(&entry, "isDirectory") {
                left.extend(inside(&entry).await);
            } else if let Ok(file) = call(&entry, "file").await {
                let place = js::text(&js::get(&entry, "fullPath"));
                found.push(Place::within(file.unchecked_into(), place.trim_start_matches('/')));
            }
        }
        give(found);
    });
}

/// Calls something the old way, with one function for what comes of it and one for what went wrong.
async fn call(on: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    let run: js_sys::Function = js::get(on, name).dyn_into()?;
    let promise = js_sys::Promise::new(&mut |done, failed| {
        let _ = run.call2(on, &done, &failed);
    });
    JsFuture::from(promise).await
}

/// A folder is handed out a hundred things at a time.
async fn inside(folder: &JsValue) -> Vec<JsValue> {
    let mut all = vec![];
    let Some(reader) = js::get(folder, "createReader").dyn_into::<js_sys::Function>().ok().and_then(|make| make.call0(folder).ok()) else { return all };
    while let Ok(some) = call(&reader, "readEntries").await {
        let some: js_sys::Array = some.unchecked_into();
        if some.length() == 0 {
            break;
        }
        all.extend(some.iter());
    }
    all
}

/// A song the page brings along, which is not there in every copy of it. Says whether it came.
pub async fn bring(place: &str, to: Sender<Vec<Place>>) -> Result<(), JsValue> {
    let bytes = super::pictures::fetch(place).await?;
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes.as_slice()));
    let name = place.rsplit('/').next().unwrap_or(place);
    to.send(vec![Place::new(File::new_with_u8_array_sequence(&parts, name)?)]).map_err(|_| JsValue::NULL)
}

pub fn all(files: &FileList) -> Vec<Place> {
    (0..files.length()).filter_map(|i| files.get(i)).map(Place::new).collect()
}
