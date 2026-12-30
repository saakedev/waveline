//! Brings the window to the front on Wayland. No window may do that by itself there: whoever was pressed, a file manager
//! or the menu, hands over a word that says so, and the desktop lets the window with that word come up.

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
use wayland_client::{backend::Backend, delegate_noop, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::window::{UserAttentionType, Window};

struct Nobody;

impl Dispatch<WlRegistry, GlobalListContents> for Nobody {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(Nobody: ignore XdgActivationV1);

/// With no word, or one the desktop doesn't take, its button in the taskbar asks to be pressed.
pub fn bring(window: &Window, word: &str) {
    if !matches!(window.window_handle().map(|window| window.as_raw()), Ok(RawWindowHandle::Wayland(_))) {
        return;
    }
    if word.is_empty() || !activate(window, word) {
        window.request_user_attention(Some(UserAttentionType::Informational));
    }
}

fn activate(window: &Window, word: &str) -> bool {
    let (Ok(display), Ok(surface)) = (window.display_handle(), window.window_handle()) else { return false };
    let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) = (display.as_raw(), surface.as_raw()) else { return false };
    // SAFETY: the window and with it the connection outlive this call. It waits for answers in a queue of its own, so
    // none that winit waits for gets lost.
    let line = Connection::from_backend(unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) });
    let Ok((all, queue)) = registry_queue_init::<Nobody>(&line) else { return false };
    let Ok(front) = all.bind::<XdgActivationV1, _, _>(&queue.handle(), 1..=1, ()) else { return false };
    // SAFETY: the surface belongs to the window, which is still there.
    let surface = unsafe { wayland_client::backend::ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()) };
    let Ok(surface) = surface.and_then(|id| WlSurface::from_id(&line, id)) else { return false };
    front.activate(word.to_string(), &surface);
    front.destroy();
    line.flush().is_ok()
}
