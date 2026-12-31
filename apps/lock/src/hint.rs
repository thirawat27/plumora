//! Tells logind or elogind that the screens are locked, for programs that want to know. Without them nobody does.

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(1);

/// It is said when something comes out, or nobody can hear it.
pub fn tell(is_locked: bool) -> Receiver<()> {
    let (said, hears) = channel();
    thread::spawn(move || {
        // There may be no bus and no logind, and nobody misses them here.
        let _ = zbus::block_on(async {
            let connection = zbus::connection::Builder::system().method_timeout(PATIENCE).build().await?;
            let (name, place) = ("org.freedesktop.login1", "/org/freedesktop/login1/session/auto");
            let session = Some("org.freedesktop.login1.Session");
            connection.call_method(Some(name), place, session, "SetLockedHint", &(is_locked,)).await
        });
        drop(said);
    });
    hears
}

/// Waits a moment for it, as the program ends after it.
pub fn say(is_locked: bool) {
    let _ = tell(is_locked).recv_timeout(PATIENCE);
}
