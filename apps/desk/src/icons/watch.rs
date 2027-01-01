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
use plumora_look::programs::desktop_folder;
use rustix::event::{EventfdFlags, eventfd};

use super::files::{File, names, read};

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

    /// Whether the bell has rung, and how the folder is if that is new. Never waits.
    pub fn take(&self) -> (bool, Option<Seen>) {
        let has_rung = rustix::io::read(&self.bell, &mut [0; 8]).is_ok();
        (has_rung, self.comes.try_iter().last())
    }

    /// Rings the bell for something else that has come.
    pub fn ringer(&self) -> impl Fn() + Send + 'static {
        let bell = Arc::clone(&self.bell);
        move || ring(&bell)
    }
}

fn ring(bell: &OwnedFd) {
    _ = rustix::io::write(bell, &1u64.to_ne_bytes());
}

/// Until nobody wants to know it any more.
fn follow(languages: &[String], tell: &Sender<Seen>, bell: &OwnedFd) {
    let mut last = None;
    loop {
        let folder = desktop_folder(&|name| var_os(name));
        let names = names(&|name| var_os(name));
        // Before the look at the folder, so that nothing is missed between the two.
        let ears = Ears::new(folder.as_deref(), names.as_deref());
        let files = folder.as_deref().map(|folder| read(folder, languages).unwrap_or_default()).unwrap_or_default();
        let seen = Seen { folder, files };
        if last.as_ref() != Some(&seen) {
            if tell.send(seen.clone()).is_err() {
                return;
            }
            ring(bell);
            last = Some(seen);
        }
        if let Err(error) = ears.and_then(|ears| ears.wait()) {
            complain!("plumora-desk: changes on the desktop are not seen any more: {error}");
            return;
        }
        thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    use rustix::event::{EventfdFlags, eventfd};

    use super::{Seen, Watch};

    #[test]
    fn a_picture_that_was_read_rings_without_a_change_of_the_folder() {
        let bell = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK).unwrap());
        let (tell, comes) = channel();
        let watch = Watch { comes, bell };
        assert_eq!(watch.take(), (false, None));
        watch.ringer()();
        assert_eq!(watch.take(), (true, None));
        tell.send(Seen::default()).unwrap();
        watch.ringer()();
        assert_eq!(watch.take(), (true, Some(Seen::default())));
        assert_eq!(watch.take(), (false, None));
    }
}
