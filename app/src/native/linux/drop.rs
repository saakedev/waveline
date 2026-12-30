//! Songs that are let go over the window on Wayland. winit only knows about them on X11, so this asks the desktop
//! itself, over the connection winit has open. It has its own queue on it, and never takes anything from winit's.

use std::io::{PipeReader, Read};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use wayland_client::backend::Backend;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::{event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use winit::window::Window;

/// How files are named by whoever they are dragged from.
const FILES: &str = "text/uri-list";
/// The longest list that is read, and how long it may take to arrive.
const MOST: usize = 4 << 20;
const PATIENCE: Duration = Duration::from_secs(5);

/// Has to go before the window does, which keeps the connection open.
pub struct Drops {
    all: State,
    queue: EventQueue<State>,
    connection: Connection,
}

struct State {
    /// The window, as the desktop calls it.
    surface: usize,
    manager: Option<WlDataDeviceManager>,
    seat: Option<(u32, WlSeat)>,
    device: Option<WlDataDevice>,
    over: Option<Over>,
    coming: Vec<Coming>,
}

/// What is held over one of our windows.
struct Over {
    offer: WlDataOffer,
    /// It is files, and over the window that takes them.
    ours: bool,
}

/// What was let go, while its names are still being read.
struct Coming {
    offer: WlDataOffer,
    places: Receiver<Option<Vec<PathBuf>>>,
}

/// What is known about something that is dragged or copied.
#[derive(Default)]
struct About {
    files: AtomicBool,
    /// Both sides agreed that it is copied.
    copies: AtomicBool,
}

impl Drops {
    /// Nothing on X11, where winit does all of this.
    pub fn new(window: &Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else { return None };
        let RawWindowHandle::Wayland(surface) = window.window_handle().ok()?.as_raw() else { return None };
        // SAFETY: the window keeps the connection open, and this goes before the window.
        let connection = Connection::from_backend(unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) });
        let queue = connection.new_event_queue();
        // What the desktop can do arrives in the next rounds. Nobody waits for it.
        connection.display().get_registry(&queue.handle(), ());
        let _ = connection.flush();
        let surface = surface.surface.as_ptr() as usize;
        Some(Self { all: State { surface, manager: None, seat: None, device: None, over: None, coming: vec![] }, queue, connection })
    }

    /// Files are held over the window.
    pub fn hovers(&self) -> bool {
        self.all.over.as_ref().is_some_and(|over| over.ours)
    }

    /// Once a round: what was let go, as soon as it is known. winit reads from the connection, and what is meant for
    /// this queue then waits in it.
    pub fn look(&mut self) -> Vec<PathBuf> {
        // When the connection is lost, winit says so.
        let _ = self.queue.dispatch_pending(&mut self.all);
        let mut all = vec![];
        self.all.coming.retain(|Coming { offer, places }| {
            let read = match places.try_recv() {
                Ok(read) => read,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => None,
            };
            // To say that it is done where nothing was agreed on is an error, and would end the whole connection.
            if read.is_some() && offer.version() >= 3 && offer.data::<About>().is_some_and(|about| about.copies.load(Ordering::Relaxed)) {
                offer.finish();
            }
            offer.destroy();
            all.extend(read.unwrap_or_default());
            false
        });
        let _ = self.connection.flush();
        all
    }
}

impl Drop for Drops {
    fn drop(&mut self) {
        self.all.leave();
        for coming in self.all.coming.drain(..) {
            coming.offer.destroy();
        }
        self.all.let_go();
        let _ = self.connection.flush();
    }
}

impl State {
    /// Asks to be told about what is dragged, once there is somebody to ask and a pointer to drag with.
    fn meet(&mut self, queue: &QueueHandle<Self>) {
        if let (None, Some(manager), Some((_, seat))) = (&self.device, &self.manager, &self.seat) {
            self.device = Some(manager.get_data_device(seat, queue, ()));
        }
    }

    fn let_go(&mut self) {
        if let Some(device) = self.device.take().filter(|device| device.version() >= 2) {
            device.release();
        }
    }

    fn leave(&mut self) {
        if let Some(over) = self.over.take() {
            over.offer.destroy();
        }
    }
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(all: &mut Self, registry: &WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, queue: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } => {
                if interface == WlSeat::interface().name && all.seat.is_none() {
                    all.seat = Some((name, registry.bind(name, 1, queue, ())));
                } else if interface == WlDataDeviceManager::interface().name && all.manager.is_none() {
                    all.manager = Some(registry.bind(name, version.min(3), queue, ()));
                }
                all.meet(queue);
            }
            wl_registry::Event::GlobalRemove { name } if all.seat.as_ref().is_some_and(|(seat, _)| *seat == name) => {
                all.leave();
                all.let_go();
                all.seat = None;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, _: &WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlDataDeviceManager, ()> for State {
    fn event(_: &mut Self, _: &WlDataDeviceManager, _: <WlDataDeviceManager as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlDataDevice, ()> for State {
    fn event(all: &mut Self, _: &WlDataDevice, event: wl_data_device::Event, _: &(), connection: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_data_device::Event::Enter { serial, surface, id: Some(offer), .. } => {
                all.leave();
                let here = surface.id().as_ptr() as usize == all.surface;
                let ours = here && offer.data::<About>().is_some_and(|about| about.files.load(Ordering::Relaxed));
                offer.accept(serial, ours.then(|| FILES.to_string()));
                if offer.version() >= 3 {
                    let what = if ours { DndAction::Copy } else { DndAction::None };
                    offer.set_actions(what, what);
                }
                all.over = Some(Over { offer, ours });
            }
            wl_data_device::Event::Leave => all.leave(),
            wl_data_device::Event::Drop => match all.over.take() {
                Some(Over { offer, ours: true }) => match read(&offer, connection) {
                    Some(places) => all.coming.push(Coming { offer, places }),
                    None => offer.destroy(),
                },
                Some(Over { offer, .. }) => offer.destroy(),
                None => {}
            },
            // What was copied somewhere is nobody's business here.
            wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
            _ => {}
        }
    }

    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, About::default()),
    ]);
}

impl Dispatch<WlDataOffer, About> for State {
    fn event(_: &mut Self, _: &WlDataOffer, event: wl_data_offer::Event, about: &About, _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wl_data_offer::Event::Offer { mime_type } if mime_type == FILES => about.files.store(true, Ordering::Relaxed),
            wl_data_offer::Event::Action { dnd_action } => about.copies.store(dnd_action == WEnum::Value(DndAction::Copy), Ordering::Relaxed),
            _ => {}
        }
    }
}

/// Asks for the names. Whoever they come from may take its time or never answer, so the picture doesn't wait for it.
fn read(offer: &WlDataOffer, connection: &Connection) -> Option<Receiver<Option<Vec<PathBuf>>>> {
    let (from, to) = std::io::pipe().ok()?;
    offer.receive(FILES.to_string(), to.as_fd());
    connection.flush().ok()?;
    // The end that is written to is only theirs from here on, or the list would never end.
    drop(to);
    let (tell, places) = channel();
    std::thread::Builder::new()
        .name("drop".into())
        .spawn(move || {
            let _ = tell.send(all_of(from, Instant::now() + PATIENCE).map(|list| files(&list)));
        })
        .ok()?;
    Some(places)
}

/// Everything there is to read, unless it is too much or takes too long.
fn all_of(mut from: PipeReader, until: Instant) -> Option<Vec<u8>> {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    let mut all = vec![];
    let mut some = [0; 16 << 10];
    loop {
        let left = until.checked_duration_since(Instant::now())?;
        match poll(&mut [PollFd::new(&from, PollFlags::IN)], Some(&Timespec::try_from(left).ok()?)) {
            Ok(0) => return None,
            Err(error) if error != rustix::io::Errno::INTR => return None,
            Err(_) => continue,
            Ok(_) => {}
        }
        match from.read(&mut some).ok()? {
            0 => return Some(all),
            count if all.len() + count > MOST => return None,
            count => all.extend_from_slice(&some[..count]),
        }
    }
}

/// The files in such a list: an address on each line, and remarks behind a `#`. Anything that isn't a file on this
/// computer is left out.
fn files(list: &[u8]) -> Vec<PathBuf> {
    list.split(|byte| matches!(byte, b'\r' | b'\n' | 0)).filter_map(file).collect()
}

fn file(line: &[u8]) -> Option<PathBuf> {
    let (scheme, rest) = line.trim_ascii().split_at_checked(5)?;
    if !scheme.eq_ignore_ascii_case(b"file:") {
        return None;
    }
    let path = match rest.strip_prefix(b"//") {
        Some(rest) => {
            let (host, path) = rest.split_at(rest.iter().position(|byte| *byte == b'/')?);
            (host.is_empty() || host.eq_ignore_ascii_case(b"localhost")).then_some(path)?
        }
        None => rest.starts_with(b"/").then_some(rest)?,
    };
    let path = plain(path);
    // No file is called that, and what comes after it would be lost.
    (!path.contains(&0)).then(|| std::ffi::OsString::from_vec(path).into())
}

/// `%20` is a space again. The names are bytes: they don't have to be proper letters.
fn plain(text: &[u8]) -> Vec<u8> {
    let digit = |at: usize| text.get(at).and_then(|byte| char::from(*byte).to_digit(16));
    let mut all = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        match (text[at], digit(at + 1), digit(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                all.push((high * 16 + low) as u8);
                at += 3;
            }
            (byte, ..) => {
                all.push(byte);
                at += 1;
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn names(list: &str) -> Vec<String> {
        files(list.as_bytes()).into_iter().map(|place| place.to_str().expect("letters").to_string()).collect()
    }

    #[test]
    fn a_list_of_files() {
        assert_eq!(names("file:///music/one.mp3\r\nfile:///music/two.flac\r\n"), ["/music/one.mp3", "/music/two.flac"]);
        assert_eq!(names("file:///one.mp3\nfile:///two.mp3"), ["/one.mp3", "/two.mp3"]);
        assert_eq!(names("# from a player\r\n\r\nfile:///one.mp3\r\n\0"), ["/one.mp3"]);
        assert_eq!(names(""), [""; 0]);
    }

    #[test]
    fn names_with_anything_in_them() {
        assert_eq!(names("file:///a%20b/Bj%C3%B6rk%20%E2%80%93%20J%c3%b3ga.mp3"), ["/a b/Björk – Jóga.mp3"]);
        assert_eq!(names("file:///Björk.mp3"), ["/Björk.mp3"]);
        assert_eq!(names("file:///100%25%23%3F.mp3"), ["/100%#?.mp3"]);
        // Not proper, but it is clear what is meant.
        assert_eq!(names("file:///100%.mp3\nfile:///5%2"), ["/100%.mp3", "/5%2"]);
        assert_eq!(names("file:///%2520.mp3"), ["/%20.mp3"]);
        assert_eq!(files(b"file:///%ff.mp3"), [PathBuf::from(std::ffi::OsString::from_vec(b"/\xff.mp3".to_vec()))]);
    }

    #[test]
    fn only_files_of_this_computer() {
        assert_eq!(names("file://localhost/one.mp3\r\nFILE:///two.mp3\r\nfile:/three.mp3"), ["/one.mp3", "/two.mp3", "/three.mp3"]);
        assert_eq!(names("https://example.com/one.mp3\r\nfile://elsewhere/two.mp3\r\nfile:three.mp3\r\nfile://\r\nsmb:///four\r\n/five.mp3"), [""; 0]);
        assert_eq!(names("file:///one%00.mp3"), [""; 0]);
    }

    #[test]
    fn a_list_that_arrives() {
        let soon = || Instant::now() + Duration::from_millis(200);
        let (from, mut to) = std::io::pipe().expect("a pipe");
        to.write_all(b"file:///one.mp3").expect("room");
        // It is still open, so there may be more.
        assert_eq!(all_of(from.try_clone().expect("another"), soon()), None);
        to.write_all(b"file:///two.mp3").expect("room");
        drop(to);
        assert_eq!(all_of(from, soon()).as_deref(), Some(b"file:///two.mp3".as_slice()));
        let (from, mut to) = std::io::pipe().expect("a pipe");
        let much = std::thread::spawn(move || to.write_all(&vec![b'a'; MOST + 1]));
        assert_eq!(all_of(from, Instant::now() + PATIENCE), None);
        let _ = much.join();
    }
}
