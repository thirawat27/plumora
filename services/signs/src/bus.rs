//! The bus on which the programs of a session talk with each other.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use futures_util::StreamExt;
use zbus::message::{Header, Type};
use zbus::{Connection, Message, MessageStream, connection};

use crate::badges;
use crate::calls::BUS;
use crate::events::Event;
use crate::menu;
use crate::sign::NAMES;

/// Who gathers the signs. Programs look for it, and tell it of theirs.
pub const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const PLACE: &str = "/StatusNotifierWatcher";
/// A program that is busy gets so long for an answer.
const PATIENCE: Duration = Duration::from_secs(5);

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

/// Goes to the bus, hears from now on what programs say, and tells it as events. The last one is that the bus has ended.
pub fn begin(address: Option<&str>, events: &Sender<Event>, listed: &Listed) -> zbus::Result<Connection> {
    let watcher = Watcher { events: events.clone(), listed: Arc::clone(listed) };
    let builder = address.map_or_else(connection::Builder::session, connection::Builder::address);
    let connection = zbus::block_on(builder.method_timeout(PATIENCE).serve_at(PLACE, watcher).build())?;
    let (mut heard, events) = (MessageStream::from(&connection), events.clone());
    thread::spawn(move || {
        zbus::block_on(async {
            while let Some(message) = heard.next().await {
                match message {
                    Ok(message) if message.message_type() == Type::Signal => {
                        if events.send(Event::Heard(message)).is_err() {
                            return;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            let _ = events.send(Event::Ended);
        });
    });
    match join(&connection) {
        Ok(()) => Ok(connection),
        Err(error) => {
            // Or the thread would go on with it.
            let _ = zbus::block_on(connection.close());
            Err(error)
        }
    }
}

/// Asks to hear what programs say of their signs, and lets them find us.
fn join(connection: &Connection) -> zbus::Result<()> {
    let signs = NAMES.map(|name| format!("type='signal',interface='{name}'"));
    let others = [
        // Somebody has gone.
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg2=''"),
        format!("type='signal',interface='{BUS}.Properties',member='PropertiesChanged',arg0='{}'", NAMES[0]),
        format!("type='signal',interface='{}'", menu::NAME),
        format!("type='signal',interface='{}',member='Update'", badges::NAME),
    ];
    for rule in signs.iter().chain(&others) {
        ask(connection, "AddMatch", &(rule,))?;
    }
    // Some programs count only when there is a launcher, and some look for the host of the signs.
    let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
    for name in [badges::LAUNCHER, &host, WATCHER] {
        // If another program has it, ours comes next.
        ask(connection, "RequestName", &(name, 0_u32))?;
    }
    say(connection, "StatusNotifierHostRegistered", None);
    Ok(())
}

/// Asks the bus itself.
pub fn ask<B>(connection: &Connection, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), what, about))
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
        eprintln!("plumora-daemon: {what}: {error}");
    }
}
