//! Something that another program writes into a pipe, at its own pace.

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::time::{Duration, Instant};

use rustix::io::ioctl_fionbio;

/// For another program to send all of it.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub(crate) struct Coming {
    pipe: File,
    bytes: Vec<u8>,
    most: u64,
    until: Instant,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    /// There may be more.
    Waiting,
    /// Half of it would be worse than nothing.
    Failed,
    /// All of it, or as much as was wanted at the most.
    Done(Vec<u8>),
}

impl Coming {
    /// With the end for the other program.
    pub(crate) fn new(most: u64) -> io::Result<(Self, OwnedFd)> {
        let (pipe, end) = io::pipe()?;
        ioctl_fionbio(&pipe, true)?;
        let pipe = OwnedFd::from(pipe).into();
        Ok((Self { pipe, bytes: Vec::new(), most, until: Instant::now() + PATIENCE }, end.into()))
    }

    /// Has something to read when more has come.
    pub(crate) fn pipe(&self) -> BorrowedFd<'_> {
        self.pipe.as_fd()
    }

    pub(crate) fn due(&self) -> Instant {
        self.until
    }

    pub(crate) fn read(&mut self, now: Instant) -> Reading {
        let left = self.most.saturating_sub(self.bytes.len() as u64);
        match (&self.pipe).take(left).read_to_end(&mut self.bytes) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock && now < self.until => Reading::Waiting,
            Err(_) => Reading::Failed,
            Ok(_) => Reading::Done(std::mem::take(&mut self.bytes)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;
    use std::time::{Duration, Instant};

    use super::{Coming, PATIENCE, Reading};

    #[test]
    fn it_comes_in_parts() {
        let now = Instant::now();
        let (mut coming, end) = Coming::new(100).unwrap();
        let mut end = File::from(end);
        assert_eq!(coming.read(now), Reading::Waiting);
        end.write_all("สวัส".as_bytes()).unwrap();
        assert_eq!(coming.read(now), Reading::Waiting, "there may be more");
        end.write_all("ดี".as_bytes()).unwrap();
        drop(end);
        assert_eq!(coming.read(now), Reading::Done("สวัสดี".into()));
    }

    #[test]
    fn a_program_that_never_ends_is_left_alone() {
        let now = Instant::now();
        let (mut coming, end) = Coming::new(100).unwrap();
        let mut end = File::from(end);
        end.write_all(b"half").unwrap();
        assert_eq!(coming.read(now + PATIENCE + Duration::from_secs(1)), Reading::Failed);
        let most = 1 << 20;
        let (mut coming, end) = Coming::new(most).unwrap();
        let mut end = File::from(end);
        let writer = std::thread::spawn(move || while end.write_all(&[b'a'; 1 << 16]).is_ok() {});
        let bytes = loop {
            if let Reading::Done(bytes) = coming.read(now) {
                break bytes;
            }
        };
        assert_eq!(bytes.len() as u64, most);
        drop(coming);
        writer.join().unwrap();
    }
}
