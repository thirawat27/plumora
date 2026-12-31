//! Asking the session itself for something.

use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use crate::leave::SessionAct;
use crate::wire::{Lines, line};

const PATIENCE: Duration = Duration::from_secs(5);

/// Waits until the session has heard it.
pub fn ask_session(place: &Path, act: SessionAct) -> io::Result<()> {
    let mut socket = UnixStream::connect(place)?;
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.write_all(line(&act).as_bytes())?;
    let mut lines = Lines::default();
    loop {
        if let Some(done) = lines.read::<Result<(), String>>(&socket)?.pop() {
            return done.map_err(io::Error::other);
        }
    }
}

/// For the session: what somebody asks who has come through its socket, and the answer to it.
pub fn hear_session(mut socket: UnixStream, act: impl FnOnce(SessionAct)) -> io::Result<()> {
    socket.set_read_timeout(Some(PATIENCE))?;
    let mut lines = Lines::default();
    loop {
        if let Some(asked) = lines.read(&socket)?.pop() {
            // Whoever asks may end with the session, and has to hear it before.
            socket.write_all(line(&Ok::<(), String>(())).as_bytes())?;
            act(asked);
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;
    use std::{env, fs, process, thread};

    use super::{ask_session, hear_session};
    use crate::leave::SessionAct;

    #[test]
    fn the_session_hears_it_and_answers() {
        let place = env::temp_dir().join(format!("plumora-link-session-{}", process::id()));
        assert!(ask_session(&place, SessionAct::End).is_err());
        let listener = UnixListener::bind(&place).unwrap();
        let session = thread::spawn(move || {
            let mut heard = None;
            hear_session(listener.accept().unwrap().0, |act| heard = Some(act)).unwrap();
            heard
        });
        ask_session(&place, SessionAct::Restart).unwrap();
        assert_eq!(session.join().unwrap(), Some(SessionAct::Restart));
        fs::remove_file(&place).unwrap();
    }
}
