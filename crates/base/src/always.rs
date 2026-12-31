//! Coming again to something that is not there yet, or has ended.

use std::fmt::Display;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long until it is looked for again.
const AGAIN: Duration = Duration::from_secs(2);
const LONG_AGAIN: Duration = Duration::from_secs(60);

/// Calls `live` again and again: it only comes back when what it talks with has ended, or at once with the reason why it
/// is not there. It is over when nobody can send events any more.
pub fn always<E, Why: Display>(what: &str, events: &Receiver<E>, mut live: impl FnMut() -> Result<(), Why>) {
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
            crate::complaint::complain(format_args!("plumora-daemon: {what}: {why}"));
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
