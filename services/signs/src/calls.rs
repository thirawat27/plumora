//! What all questions to programs on the bus have in common.

use std::fs;

use zbus::{Connection, Error, fdo};

use crate::texts::clean;

/// The bus itself.
pub const BUS: &str = "org.freedesktop.DBus";
/// The longest message that is looked at. No sign needs more.
pub const LONGEST: usize = 48 << 20;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// There is no such sign.
    Gone,
    Busy,
}

/// Whether the other side has answered that it does not know this, and not only been silent.
pub fn is_refused(error: &Error) -> bool {
    match error {
        Error::MethodError(..) => true,
        Error::FDO(error) => !matches!(**error, fdo::Error::NoReply(_) | fdo::Error::Timeout(_)),
        _ => false,
    }
}

/// What the kernel calls the program behind a connection. One in a container speaks through another.
pub async fn program(connection: &Connection, owner: &str) -> Option<String> {
    let place = "/org/freedesktop/DBus";
    let answer = connection.call_method(Some(BUS), place, Some(BUS), "GetConnectionUnixProcessID", &(owner,)).await;
    let number: u32 = answer.ok()?.body().deserialize().ok()?;
    let name = clean(&fs::read_to_string(format!("/proc/{number}/comm")).ok()?);
    let is_said = !name.is_empty() && name != "xdg-dbus-proxy" && !name.starts_with("python");
    is_said.then_some(name)
}
