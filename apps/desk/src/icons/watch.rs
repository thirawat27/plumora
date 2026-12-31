//! Follows the desktop folder. All of it is read beside the program, because a home folder can be on another computer
//! that does not answer.

use std::env::var_os;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use rustix::event::{EventfdFlags, eventfd};
use rustix::fs::inotify::{CreateFlags, ReadFlags, Reader, WatchFlags, add_watch, init};
use rustix::io::Errno;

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

/// Hears the next change of the folder, of the file that names it, and of what is on the way to them.
struct Ears {
    watch: OwnedFd,
    /// Something in the folder itself.
    folder: Option<i32>,
    /// These only count in the folders beside them.
    awaited: Vec<(i32, Vec<u8>)>,
}

impl Ears {
    fn new(folder: Option<&Path>, names: Option<&Path>) -> io::Result<Self> {
        let mut ears = Self { watch: init(CreateFlags::CLOEXEC)?, folder: None, awaited: Vec::new() };
        let changes = WatchFlags::CREATE | WatchFlags::DELETE | WatchFlags::MOVED_FROM | WatchFlags::MOVED_TO;
        let itself = WatchFlags::DELETE_SELF | WatchFlags::MOVE_SELF | WatchFlags::ONLYDIR;
        let inside = changes | itself | WatchFlags::CLOSE_WRITE | WatchFlags::ATTRIB;
        if let Some(folder) = folder {
            ears.folder = add_watch(&ears.watch, folder, inside).ok();
        }
        for path in names.into_iter().chain(folder.filter(|_| ears.folder.is_none())) {
            // One folder can wait for two things, so it hears the same of both.
            let on_the_way = path.ancestors().zip(path.ancestors().skip(1));
            for (one, parent) in on_the_way {
                if let (Ok(heard), Some(name)) =
                    (add_watch(&ears.watch, parent, changes | itself | WatchFlags::CLOSE_WRITE), one.file_name())
                {
                    ears.awaited.push((heard, name.as_encoded_bytes().to_vec()));
                    break;
                }
            }
        }
        Ok(ears)
    }

    /// Until something counts.
    fn wait(&self) -> io::Result<()> {
        if self.folder.is_none() && self.awaited.is_empty() {
            return Err(Errno::NOENT.into());
        }
        let mut space = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(&self.watch, &mut space);
        loop {
            let event = match reader.next() {
                Ok(event) => event,
                Err(Errno::INTR) => continue,
                Err(error) => return Err(error.into()),
            };
            let gone = ReadFlags::DELETE_SELF | ReadFlags::MOVE_SELF | ReadFlags::UNMOUNT | ReadFlags::QUEUE_OVERFLOW;
            let name = event.file_name().map(|name| name.to_bytes());
            let is_awaited = |(from, awaited): &(i32, Vec<u8>)| *from == event.wd() && name == Some(awaited);
            if event.events().intersects(gone) || self.folder == Some(event.wd()) || self.awaited.iter().any(is_awaited)
            {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::thread;
    use std::time::Duration;

    use super::Ears;
    use crate::icons::testing::Disk;

    /// Whether it hears something after this was done.
    fn hears(ears: Ears, does: impl FnOnce()) -> bool {
        let (tell, told) = channel();
        thread::spawn(move || tell.send(ears.wait().is_ok()));
        does();
        told.recv_timeout(Duration::from_millis(1500)) == Ok(true)
    }

    #[test]
    fn changes_in_the_folder_are_heard() {
        let disk = Disk::new("watch");
        let (folder, names) = (disk.path("a/Desktop"), disk.path("config/user-dirs.dirs"));
        let ears = || Ears::new(Some(&folder), Some(&names)).unwrap();
        // It comes later, and so does the folder around it.
        assert!(hears(ears(), || fs::create_dir(disk.path("a")).unwrap()));
        assert!(hears(ears(), || fs::create_dir(&folder).unwrap()));
        assert!(hears(ears(), || fs::write(folder.join("x"), "").unwrap()));
        assert!(hears(ears(), || fs::rename(folder.join("x"), folder.join("y")).unwrap()));
        assert!(hears(ears(), || fs::remove_file(folder.join("y")).unwrap()));
        fs::create_dir(disk.path("config")).unwrap();
        assert!(hears(ears(), || fs::write(&names, "").unwrap()));
        assert!(hears(ears(), || fs::rename(&folder, disk.path("a/other")).unwrap()));
        assert!(!hears(ears(), || fs::write(disk.path("config/other"), "").unwrap()));
    }

    #[test]
    fn it_ends_when_there_is_nothing_to_hear() {
        let (tell, told) = channel();
        thread::spawn(move || tell.send(Ears::new(None, None).unwrap().wait().is_err()));
        assert_ne!(told.recv_timeout(Duration::from_secs(5)), Err(RecvTimeoutError::Timeout));
    }
}
