//! Does something with BlueZ. It can take as long as somebody needs to type a number, so that everything is done in a
//! thread of its own, through a connection that waits longer.

use std::sync::mpsc::Sender;
use std::time::Duration;

use plumora_bus::Later;
use plumora_link::BlueWhy;
use zbus::{Connection, DynamicType, Error, Message, ObjectPath, Variant, connection};

use crate::agent::{Agent, PLACE};
use crate::event::Event;
use crate::world::{ADAPTER, BLUEZ, DEVICE};

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PATIENCE: Duration = Duration::from_secs(120);

/// With the paths of what it is about.
pub enum Job {
    Radio(String, bool),
    /// One that is new has to be made known first.
    Join {
        device: String,
        is_known: bool,
    },
    Leave(String),
    Forget {
        adapter: String,
        device: String,
    },
}

pub fn builder(address: Option<&str>) -> connection::Builder<'_> {
    address.map_or_else(connection::Builder::system, connection::Builder::address)
}

pub fn work(
    address: Option<&str>,
    job: &Job,
    events: &Sender<Event>,
    answer: &Later<Option<String>>,
) -> Result<(), BlueWhy> {
    let agent = Agent { events: events.clone(), answer: answer.clone() };
    let builder = builder(address).method_timeout(PATIENCE).serve_at(PLACE, agent);
    let done = zbus::block_on(builder.build()).and_then(|connection| Worker(connection).work(job));
    done.map_err(|error| {
        let (name, more) = match &error {
            Error::MethodError(name, more, _) => (name.as_str(), more.as_deref().unwrap_or_default()),
            _ => ("no answer", ""),
        };
        eprintln!("plumora-daemon: BlueZ: {name} {}", plumora_base::clean(more));
        why(name, more)
    })
}

fn why(name: &str, more: &str) -> BlueWhy {
    match name.rsplit('.').next().unwrap_or_default() {
        "AuthenticationFailed" | "AuthenticationCanceled" | "AuthenticationRejected" => BlueWhy::Refused,
        "ConnectionAttemptFailed" | "AuthenticationTimeout" => BlueWhy::Away,
        "Blocked" => BlueWhy::Blocked,
        "Failed" if ["page-timeout", "down", "abort", "unreachable"].iter().any(|word| more.contains(word)) => {
            BlueWhy::Away
        }
        _ => BlueWhy::Other,
    }
}

struct Worker(Connection);

impl Worker {
    fn call<B>(&self, path: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
    where
        B: serde::Serialize + DynamicType,
    {
        zbus::block_on(self.0.call_method(Some(BLUEZ), path, Some(interface), what, about))
    }

    fn work(&self, job: &Job) -> zbus::Result<()> {
        match job {
            Job::Radio(adapter, on) => {
                self.call(adapter, PROPERTIES, "Set", &(ADAPTER, "Powered", Variant::from(*on)))?;
            }
            Job::Join { device, is_known: true } => {
                self.call(device, DEVICE, "Connect", &())?;
            }
            Job::Join { device, is_known: false } => {
                let agent = (ObjectPath::try_from(PLACE)?, "KeyboardDisplay");
                self.call("/org/bluez", "org.bluez.AgentManager1", "RegisterAgent", &agent)?;
                match self.call(device, DEVICE, "Pair", &()) {
                    Err(Error::MethodError(name, ..)) if name.ends_with(".AlreadyExists") => {}
                    paired => drop(paired?),
                }
                // So that it may come back by itself.
                self.call(device, PROPERTIES, "Set", &(DEVICE, "Trusted", Variant::from(true)))?;
                // Some have nothing to connect for: a phone that is known is as good as that gets.
                if let Err(error) = self.call(device, DEVICE, "Connect", &()) {
                    eprintln!("plumora-daemon: BlueZ: it is known but not connected: {error}");
                }
            }
            Job::Leave(device) => {
                self.call(device, DEVICE, "Disconnect", &())?;
            }
            Job::Forget { adapter, device } => {
                let device = (ObjectPath::try_from(device.as_str())?,);
                self.call(adapter, ADAPTER, "RemoveDevice", &device)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::BlueWhy;

    use super::why;

    #[test]
    fn a_failure_says_what_can_be_done() {
        assert_eq!(why("org.bluez.Error.AuthenticationFailed", ""), BlueWhy::Refused);
        assert_eq!(why("org.bluez.Error.Failed", "br-connection-page-timeout"), BlueWhy::Away);
        assert_eq!(why("org.bluez.Error.Failed", "Host is down"), BlueWhy::Away);
        assert_eq!(why("org.bluez.Error.Blocked", ""), BlueWhy::Blocked);
        assert_eq!(why("no answer", ""), BlueWhy::Other);
    }
}
