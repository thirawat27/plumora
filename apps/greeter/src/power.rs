//! Sleep, starting anew and switching off, as far as logind or elogind lets the login screen do it. Without them, or
//! while they want the password of an administrator first, it is not offered.

use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_look::words::to_say;
use zbus::Connection;

const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Sleep,
    Restart,
    Off,
}

impl Way {
    const ALL: [Self; 3] = [Self::Sleep, Self::Restart, Self::Off];

    /// What logind calls it. There is a question `Can…` for each.
    fn name(self) -> &'static str {
        match self {
            Self::Sleep => "Suspend",
            Self::Restart => "Reboot",
            Self::Off => "PowerOff",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Sleep => to_say("Sleep"),
            Self::Restart => to_say("Restart"),
            Self::Off => to_say("Shut down"),
        }
    }

    pub fn failed(self) -> &'static str {
        match self {
            Self::Sleep => to_say("The computer does not go to sleep"),
            Self::Restart | Self::Off => to_say("The computer stays on"),
        }
    }
}

/// `tell` hears what can be done now.
pub fn look(tell: impl FnOnce(Vec<Way>) + Send + 'static) {
    thread::spawn(move || {
        // There may be no bus and no logind, and nobody misses them here.
        let ways = zbus::block_on(async {
            let connection = begin().await?;
            let mut ways = Vec::new();
            for way in Way::ALL {
                let can: String = ask(&connection, &format!("Can{}", way.name()), &()).await?.body().deserialize()?;
                if can == "yes" {
                    ways.push(way);
                }
            }
            zbus::Result::Ok(ways)
        });
        tell(ways.unwrap_or_default());
    });
}

/// `failed` hears it when it does not happen.
pub fn go(way: Way, failed: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        // Nobody is asked for a password: there is no place for it.
        let done = zbus::block_on(async { ask(&begin().await?, way.name(), &(false,)).await });
        if let Err(error) = done {
            complain!("plumora-greeter: {}: {error}", way.name());
            failed();
        }
    });
}

async fn begin() -> zbus::Result<Connection> {
    zbus::connection::Builder::system().method_timeout(PATIENCE).build().await
}

async fn ask<B>(connection: &Connection, what: &str, about: &B) -> zbus::Result<zbus::Message>
where
    B: serde::Serialize + zbus::wire::DynamicType,
{
    let (name, place) = ("org.freedesktop.login1", "/org/freedesktop/login1");
    connection.call_method(Some(name), place, Some("org.freedesktop.login1.Manager"), what, about).await
}
