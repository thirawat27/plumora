//! What all services have in common that talk with others on D-Bus: going there, and hearing it.

mod later;
#[cfg(feature = "trial")]
mod trial;

use std::fs;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use futures_util::StreamExt;
use plumora_base::clean;
use zbus::message::Type;
use zbus::{Connection, DBusError, Error, Message, MessageStream, connection, fdo};

pub use later::Later;
#[cfg(feature = "trial")]
pub use trial::Trial;

/// The bus itself.
pub const BUS: &str = "org.freedesktop.DBus";
/// Whoever is busy gets so long for an answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// Goes to a bus and says there what `rules` ask for. Each signal comes as an event, and as the last one that the bus has
/// ended, which is nothing.
pub fn begin<E: Send + 'static>(
    builder: connection::Builder<'_>,
    rules: &[String],
    events: &Sender<E>,
    event: impl Fn(Option<Message>) -> E + Send + 'static,
) -> zbus::Result<Connection> {
    begin_within(PATIENCE, builder, rules, events, event)
}

/// The same for whoever may need longer for an answer, such as while somebody types a password.
pub fn begin_within<E: Send + 'static>(
    patience: Duration,
    builder: connection::Builder<'_>,
    rules: &[String],
    events: &Sender<E>,
    event: impl Fn(Option<Message>) -> E + Send + 'static,
) -> zbus::Result<Connection> {
    let connection = zbus::block_on(builder.method_timeout(patience).build())?;
    let (mut heard, events) = (MessageStream::from(&connection), events.clone());
    thread::spawn(move || {
        zbus::block_on(async {
            while let Some(message) = heard.next().await {
                match message {
                    Ok(message) if message.message_type() == Type::Signal => {
                        if events.send(event(Some(message))).is_err() {
                            return;
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            let _ = events.send(event(None));
        });
    });
    for rule in rules {
        if let Err(error) = ask(&connection, "AddMatch", &(rule,)) {
            end(connection);
            return Err(error);
        }
    }
    Ok(connection)
}

/// Without this the thread that hears it would go on.
pub fn end(connection: Connection) {
    let _ = zbus::block_on(connection.close());
}

/// Asks the bus itself.
pub fn ask<B>(connection: &Connection, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), what, about))
}

/// What the kernel calls the program behind a connection. One in a container speaks through another.
pub async fn program_of(connection: &Connection, owner: &str) -> Option<String> {
    let place = "/org/freedesktop/DBus";
    let answer = connection.call_method(Some(BUS), place, Some(BUS), "GetConnectionUnixProcessID", &(owner,)).await;
    let number: u32 = answer.ok()?.body().deserialize().ok()?;
    let name = clean(&fs::read_to_string(format!("/proc/{number}/comm")).ok()?);
    let is_said = !name.is_empty() && name != "xdg-dbus-proxy" && !name.starts_with("python");
    is_said.then_some(name)
}

/// The name of the error with which the other side has answered, and what it says about it. The usual ones of D-Bus come in
/// another way than those of a service.
pub fn refusal(error: &Error) -> Option<(String, String)> {
    match error {
        Error::MethodError(name, text, _) => Some((name.to_string(), text.clone().unwrap_or_default())),
        Error::FDO(error) if !matches!(**error, fdo::Error::ZBus(_)) => {
            Some((error.name().to_string(), error.description().unwrap_or_default().to_string()))
        }
        _ => None,
    }
}

/// Whether the other side has answered that it does not know this, and not only been silent.
pub fn is_refused(error: &Error) -> bool {
    match error {
        Error::MethodError(..) => true,
        Error::FDO(error) => !matches!(**error, fdo::Error::NoReply(_) | fdo::Error::Timeout(_)),
        _ => false,
    }
}
