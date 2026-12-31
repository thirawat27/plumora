//! What all questions to programs on the bus have in common.

use std::fs;

use plumora_base::clean;
use plumora_bus::BUS;
use zbus::Connection;

/// The longest message that is looked at. No sign needs more.
pub const LONGEST: usize = 48 << 20;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// There is no such sign.
    Gone,
    Busy,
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
