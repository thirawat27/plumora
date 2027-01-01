//! The name on the bus, and all that answers under it.

use std::sync::mpsc::channel;

use zbus::{Message, connection};

use crate::clipboard::Clipboard;
use crate::common::{PLACE, PORTAL};
use crate::remote::RemoteDesktop;
use crate::request::Place;
use crate::screencast::ScreenCast;
use crate::screenshot::Screenshot;
use crate::sessions::Sessions;

pub const NAME: &str = "org.freedesktop.impl.portal.desktop.plumora";

/// Until the bus has gone. `address` is another bus, for tests.
pub fn live(address: Option<&str>, place: Place) -> zbus::Result<()> {
    let builder = match address {
        Some(address) => connection::Builder::address(address),
        None => connection::Builder::session(),
    };
    let sessions = Sessions::new(Place::clone(&place));
    let (sender, signals) = channel();
    let builder = builder
        .serve_at(PLACE, Screenshot(place))
        .serve_at(PLACE, ScreenCast(sessions.clone()))
        .serve_at(PLACE, RemoteDesktop(sessions.clone()))
        .serve_at(PLACE, Clipboard(sessions.clone()))
        .name(NAME);
    let rule = format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{PORTAL}'");
    let connection = plumora_bus::begin(builder, &[rule], &sender, |signal| signal)?;
    while let Ok(Some(signal)) = signals.recv() {
        if has_gone(&signal) {
            sessions.end_all();
        }
    }
    sessions.end_all();
    plumora_bus::end(connection);
    Ok(())
}

/// Whether the portal that was there is not there any more. Another one in its place knows nothing of what goes on.
fn has_gone(signal: &Message) -> bool {
    let body = signal.body();
    let owners = body.deserialize::<(&str, &str, &str)>();
    owners.is_ok_and(|(name, old, _)| name == PORTAL && !old.is_empty())
}
