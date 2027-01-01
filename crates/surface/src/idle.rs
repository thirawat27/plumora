//! Whether somebody uses the computer. A program that shows a film says that somebody does. It needs a connection of its
//! own.

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{self, ExtIdleNotificationV1};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

use crate::error::Error;
use crate::waiting::wait;

pub struct Idle {
    connection: Connection,
    queue: EventQueue<Heard>,
    /// It ends with this.
    notification: ExtIdleNotificationV1,
    heard: Heard,
}

#[derive(Default)]
struct Heard {
    events: Vec<bool>,
}

impl Idle {
    /// Nobody is there when nobody has touched anything for so long.
    pub fn new(after: Duration) -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (list, queue) = registry_queue_init::<Heard>(&connection)?;
        let handle = queue.handle();
        let unable = |error: wayland_client::globals::BindError| Error::Unable(error.to_string());
        let seat: WlSeat = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let notifier: ExtIdleNotifierV1 = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let after = u32::try_from(after.as_millis()).unwrap_or(u32::MAX);
        let notification = notifier.get_idle_notification(after, &seat, &handle, ());
        connection.flush()?;
        Ok(Self { connection, queue, notification, heard: Heard::default() })
    }

    /// Waits until then, or until the file has something to read. Says each time whether somebody went away or came.
    pub fn wait(&mut self, until: Option<Instant>, file: BorrowedFd<'_>) -> Result<Vec<bool>, Error> {
        wait(&self.connection, &mut self.queue, &mut self.heard, |heard| &mut heard.events, until, &[file])
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.notification.destroy();
        let _ = self.connection.flush();
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for Heard {
    fn event(
        heard: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => heard.events.push(true),
            ext_idle_notification_v1::Event::Resumed => heard.events.push(false),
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

delegate_noop!(Heard: ExtIdleNotifierV1);
delegate_noop!(Heard: ignore WlSeat);
