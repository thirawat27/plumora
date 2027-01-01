//! Something that is made beside the window, because it can take long.

use std::sync::mpsc::{Receiver, channel};
use std::thread;

use crate::bell::Bell;

pub struct Ahead<T> {
    comes: Receiver<T>,
    /// The newest that has come.
    pub now: Option<T>,
}

impl<T: Send + 'static> Ahead<T> {
    /// It can say several times how far it is.
    pub fn new(bell: &Bell, make: impl FnOnce(&dyn Fn(T)) + Send + 'static) -> Self {
        let ((tell, comes), bell) = (channel(), bell.clone());
        _ = thread::Builder::new().name("ahead".into()).spawn(move || {
            make(&|made| {
                _ = tell.send(made);
                bell.ring();
            });
        });
        Self { comes, now: None }
    }

    pub fn look(&mut self) -> Option<&T> {
        if let Some(new) = self.comes.try_iter().last() {
            self.now = Some(new);
        }
        self.now.as_ref()
    }
}
