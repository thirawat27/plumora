//! Rings when something has come from another thread, so that the window is drawn again.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;

use rustix::event::{EventfdFlags, eventfd};

#[derive(Clone, Debug)]
pub struct Bell(Arc<OwnedFd>);

impl Bell {
    pub fn new() -> io::Result<Self> {
        Ok(Self(Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?)))
    }

    pub fn ring(&self) {
        _ = rustix::io::write(&self.0, &1u64.to_ne_bytes());
    }

    /// Whether it has rung since the last time.
    pub fn hush(&self) -> bool {
        rustix::io::read(&self.0, &mut [0; 8]).is_ok()
    }

    pub fn file(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
