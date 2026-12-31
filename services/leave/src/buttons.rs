//! Logind also does something when somebody presses the button of the computer or closes the lid. It leaves that to the
//! desktop as long as somebody holds this, and does it by itself again when the desktop has gone.

use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

use zbus::wire::OwnedFd;
use zbus::{Connection, connection};

use crate::guard::call;

const PATIENCE: Duration = Duration::from_secs(5);

/// What the desktop does itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Own {
    pub power: bool,
    pub lid: bool,
}

pub struct Buttons(Sender<Own>);

impl Buttons {
    /// Without the address of a bus it is that of the system.
    pub fn start(address: Option<String>) -> Self {
        let (own, wanted) = channel::<Own>();
        thread::spawn(move || {
            let mut held: [Option<(Connection, OwnedFd)>; 2] = [None, None];
            while let Ok(own) = wanted.recv() {
                for (held, (is, what, why)) in held.iter_mut().zip([
                    (own.power, "handle-power-key", "Asks what to do"),
                    (own.lid, "handle-lid-switch", "Goes on with a closed lid"),
                ]) {
                    if !is {
                        *held = None;
                    } else if held.is_none() {
                        *held = hold(address.as_deref(), what, why);
                    }
                }
            }
        });
        Self(own)
    }

    pub fn set(&self, own: Own) {
        // The thread lives as long as the process.
        let _ = self.0.send(own);
    }
}

fn hold(address: Option<&str>, what: &str, why: &str) -> Option<(Connection, OwnedFd)> {
    let builder = address.map_or_else(connection::Builder::system, connection::Builder::address);
    let held = zbus::block_on(builder.method_timeout(PATIENCE).build()).and_then(|connection| {
        let held = call(&connection, "Inhibit", &(what, "Plumora", why, "block"))?;
        Ok((connection, held))
    });
    held.inspect_err(|error| plumora_base::complain!("plumora-daemon: {what} stays with the system: {error}")).ok()
}
