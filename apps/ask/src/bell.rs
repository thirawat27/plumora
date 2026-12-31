//! What the other threads have to say to the one that draws, and a file that wakes it.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::helper::Word;
use crate::request::Request;

pub enum Event {
    Begins(Request),
    /// Nobody waits any longer for the one with this cookie.
    Ends(String),
    /// polkit itself has gone, and with it all that it has asked.
    AllEnd,
    /// Of the helper with this number.
    Says(u32, Word),
}

#[derive(Clone)]
pub struct Bell(Sender<Event>, Arc<UnixStream>);

pub struct Heard(Receiver<Event>, UnixStream);

pub fn pair() -> io::Result<(Bell, Heard)> {
    let (ring, hear) = UnixStream::pair()?;
    ring.set_nonblocking(true)?;
    hear.set_nonblocking(true)?;
    let (sender, receiver) = channel();
    Ok((Bell(sender, Arc::new(ring)), Heard(receiver, hear)))
}

impl Bell {
    /// Says whether there is still somebody who hears it.
    pub fn send(&self, event: Event) -> bool {
        let is_heard = self.0.send(event).is_ok();
        // If it is full, it rings already.
        let _ = (&*self.1).write(&[1]);
        is_heard
    }
}

impl Heard {
    pub fn file(&self) -> BorrowedFd<'_> {
        self.1.as_fd()
    }

    pub fn take(&mut self) -> Vec<Event> {
        let mut rings = [0; 64];
        while matches!(self.1.read(&mut rings), Ok(1..)) {}
        self.0.try_iter().collect()
    }
}
