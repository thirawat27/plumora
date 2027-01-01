//! The socket of the session: whoever belongs to it can end it, or start the desktop anew.

use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::{io, thread};

use plumora_base::clean;
use plumora_link::{SessionAct, hear_session, session_socket};

use crate::casts::Casts;
use crate::companions::Companions;
use crate::locker::Locker;
use crate::shots::Shots;

/// Takes the socket away when it is dropped.
pub struct Asked(PathBuf);

/// The session also works without it. `display` is the name of the window manager.
pub fn listen(
    display: &str,
    companions: Companions,
    (locker, shots, casts): (Arc<Locker>, Arc<Shots>, Arc<Casts>),
    end: impl Fn() + Send + 'static,
) -> Option<Asked> {
    let opened = session_socket(display.as_ref())
        .and_then(|place| open(&place).map(|listener| (listener, place)).map_err(|error| error.to_string()));
    let (listener, place) = opened
        .map_err(|error| {
            plumora_base::complain!(
                "plumora-session: `plumora leave`, `lock`, `restart`, `shot`, `draw` and `record` do not work: {error}"
            )
        })
        .ok()?;
    thread::spawn(move || {
        for socket in listener.incoming() {
            let done = socket.and_then(hear_session).and_then(|(act, asker)| match act {
                SessionAct::Lock { away } => {
                    let (locker, shots) = (Arc::clone(&locker), Arc::clone(&shots));
                    // Others can ask for something else meanwhile. Whoever does not wait any more needs no answer.
                    thread::spawn(move || asker.answer(locker.lock(away, || shots.stop(None))));
                    Ok(())
                }
                SessionAct::Shot(mut wanted) => {
                    if wanted.who.is_none() && wanted.is_quiet() {
                        wanted.who = stranger(&companions, asker.process());
                    }
                    shots.take(&wanted, asker)
                }
                SessionAct::Cast(mut wanted) => {
                    // Only the portal knows who asks, and keeps what was allowed for the next time.
                    if let Some(name) = stranger(&companions, asker.process()) {
                        (wanted.who, wanted.remembered) = (Some(name), None);
                    }
                    casts.begin(&wanted, asker)
                }
                // Whoever asks may end with the session, and has to hear it before.
                SessionAct::End => asker.answer::<()>(Ok(())).map(|()| end()),
                SessionAct::Restart => asker.answer::<()>(Ok(())).map(|()| companions.restart()),
            });
            // Somebody who says nothing, or something else.
            if let Err(error) = done {
                plumora_base::complain!("plumora-session: {error}");
            }
        }
    });
    Some(Asked(place))
}

/// Keys come from the window manager to one of ours. What any other program wants at once needs a yes, and somebody has to
/// know its name then: `plumora` asks for whoever has started it.
fn stranger(companions: &Companions, process: Option<u32>) -> Option<String> {
    if process.is_some_and(|process| companions.has(process)) {
        return None;
    }
    let parent = process.and_then(|process| {
        let stat = fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
        // Its name may have any sign in it, and stands in brackets.
        let parent = stat.rsplit_once(") ")?.1.split(' ').nth(1)?.to_string();
        fs::read_to_string(format!("/proc/{parent}/comm")).ok()
    });
    Some(parent.map(|name| clean(&name)).unwrap_or_default())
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
