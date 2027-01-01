//! Asking the session itself for something.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use rustix::net::sockopt::socket_peercred;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::casts::{CastDoes, CastTold, CastWanted};
use crate::leave::SessionAct;
use crate::shots::{ShotDone, ShotWanted};
use crate::wire::{Lines, line};

/// Locking takes the longest, because every screen has to show something else first.
const PATIENCE: Duration = Duration::from_secs(12);

/// Waits until the session has heard it, and the screens are locked.
pub fn ask_session(place: &Path, act: SessionAct) -> io::Result<()> {
    ask(place, &act, Some(PATIENCE))
}

/// Waits until somebody is done with the picture, however long that takes. It is left when whoever asks goes away.
pub fn ask_shot(place: &Path, wanted: ShotWanted) -> io::Result<ShotDone> {
    ShotAsked::new(place, wanted)?.wait()
}

/// A picture that somebody waits for, and that can be left from another thread.
pub struct ShotAsked(UnixStream);

impl ShotAsked {
    pub fn new(place: &Path, wanted: ShotWanted) -> io::Result<Self> {
        begin(place, &SessionAct::Shot(wanted), None).map(Self)
    }

    /// Until somebody is done with it. It fails when it was left.
    pub fn wait(&self) -> io::Result<ShotDone> {
        hear(&self.0)
    }

    /// The session takes it from the screens.
    pub fn leave(&self) {
        // It is done already if this does not work.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

fn ask<T: DeserializeOwned>(place: &Path, act: &SessionAct, patience: Option<Duration>) -> io::Result<T> {
    hear(&begin(place, act, patience)?)
}

fn begin(place: &Path, act: &SessionAct, patience: Option<Duration>) -> io::Result<UnixStream> {
    let mut socket = UnixStream::connect(place)?;
    socket.set_read_timeout(patience)?;
    socket.write_all(line(act).as_bytes())?;
    Ok(socket)
}

fn hear<T: DeserializeOwned>(mut socket: &UnixStream) -> io::Result<T> {
    let mut lines = Lines::default();
    loop {
        if let Some(done) = lines.read::<Result<T, String>>(&mut socket)?.pop() {
            return done.map_err(io::Error::other);
        }
    }
}

/// Something that is shown for as long as somebody wants it.
pub struct CastAsked(UnixStream);

impl CastAsked {
    pub fn new(place: &Path, wanted: CastWanted) -> io::Result<Self> {
        begin(place, &SessionAct::Cast(wanted), None).map(Self)
    }

    /// What is told of it, for a thread of its own.
    pub fn hears(&self) -> io::Result<CastHears> {
        Ok(CastHears { socket: self.0.try_clone()?, lines: Lines::default(), heard: VecDeque::new() })
    }

    /// What somebody does from far away.
    pub fn does(&self, does: &CastDoes) -> io::Result<()> {
        (&self.0).write_all(line(does).as_bytes())
    }

    /// It ends.
    pub fn leave(&self) {
        // It has ended already if this does not work.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

pub struct CastHears {
    socket: UnixStream,
    lines: Lines,
    heard: VecDeque<CastTold>,
}

impl CastHears {
    /// Waits for what is told next. It fails after the last one.
    pub fn hear(&mut self) -> io::Result<CastTold> {
        loop {
            if let Some(told) = self.heard.pop_front() {
                return Ok(told);
            }
            match self.lines.read(&self.socket) {
                Ok(told) => self.heard.extend(told),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
}

/// The other side, for the program that shows it. Whoever asked is its output.
pub struct CastSays {
    socket: UnixStream,
    lines: Lines,
}

impl CastSays {
    pub fn new(output: OwnedFd) -> io::Result<Self> {
        let socket = UnixStream::from(output);
        // Nobody waits for what somebody may do.
        socket.set_nonblocking(true)?;
        Ok(Self { socket, lines: Lines::default() })
    }

    pub fn file(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }

    /// Whoever does not read it in time is not there any more.
    pub fn say(&self, told: &CastTold) -> io::Result<()> {
        (&self.socket).write_all(line(told).as_bytes())
    }

    /// What has been done since the last time. It fails when nobody is there any more.
    pub fn done(&mut self) -> io::Result<Vec<CastDoes>> {
        let mut all = Vec::new();
        loop {
            match self.lines.read(&self.socket) {
                Ok(done) => all.extend(done),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(all),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                // What came before the end still counts.
                Err(_) if !all.is_empty() => return Ok(all),
                Err(error) => return Err(error),
            }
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
    pub fn answer<T: Serialize>(mut self, done: Result<T, String>) -> io::Result<()> {
        self.0.write_all(line(&done).as_bytes())
    }

    /// For a program that talks with whoever asked from now on.
    pub fn give(self) -> io::Result<OwnedFd> {
        self.0.set_read_timeout(None)?;
        Ok(self.0.into())
    }

    /// The number of its process.
    pub fn process(&self) -> Option<u32> {
        let peer = socket_peercred(&self.0).ok()?;
        u32::try_from(peer.pid.as_raw_nonzero().get()).ok()
    }

    /// Something that waits until nobody waits for the answer any more.
    pub fn leaving(&self) -> io::Result<impl FnOnce() + Send + 'static> {
        let mut socket = self.0.try_clone()?;
        socket.set_read_timeout(None)?;
        // Nobody says anything more.
        Ok(move || drop(socket.read(&mut [0])))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;
    use std::{env, fs, process, thread};

    use super::{ShotAsked, ask_session, ask_shot, hear_session};
    use crate::leave::SessionAct;
    use crate::shots::{ShotDone, ShotWanted};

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
            let heard = [hear(Ok(())), hear(Err("no PAM".to_string()))];
            let (shot, asker) = hear_session(listener.accept().unwrap().0).unwrap();
            assert_eq!(shot, SessionAct::Shot(ShotWanted::default()));
            let leaving = asker.leaving().unwrap();
            asker.answer(Ok(ShotDone::Copied)).unwrap();
            leaving();
            let (_, asker) = hear_session(listener.accept().unwrap().0).unwrap();
            asker.leaving().unwrap()();
            heard
        });
        ask_session(&place, SessionAct::Restart).unwrap();
        let refused = ask_session(&place, SessionAct::Lock { away: true }).unwrap_err();
        assert_eq!(refused.to_string(), "no PAM");
        assert_eq!(ask_shot(&place, ShotWanted::default()).unwrap(), ShotDone::Copied);
        let left = Arc::new(ShotAsked::new(&place, ShotWanted::default()).unwrap());
        let waits = Arc::clone(&left);
        let waits = thread::spawn(move || waits.wait());
        left.leave();
        assert!(waits.join().unwrap().is_err());
        assert_eq!(session.join().unwrap(), [SessionAct::Restart, SessionAct::Lock { away: true }]);
        fs::remove_file(&place).unwrap();
    }
}
