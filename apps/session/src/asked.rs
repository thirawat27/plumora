//! The socket of the session: whoever belongs to it can end it, or start the desktop anew.

use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::{io, thread};

use plumora_link::{SessionAct, hear_session, session_socket};

use crate::companions::Companions;

/// Takes the socket away when it is dropped.
pub struct Asked(PathBuf);

/// The session also works without it. `display` is the name of the window manager.
pub fn listen(display: &str, companions: Companions, end: impl Fn() + Send + 'static) -> Option<Asked> {
    let opened = session_socket(display.as_ref())
        .and_then(|place| open(&place).map(|listener| (listener, place)).map_err(|error| error.to_string()));
    let (listener, place) = opened
        .map_err(|error| {
            plumora_base::complain!("plumora-session: `plumora leave` and `plumora restart` do not work: {error}")
        })
        .ok()?;
    thread::spawn(move || {
        for socket in listener.incoming() {
            let done = socket.and_then(|socket| {
                hear_session(socket, |act| match act {
                    SessionAct::End => end(),
                    SessionAct::Restart => companions.restart(),
                })
            });
            // Somebody who says nothing, or something else.
            if let Err(error) = done {
                plumora_base::complain!("plumora-session: {error}");
            }
        }
    });
    Some(Asked(place))
}

/// The window manager has just got this name, so an old socket belongs to a session that has gone.
fn open(place: &PathBuf) -> io::Result<UnixListener> {
    if let Some(folder) = place.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    }
    match fs::remove_file(place) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    UnixListener::bind(place)
}

impl Drop for Asked {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
