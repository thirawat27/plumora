//! What the other threads have to say to the one that draws, and a file that wakes it.

use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

pub struct Bell<E>(Sender<E>, Arc<UnixStream>);

pub struct Heard<E>(Receiver<E>, UnixStream);

pub fn bell<E>() -> io::Result<(Bell<E>, Heard<E>)> {
    let (ring, hear) = UnixStream::pair()?;
    ring.set_nonblocking(true)?;
    hear.set_nonblocking(true)?;
    let (sender, receiver) = channel();
    Ok((Bell(sender, Arc::new(ring)), Heard(receiver, hear)))
}

impl<E> Bell<E> {
    /// Says whether there is still somebody who hears it.
    pub fn send(&self, event: E) -> bool {
        let is_heard = self.0.send(event).is_ok();
        // If it is full, it rings already.
        let _ = (&*self.1).write(&[1]);
        is_heard
    }
}

impl<E> Heard<E> {
    pub fn file(&self) -> BorrowedFd<'_> {
        self.1.as_fd()
    }

    pub fn take(&mut self) -> Vec<E> {
        let mut rings = [0; 64];
        while matches!(self.1.read(&mut rings), Ok(1..)) {}
        self.0.try_iter().collect()
    }
}

impl<E> Clone for Bell<E> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), Arc::clone(&self.1))
    }
}
