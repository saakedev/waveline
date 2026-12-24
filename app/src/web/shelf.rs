//! Keeps the songs somebody added in this browser, so that they are there again next time. Nothing leaves the computer.

use super::js;
use js_sys::Promise;
use std::cell::RefCell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{File, IdbDatabase, IdbObjectStore, IdbRequest, IdbTransactionMode};

const NAME: &str = "waveline-songs";
const SONGS: &str = "songs";

/// What a request comes to.
async fn answer(request: &IdbRequest) -> Result<JsValue, JsValue> {
    let promise = Promise::new(&mut |done, failed| {
        let asked = request.clone();
        let good = Closure::once_into_js(move || {
            let _ = done.call1(&JsValue::NULL, &asked.result().unwrap_or(JsValue::UNDEFINED));
        });
        request.set_onsuccess(Some(good.unchecked_ref()));
        request.set_onerror(Some(&failed));
    });
    JsFuture::from(promise).await
}

thread_local! {
    static OPEN: RefCell<Option<IdbDatabase>> = const { RefCell::new(None) };
}

async fn shelf(mode: IdbTransactionMode) -> Result<IdbObjectStore, JsValue> {
    let known = OPEN.with_borrow(Clone::clone);
    let open = match known {
        Some(open) => open,
        None => {
            // A private window may throw at any of these.
            let request = js::window().indexed_db()?.ok_or(JsValue::NULL)?.open_with_u32(NAME, 1)?;
            let asked = request.clone();
            let first = Closure::once_into_js(move || {
                if let Ok(made) = asked.result() {
                    let _ = made.unchecked_into::<IdbDatabase>().create_object_store(SONGS);
                }
            });
            request.set_onupgradeneeded(Some(first.unchecked_ref()));
            let open: IdbDatabase = answer(&request).await?.unchecked_into();
            OPEN.set(Some(open.clone()));
            open
        }
    };
    open.transaction_with_str_and_mode(SONGS, mode)?.object_store(SONGS)
}

/// Whether it could be kept.
pub async fn put(path: &str, file: &File) -> bool {
    let kept = async { answer(&shelf(IdbTransactionMode::Readwrite).await?.put_with_key(file, &path.into())?).await };
    kept.await.is_ok()
}

pub async fn get(path: &str) -> Option<File> {
    let found = async { answer(&shelf(IdbTransactionMode::Readonly).await?.get(&path.into())?).await };
    found.await.ok()?.dyn_into().ok()
}

/// Lets go of every song that is no longer wanted.
pub async fn tidy(keep: impl Fn(&str) -> bool) -> Result<(), JsValue> {
    let all: js_sys::Array = answer(&shelf(IdbTransactionMode::Readonly).await?.get_all_keys()?).await?.unchecked_into();
    let gone: Vec<JsValue> = all.iter().filter(|path| path.as_string().is_some_and(|path| !keep(&path))).collect();
    if gone.is_empty() {
        return Ok(());
    }
    let shelf = shelf(IdbTransactionMode::Readwrite).await?;
    for path in gone {
        shelf.delete(&path)?;
    }
    Ok(())
}
