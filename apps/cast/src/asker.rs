//! Whoever has asked, and may go at any time.

use std::os::fd::BorrowedFd;

use plumora_look::link::{CastDoes, CastSays, CastTold};

pub struct Asker {
    says: CastSays,
    /// What was done while somebody chose something.
    done: Vec<CastDoes>,
    is_gone: bool,
}

impl Asker {
    pub fn new(says: CastSays) -> Self {
        Self { says, done: Vec::new(), is_gone: false }
    }

    /// Something to read, as long as there is somebody.
    pub fn bell(&self) -> Option<BorrowedFd<'_>> {
        (!self.is_gone).then(|| self.says.file())
    }

    pub fn is_gone(&self) -> bool {
        self.is_gone
    }

    pub fn read(&mut self) {
        if self.is_gone {
            return;
        }
        match self.says.done() {
            Ok(done) => self.done.extend(done),
            Err(_) => self.is_gone = true,
        }
    }

    pub fn done(&mut self) -> Vec<CastDoes> {
        std::mem::take(&mut self.done)
    }

    pub fn say(&mut self, told: &CastTold) {
        self.is_gone |= self.says.say(told).is_err();
    }
}
