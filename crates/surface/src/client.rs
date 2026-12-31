//! The connection with the window manager, and waiting for what it tells.

use std::io;
use std::os::fd::BorrowedFd;
use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, EventQueue, Proxy};

use crate::error::Error;
use crate::globals::Globals;
use crate::layer::{Layer, LayerId, Layers, Look};
use crate::pointer::{Pointer, Shape};
use crate::screens::{Screen, Screens};
use crate::state::{Event, State};
use crate::target::Target;

#[derive(Debug)]
pub struct Client {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
}

impl Client {
    pub fn connect() -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (list, mut queue) = registry_queue_init::<State>(&connection)?;
        let handle = queue.handle();
        let mut state = State {
            globals: Globals::bind(&list, &handle)?,
            screens: Screens::default(),
            layers: Layers::default(),
            pointer: Pointer::default(),
            events: Vec::new(),
        };
        for global in list.contents().clone_list() {
            if global.interface == WlOutput::interface().name {
                state.screens.add(list.registry(), global.name, &handle);
            }
        }
        // Without one there is nothing to point with.
        let _seat: Option<WlSeat> = list.bind(&handle, 5..=9, ()).ok();
        // The names of the screens, and what the seat has.
        queue.roundtrip(&mut state)?;
        Ok(Self { connection, queue, state })
    }

    pub fn screens(&self) -> Vec<Screen> {
        self.state.screens.known().cloned().collect()
    }

    /// Whether what is behind a layer can be blurred.
    pub fn can_blur(&self) -> bool {
        self.state.globals.effects.is_some()
    }

    /// Its first [`Event::Resized`] says that it can be drawn.
    pub fn open(&mut self, layer: &Layer) -> LayerId {
        let State { globals, screens, layers, .. } = &mut self.state;
        // On a screen that has just gone the window manager closes it at once, and says so.
        let output = screens.output(layer.screen);
        layers.open(&self.connection, &self.queue.handle(), globals, output, layer)
    }

    pub fn close(&mut self, id: LayerId) {
        self.state.layers.remove(id);
    }

    pub fn target(&self, id: LayerId) -> Option<Target> {
        self.state.layers.target(id)
    }

    /// The size of a layer in points, and how many pixels belong to a point.
    pub fn size(&self, id: LayerId) -> Option<((u32, u32), f32)> {
        self.state.layers.size(id)
    }

    pub fn set_look(&mut self, id: LayerId, look: Look) {
        let State { globals, layers, .. } = &mut self.state;
        layers.set_look(id, look, &globals.compositor, &self.queue.handle());
    }

    /// Has to come before the picture is shown.
    pub fn ask_for_frame(&self, id: LayerId) {
        self.state.layers.ask_for_frame(id, &self.queue.handle());
    }

    /// Of the pointer, while it is on a layer of this program.
    pub fn set_shape(&mut self, shape: Shape) {
        self.state.pointer.set_shape(shape);
    }

    /// Waits until something happens, but not longer than `until`, and not when one of the files has something to
    /// read. Then there may be no events.
    pub fn wait(&mut self, until: Option<Instant>, files: &[BorrowedFd<'_>]) -> Result<Vec<Event>, Error> {
        loop {
            self.queue.dispatch_pending(&mut self.state)?;
            if !self.state.events.is_empty() {
                return Ok(std::mem::take(&mut self.state.events));
            }
            // A window manager that is busy takes the rest later.
            let is_sent = match self.connection.flush() {
                Ok(()) => true,
                Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => false,
                Err(error) => return Err(error.into()),
            };
            let Some(guard) = self.queue.prepare_read() else { continue };
            let wanted = if is_sent { PollFlags::IN } else { PollFlags::IN | PollFlags::OUT };
            let connection = guard.connection_fd();
            let mut all = vec![PollFd::from_borrowed_fd(connection, wanted)];
            all.extend(files.iter().map(|file| PollFd::from_borrowed_fd(*file, PollFlags::IN)));
            let left = until.map(|until| {
                let left = until.saturating_duration_since(Instant::now());
                Timespec { tv_sec: left.as_secs().cast_signed(), tv_nsec: left.subsec_nanos().into() }
            });
            let ready = match poll(&mut all, left.as_ref()) {
                Ok(ready) => ready,
                Err(rustix::io::Errno::INTR) => continue,
                Err(error) => return Err(io::Error::from(error).into()),
            };
            let is_told = !all[0].revents().difference(PollFlags::OUT).is_empty();
            let is_other = all[1..].iter().any(|file| !file.revents().is_empty());
            drop(all);
            if is_told {
                match guard.read() {
                    Ok(_) => {}
                    // Another thread, such as one of the graphics driver, was faster.
                    Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => {}
                    Err(error) => return Err(error.into()),
                }
            }
            if ready == 0 || is_other {
                self.queue.dispatch_pending(&mut self.state)?;
                return Ok(std::mem::take(&mut self.state.events));
            }
        }
    }
}
