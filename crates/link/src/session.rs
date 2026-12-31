//! Asking the session itself for something.

use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use crate::leave::SessionAct;
use crate::wire::{Lines, line};

/// Locking takes the longest, because every screen has to show something else first.
const PATIENCE: Duration = Duration::from_secs(12);

/// Waits until the session has heard it, and the screens are locked.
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

/// For the session: what somebody asks who has come through its socket.
pub fn hear_session(socket: UnixStream) -> io::Result<(SessionAct, Asker)> {
    socket.set_read_timeout(Some(PATIENCE))?;
    let mut lines = Lines::default();
    loop {
        if let Some(asked) = lines.read(&socket)?.pop() {
            return Ok((asked, Asker(socket)));
        }
    }
}

/// Whoever waits for an answer.
pub struct Asker(UnixStream);

impl Asker {
    /// Why it was not done, if it was not.
    pub fn answer(mut self, done: Result<(), String>) -> io::Result<()> {
        self.0.write_all(line(&done).as_bytes())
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
            let hear = |done| {
                let (heard, asker) = hear_session(listener.accept().unwrap().0).unwrap();
                asker.answer(done).unwrap();
                heard
            };
            [hear(Ok(())), hear(Err("no PAM".to_string()))]
        });
        ask_session(&place, SessionAct::Restart).unwrap();
        let refused = ask_session(&place, SessionAct::Lock { away: true }).unwrap_err();
        assert_eq!(refused.to_string(), "no PAM");
        assert_eq!(session.join().unwrap(), [SessionAct::Restart, SessionAct::Lock { away: true }]);
        fs::remove_file(&place).unwrap();
    }
}
