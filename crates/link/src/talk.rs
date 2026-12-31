//! Talking with the daemon and waiting for its answers, for commands.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::message::{Act, Ask, State, Told, Topic, VERSION};
use crate::wire::{Lines, line};

/// The daemon answers at once, or something is wrong with it.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct Talk {
    socket: UnixStream,
    lines: Lines,
    heard: VecDeque<Told>,
}

impl Talk {
    pub fn begin(place: &Path) -> io::Result<Self> {
        let socket = UnixStream::connect(place)?;
        socket.set_read_timeout(Some(PATIENCE))?;
        let mut talk = Self { socket, lines: Lines::default(), heard: VecDeque::new() };
        talk.say(&Ask::Hello(VERSION))?;
        match talk.hear()? {
            Told::Hello(VERSION) => Ok(talk),
            _ => Err(io::Error::other("the desktop is of another version: log out and in again")),
        }
    }

    /// Asks for something, and waits until it is done.
    pub fn act(&mut self, act: Act) -> io::Result<()> {
        self.say(&Ask::Act(0, act))?;
        loop {
            if let Told::Answer(_, done) = self.hear()? {
                return done.map_err(io::Error::other);
            }
        }
    }

    /// From now on `state` tells how these are.
    pub fn follow(&mut self, topics: &[Topic]) -> io::Result<()> {
        self.say(&Ask::Follow(topics.to_vec()))?;
        // It may take days until something changes.
        self.socket.set_read_timeout(None)
    }

    /// Waits until something has changed, and returns how it is now.
    pub fn state(&mut self) -> io::Result<State> {
        loop {
            if let Told::State(state) = self.hear()? {
                return Ok(state);
            }
        }
    }

    /// The same, but nothing when nothing has changed until `end`.
    pub fn state_until(&mut self, end: Instant) -> io::Result<Option<State>> {
        loop {
            if self.heard.is_empty() {
                let rest = end.saturating_duration_since(Instant::now());
                if rest.is_zero() {
                    return Ok(None);
                }
                self.socket.set_read_timeout(Some(rest))?;
            }
            match self.hear() {
                Ok(Told::State(state)) => return Ok(Some(state)),
                Ok(_) => {}
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
                Err(error) => return Err(error),
            }
        }
    }

    fn say(&mut self, ask: &Ask) -> io::Result<()> {
        self.socket.write_all(line(ask).as_bytes())
    }

    fn hear(&mut self) -> io::Result<Told> {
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
