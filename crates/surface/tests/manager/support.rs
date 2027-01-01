//! Luminus without a screen, and a program with windows that somebody could have.

use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

use plumora_surface::Client;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::shell::client::xdg_surface::{self, XdgSurface};
use wayland_protocols::xdg::shell::client::xdg_toplevel::{self, XdgToplevel};
use wayland_protocols::xdg::shell::client::xdg_wm_base::{self, XdgWmBase};

const MANAGER: &str = "/opt/luminus/usr/lib/plumora/luminus-plain";

pub struct Manager {
    folder: PathBuf,
    child: Child,
    socket: PathBuf,
}

impl Manager {
    /// `settings` are lines as in its own file.
    pub fn start(settings: &str) -> Self {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("plumora-surface-{}-{number}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let config = folder.join("luminus.conf");
        fs::write(&config, settings).unwrap();
        let mut command = Command::new(MANAGER);
        command.args(["--ready", "1", "--trust-all", "--config"]).arg(&config).env_clear();
        command.env("XDG_RUNTIME_DIR", &folder).env("HOME", &folder).env("PATH", "/usr/bin:/bin");
        command.env("WLR_BACKENDS", "headless").env("WLR_RENDERER", "pixman").env("WLR_LIBINPUT_NO_DEVICES", "1");
        command.stdout(Stdio::piped()).stderr(fs::File::create(folder.join("log")).unwrap());
        let mut child = command.spawn().unwrap_or_else(|error| panic!("{MANAGER}: {error}"));
        let mut name = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut name).unwrap();
        let socket = folder.join(name.trim_end());
        Self { folder, child, socket }
    }

    pub fn connect(&self) -> Client {
        Client::over(UnixStream::connect(&self.socket).unwrap()).unwrap()
    }

    /// A program with one window. It goes when the program ends.
    pub fn open(&self, title: &str, program: &str) -> Program {
        Program::open(UnixStream::connect(&self.socket).unwrap(), title, program)
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if thread::panicking() {
            eprintln!("{}", fs::read_to_string(self.folder.join("log")).unwrap_or_default());
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Hears what is told until something is so.
pub fn until(client: &mut Client, mut is: impl FnMut(&Client) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !is(client) {
        assert!(Instant::now() < end, "it takes too long: {:#?} {:#?}", client.windows(), client.spaces());
        client.wait(Some(Instant::now() + Duration::from_millis(100)), &[]).unwrap();
    }
}

pub struct Program {
    connection: Connection,
    window: XdgToplevel,
    pub heard: Receiver<Heard>,
}

/// What somebody does with the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    /// It has the keyboard.
    Uses,
    /// The number of the key, and whether it is down.
    Key(u32, bool),
    /// What is held.
    Holds(u32),
    At(f64, f64),
    Button(u32, bool),
    Scrolls(f64),
}

impl Program {
    fn open(socket: UnixStream, title: &str, program: &str) -> Self {
        let connection = Connection::from_socket(socket).unwrap();
        let (list, mut queue) = registry_queue_init::<Inside>(&connection).unwrap();
        let handle = queue.handle();
        let compositor: WlCompositor = list.bind(&handle, 4..=6, ()).unwrap();
        let shm: WlShm = list.bind(&handle, 1..=1, ()).unwrap();
        let shell: XdgWmBase = list.bind(&handle, 1..=5, ()).unwrap();
        let _seat: WlSeat = list.bind(&handle, 5..=5, ()).unwrap();
        let memory = rustix::fs::memfd_create("window", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        let mut file = fs::File::from(memory);
        file.write_all(&[255; 200 * 100 * 4]).unwrap();
        let pool = shm.create_pool(file.as_fd(), 200 * 100 * 4, &handle, ());
        let buffer = pool.create_buffer(0, 200, 100, 200 * 4, Format::Xrgb8888, &handle, ());
        let surface = compositor.create_surface(&handle, ());
        let role = shell.get_xdg_surface(&surface, &handle, ());
        let window = role.get_toplevel(&handle, ());
        window.set_title(title.into());
        window.set_app_id(program.into());
        surface.commit();
        let (says, heard) = channel();
        let mut inside = Inside { surface, role, buffer, says, hands: (false, false) };
        connection.flush().unwrap();
        thread::spawn(move || while queue.blocking_dispatch(&mut inside).is_ok() {});
        Self { connection, window, heard }
    }

    /// Its window goes as if the program had ended.
    pub fn end(self) {
        let socket = self.connection.as_fd().try_clone_to_owned().map(UnixStream::from).unwrap();
        socket.shutdown(Shutdown::Both).unwrap();
    }

    pub fn rename(&self, title: &str) {
        self.window.set_title(title.into());
        self.connection.flush().unwrap();
    }
}

struct Inside {
    surface: WlSurface,
    role: XdgSurface,
    buffer: WlBuffer,
    says: Sender<Heard>,
    /// Whether it hears a pointer and a keyboard.
    hands: (bool, bool),
}

impl Inside {
    fn say(&self, heard: Heard) {
        // A test may not want to hear it.
        let _ = self.says.send(heard);
    }
}

impl Dispatch<WlSeat, ()> for Inside {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event else { return };
        if has.contains(wl_seat::Capability::Pointer) && !std::mem::replace(&mut state.hands.0, true) {
            seat.get_pointer(handle, ());
        }
        if has.contains(wl_seat::Capability::Keyboard) && !std::mem::replace(&mut state.hands.1, true) {
            seat.get_keyboard(handle, ());
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Inside {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { .. } => state.say(Heard::Uses),
            wl_keyboard::Event::Key { key, state: WEnum::Value(is), .. } => {
                state.say(Heard::Key(key, is == wl_keyboard::KeyState::Pressed));
            }
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => state.say(Heard::Holds(mods_depressed)),
            _ => {}
        }
    }
}

impl Dispatch<WlPointer, ()> for Inside {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { surface_x: x, surface_y: y, .. }
            | wl_pointer::Event::Motion { surface_x: x, surface_y: y, .. } => state.say(Heard::At(x, y)),
            wl_pointer::Event::Button { button, state: WEnum::Value(is), .. } => {
                state.say(Heard::Button(button, is == wl_pointer::ButtonState::Pressed));
            }
            wl_pointer::Event::Axis { value, .. } => state.say(Heard::Scrolls(value)),
            _ => {}
        }
    }
}

impl Dispatch<XdgSurface, ()> for Inside {
    fn event(
        state: &mut Self,
        role: &XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            role.ack_configure(serial);
            state.surface.attach(Some(&state.buffer), 0, 0);
            state.surface.commit();
        }
    }
}

impl Dispatch<XdgWmBase, ()> for Inside {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<XdgToplevel, ()> for Inside {
    fn event(
        state: &mut Self,
        window: &XdgToplevel,
        event: xdg_toplevel::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            window.destroy();
            state.role.destroy();
            state.surface.destroy();
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Inside {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Inside: WlCompositor);
delegate_noop!(Inside: ignore WlShm);
delegate_noop!(Inside: WlShmPool);
delegate_noop!(Inside: ignore WlBuffer);
delegate_noop!(Inside: ignore WlSurface);
