//! Which windows open, for whoever wants to know how long a program needs until it is there. It needs a connection of its
//! own.

use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    self as listed, ExtForeignToplevelHandleV1 as Listed,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::{
    self as list, ExtForeignToplevelListV1 as List,
};

use crate::error::Error;
use crate::waiting::wait;

pub struct Opened {
    connection: Connection,
    queue: EventQueue<Heard>,
    heard: Heard,
}

#[derive(Default)]
struct Heard {
    /// Those that have not told all of it yet.
    coming: Vec<(Listed, String)>,
    opened: Vec<String>,
}

impl Opened {
    /// Those that are open already are none of them.
    pub fn new() -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<Heard>(&connection)?;
        let handle = queue.handle();
        let bound: Result<List, _> = globals.bind(&handle, 1..=1, ());
        bound.map_err(|error| Error::Unable(error.to_string()))?;
        let mut heard = Heard::default();
        queue.roundtrip(&mut heard)?;
        queue.roundtrip(&mut heard)?;
        heard.opened.clear();
        Ok(Self { connection, queue, heard })
    }

    /// What the programs are called whose windows have opened. Nothing if none has by then.
    pub fn wait(&mut self, until: Instant) -> Result<Vec<String>, Error> {
        while Instant::now() < until {
            let opened =
                wait(&self.connection, &mut self.queue, &mut self.heard, |heard| &mut heard.opened, Some(until), &[])?;
            if !opened.is_empty() {
                return Ok(opened);
            }
            // A clock that is a little too fast.
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(Vec::new())
    }
}

impl Dispatch<List, ()> for Heard {
    fn event(heard: &mut Self, _: &List, event: list::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let list::Event::Toplevel { toplevel } = event {
            heard.coming.push((toplevel, String::new()));
        }
    }

    event_created_child!(Heard, List, [list::EVT_TOPLEVEL_OPCODE => (Listed, ())]);
}

impl Dispatch<Listed, ()> for Heard {
    fn event(heard: &mut Self, window: &Listed, event: listed::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        let place = heard.coming.iter().position(|(one, _)| one == window);
        match event {
            listed::Event::AppId { app_id } => {
                if let Some(place) = place {
                    heard.coming[place].1 = app_id;
                }
            }
            // Some say later what they are called.
            listed::Event::Done => {
                if let Some(place) = place.filter(|place| !heard.coming[*place].1.is_empty()) {
                    heard.opened.push(heard.coming.remove(place).1);
                }
            }
            listed::Event::Closed => {
                heard.coming.retain(|(one, _)| one != window);
                window.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Heard {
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
