//! Hears when something in a folder changes.

use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;

use rustix::fs::inotify::{CreateFlags, ReadFlags, Reader, WatchFlags, add_watch, init};
use rustix::io::Errno;

/// Hears the next change of a folder, of a file that names it, and of what is on the way to them.
pub struct Ears {
    watch: OwnedFd,
    /// Something in the folder itself.
    folder: Option<i32>,
    /// These only count in the folders beside them.
    awaited: Vec<(i32, Vec<u8>)>,
}

impl Ears {
    pub fn new(folder: Option<&Path>, names: Option<&Path>) -> io::Result<Self> {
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

    /// Has something to read when [`wait`](Self::wait) may be over.
    pub fn bell(&self) -> BorrowedFd<'_> {
        self.watch.as_fd()
    }

    /// Until something counts.
    pub fn wait(&self) -> io::Result<()> {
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
    use crate::testing::Disk;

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
