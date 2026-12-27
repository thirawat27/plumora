//! Hears when a device is plugged in or pulled out. The kernel keeps a file for each one on the USB.

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::inotify::{self, ReadFlags, WatchFlags};
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "/dev/bus/usb";

/// A hub brings several devices, and one that wakes up goes and comes again: only what is so after this
/// time counts.
const REST: Timespec = Timespec { tv_sec: 0, tv_nsec: 700_000_000 };

/// Tells whether something has come (`true`) or gone, for as long as somebody wants to hear it. This
/// blocks, and belongs into a thread of its own.
pub fn follow(folder: &Path, tell: impl Fn(bool) -> bool) -> std::io::Result<()> {
    let changes = inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
    let on = WatchFlags::CREATE | WatchFlags::DELETE;
    let watch = |folder: PathBuf| _ = inotify::add_watch(&changes, folder, on | WatchFlags::ONLYDIR);
    inotify::add_watch(&changes, folder, on | WatchFlags::ONLYDIR)?;
    folder.read_dir()?.flatten().for_each(|bus| watch(bus.path()));
    let mut place = [MaybeUninit::uninit(); 4096];
    loop {
        let wait = |longest: Option<&Timespec>| poll(&mut [PollFd::new(&changes, PollFlags::IN)], longest);
        wait(None)?;
        let mut count = 0;
        // Until nothing has happened for a while.
        while wait(Some(&REST))? > 0 {
            let mut news = inotify::Reader::new(&changes, &mut place);
            while let Ok(event) = news.next() {
                let is_new = event.events().contains(ReadFlags::CREATE);
                if event.events().contains(ReadFlags::ISDIR) {
                    // Another bus, such as in a dock.
                    if let (true, Some(Ok(name))) = (is_new, event.file_name().map(|name| name.to_str())) {
                        watch(folder.join(name));
                    }
                } else if event.events().intersects(ReadFlags::CREATE | ReadFlags::DELETE) {
                    count += if is_new { 1 } else { -1 };
                }
            }
        }
        if count != 0 && !tell(count > 0) {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn what_comes_and_goes_is_told_once() {
        let folder = std::env::temp_dir().join(format!("undora-usb-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("001")).unwrap();
        let (sender, heard) = channel();
        let own = folder.clone();
        std::thread::spawn(move || follow(&own, |is_new| sender.send(is_new).is_ok()));
        std::thread::sleep(Duration::from_millis(200));
        let next = || heard.recv_timeout(Duration::from_secs(3)).ok();
        // A hub with a mouse and a disk.
        ["001/002", "001/003", "001/004"]
            .iter()
            .for_each(|name| std::fs::write(folder.join(name), "").unwrap());
        assert_eq!(next(), Some(true));
        // One that only wakes up has a new number.
        std::fs::remove_file(folder.join("001/002")).unwrap();
        std::fs::write(folder.join("001/005"), "").unwrap();
        std::thread::sleep(Duration::from_millis(1000));
        std::fs::remove_file(folder.join("001/003")).unwrap();
        assert_eq!(next(), Some(false));
        assert_eq!(heard.recv_timeout(Duration::from_millis(900)).ok(), None);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(follow(&folder, |_| true).is_err());
    }
}
