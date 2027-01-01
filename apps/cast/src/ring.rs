//! Wakes the loop when another thread has something to tell.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use rustix::event::{EventfdFlags, eventfd};

pub struct Ring<T> {
    bell: Arc<OwnedFd>,
    sender: Sender<T>,
    news: Receiver<T>,
}

impl<T: Send + 'static> Ring<T> {
    pub fn new() -> io::Result<Self> {
        let bell = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?);
        let (sender, news) = channel();
        Ok(Self { bell, sender, news })
    }

    /// For another thread.
    pub fn tells(&self) -> impl Fn(T) + Send + 'static {
        let (bell, sender) = (Arc::clone(&self.bell), self.sender.clone());
        move |news| {
            // Without the loop nobody has to hear it.
            if sender.send(news).is_ok() {
                let _ = rustix::io::write(&*bell, &1_u64.to_ne_bytes());
            }
        }
    }

    pub fn bell(&self) -> BorrowedFd<'_> {
        self.bell.as_fd()
    }

    pub fn take(&self) -> Vec<T> {
        // Nothing to read is no mistake.
        let _ = rustix::io::read(&*self.bell, &mut [0; 8]);
        self.news.try_iter().collect()
    }
}
