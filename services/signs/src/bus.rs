//! The bus on which the programs of a session talk with each other.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};

use plumora_base::complain;
use plumora_bus::{BUS, ask};
use zbus::message::Header;
use zbus::{Connection, connection};

use crate::badges;
use crate::events::Event;
use crate::menu;
use crate::sign::NAMES;

/// Who gathers the signs. Programs look for it, and tell it of theirs.
pub const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const PLACE: &str = "/StatusNotifierWatcher";

/// The names of the signs that we know, for programs that ask for them.
pub type Listed = Arc<Mutex<Vec<String>>>;

struct Watcher {
    events: Sender<Event>,
    listed: Listed,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: &str, #[zbus(header)] header: Header<'_>) {
        let sender = header.sender().map(|sender| sender.to_string()).unwrap_or_default();
        // It only fails when the desktop ends.
        let _ = self.events.send(Event::Came(service.to_string(), sender));
    }

    /// The bar shows them, and nobody else has to.
    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

/// Goes to the bus, hears from now on what programs say of their signs, and lets them find us.
pub fn begin(address: Option<&str>, events: &Sender<Event>, listed: &Listed) -> zbus::Result<Connection> {
    let watcher = Watcher { events: events.clone(), listed: Arc::clone(listed) };
    let builder = address.map_or_else(connection::Builder::session, connection::Builder::address);
    let mut rules = NAMES.map(|name| format!("type='signal',interface='{name}'")).to_vec();
    rules.extend([
        // Somebody has gone.
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg2=''"),
        format!("type='signal',interface='{BUS}.Properties',member='PropertiesChanged',arg0='{}'", NAMES[0]),
        format!("type='signal',interface='{}'", menu::NAME),
        format!("type='signal',interface='{}',member='Update'", badges::NAME),
    ]);
    let event = |message: Option<_>| message.map_or(Event::Ended, Event::Heard);
    let connection = plumora_bus::begin(builder.serve_at(PLACE, watcher), &rules, events, event)?;
    // Some programs count only when there is a launcher, and some look for the host of the signs.
    let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
    for name in [badges::LAUNCHER, &host, WATCHER] {
        // If another program has it, ours comes next.
        if let Err(error) = ask(&connection, "RequestName", &(name, 0_u32)) {
            plumora_bus::end(connection);
            return Err(error);
        }
    }
    say(&connection, "StatusNotifierHostRegistered", None);
    Ok(connection)
}

/// Tells everybody something as the one who gathers the signs.
pub fn say(connection: &Connection, what: &str, about: Option<&str>) {
    let nobody = None::<&str>;
    let told = zbus::block_on(async {
        match about {
            Some(about) => connection.emit_signal(nobody, PLACE, WATCHER, what, &(about,)).await,
            None => connection.emit_signal(nobody, PLACE, WATCHER, what, &()).await,
        }
    });
    if let Err(error) = told {
        complain!("plumora-daemon: {what}: {error}");
    }
}
