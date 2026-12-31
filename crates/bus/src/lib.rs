//! What all services have in common that talk with others on D-Bus: going there, hearing it, and coming again after its
//! end.

mod text;
#[cfg(feature = "trial")]
mod trial;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use zbus::message::Type;
use zbus::{Connection, Error, Message, MessageStream, connection, fdo};

pub use text::clean;
#[cfg(feature = "trial")]
pub use trial::Trial;

/// The bus itself.
pub const BUS: &str = "org.freedesktop.DBus";
/// Whoever is busy gets so long for an answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long until the bus is looked for again.
const AGAIN: Duration = Duration::from_secs(2);
const LONG_AGAIN: Duration = Duration::from_secs(60);

/// Goes to a bus and says there what `rules` ask for. Each signal comes as an event, and as the last one that the bus has
/// ended, which is nothing.
pub fn begin<E: Send + 'static>(
    builder: connection::Builder<'_>,
    rules: &[String],
    events: &Sender<E>,
    event: impl Fn(Option<Message>) -> E + Send + 'static,
) -> zbus::Result<Connection> {
    let connection = zbus::block_on(builder.method_timeout(PATIENCE).build())?;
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

/// Calls `live` again and again: with a bus it only comes back when that has ended, and without one at once, with the
/// reason. It is over when nobody can send events any more.
pub fn always<E>(which: &str, events: &Receiver<E>, mut live: impl FnMut() -> zbus::Result<()>) {
    let (mut pause, mut before) = (AGAIN, String::new());
    loop {
        let why = match live() {
            Ok(()) => {
                pause = AGAIN;
                "it has ended".to_string()
            }
            Err(error) => error.to_string(),
        };
        if why != before {
            eprintln!("plumora-daemon: {which}: {why}");
            before = why;
        }
        let until = Instant::now() + pause;
        pause = (pause * 2).min(LONG_AGAIN);
        // What comes meanwhile is for nobody.
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            if matches!(events.recv_timeout(left), Err(RecvTimeoutError::Disconnected)) {
                return;
            }
        }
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
