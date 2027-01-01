//! Follows the desktop folder. All of it is read beside the program, because a home folder can be on another computer
//! that does not answer.

use std::env::var_os;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_files::Ears;
use rustix::event::{EventfdFlags, eventfd};

use super::files::{File, folder, names, read};

/// What comes so soon after the first change belongs to it.
const PAUSE: Duration = Duration::from_millis(120);

/// The desktop folder as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Nothing for somebody who wants none.
    pub folder: Option<PathBuf>,
    pub files: Vec<File>,
}

pub struct Watch {
    comes: Receiver<Seen>,
    /// Can be read when something has come.
    bell: Arc<OwnedFd>,
}

impl Watch {
    /// The names of programs are in the first of the languages that they know.
    pub fn new(languages: Vec<String>) -> io::Result<Self> {
        let bell = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?);
        let (tell, comes) = channel();
        let rings = Arc::clone(&bell);
        thread::Builder::new().name("folder".into()).spawn(move || follow(&languages, &tell, &rings))?;
        Ok(Self { comes, bell })
    }

    pub fn bell(&self) -> BorrowedFd<'_> {
        self.bell.as_fd()
    }

    /// What has come since the last time. Never waits.
    pub fn take(&self) -> Option<Seen> {
        _ = rustix::io::read(&self.bell, &mut [0; 8]);
        self.comes.try_iter().last()
    }
}

/// Until nobody wants to know it any more.
fn follow(languages: &[String], tell: &Sender<Seen>, bell: &OwnedFd) {
    let mut last = None;
    loop {
        let folder = folder(&|name| var_os(name));
        let names = names(&|name| var_os(name));
        // Before the look at the folder, so that nothing is missed between the two.
        let ears = Ears::new(folder.as_deref(), names.as_deref());
        let files = folder.as_deref().map(|folder| read(folder, languages).unwrap_or_default()).unwrap_or_default();
        let seen = Seen { folder, files };
        if last.as_ref() != Some(&seen) {
            if tell.send(seen.clone()).is_err() {
                return;
            }
            _ = rustix::io::write(bell, &1u64.to_ne_bytes());
            last = Some(seen);
        }
        if let Err(error) = ears.and_then(|ears| ears.wait()) {
            complain!("plumora-desk: changes on the desktop are not seen any more: {error}");
            return;
        }
        thread::sleep(PAUSE);
    }
}
