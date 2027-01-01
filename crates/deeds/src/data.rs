//! What is in a file: writing it once more, and reading both to see that they are the same.

use std::io::{self, ErrorKind};
use std::ops::Range;
use std::os::fd::OwnedFd;

use rustix::fs::{Advice, SeekFrom, fadvise, fdatasync, fstat, ftruncate, ioctl_ficlone, seek};
use rustix::io::{Errno, pread, pwrite};

use crate::partner::Step;
use crate::place::size_of;

const PART: usize = 1 << 20;
/// After so much it goes to the disk. Otherwise a slow stick would seem fast, and then stand still at the end.
const AT_ONCE: u64 = 64 << 20;

/// What happens around each part. It can stop the whole, with an error.
pub(crate) trait Steps {
    fn before(&mut self, step: Step) -> io::Result<()>;
    /// So many more bytes are done.
    fn done(&mut self, bytes: u64);
}

/// The parts of a file in which there is something. Between them it is empty and needs no room.
fn full_parts(file: &OwnedFd, size: u64) -> io::Result<Vec<Range<u64>>> {
    let mut parts = Vec::new();
    let mut at = 0;
    while at < size {
        let from = match seek(file, SeekFrom::Data(at)) {
            Ok(from) => from,
            Err(Errno::NXIO) => break,
            // This file system does not say it.
            Err(Errno::INVAL | Errno::NOTSUP | Errno::NOSYS) => return Ok(std::iter::once(0..size).collect()),
            Err(error) => return Err(error.into()),
        };
        let to = seek(file, SeekFrom::Hole(from))?.min(size);
        if to <= from {
            break;
        }
        parts.push(from..to);
        at = to;
    }
    Ok(parts)
}

/// Writes everything of `from` into `to`, which can have a part of it already. Nothing in `to` is trusted: it is read, and
/// written again where it is different.
pub(crate) fn copy(from: &OwnedFd, to: &OwnedFd, steps: &mut dyn Steps) -> io::Result<()> {
    let size = size_of(&fstat(from)?);
    steps.before(Step::Write)?;
    // On some disks both can share what they have until one of them changes.
    if size > 0 && ioctl_ficlone(to, from).is_ok() {
        steps.done(size);
        return Ok(());
    }
    let parts = full_parts(from, size)?;
    let is_full = parts.len() == 1 && parts[0] == (0..size);
    let mut known = size_of(&fstat(to)?).min(size);
    if !is_full {
        // What is empty here must be empty there.
        ftruncate(to, 0)?;
        known = 0;
    }
    let (mut new, mut old) = (vec![0; PART], vec![0; PART]);
    let (mut waiting, mut told) = (0, 0);
    for part in parts {
        let mut at = part.start;
        steps.done(at - told);
        while at < part.end {
            steps.before(Step::Write)?;
            let most = usize::try_from(part.end - at).unwrap_or(PART).min(PART);
            let long = read_all(from, &mut new[..most], at)?;
            if long < most {
                return Err(shorter());
            }
            let is_there = at < known && read_all(to, &mut old[..most], at)? == most && old[..most] == new[..most];
            if !is_there {
                write_all(to, &new[..most], at)?;
                waiting += most as u64;
            }
            at += most as u64;
            steps.done(most as u64);
            if waiting >= AT_ONCE {
                fdatasync(to)?;
                waiting = 0;
            }
        }
        told = at;
    }
    steps.done(size - told);
    ftruncate(to, size)?;
    Ok(())
}

fn shorter() -> io::Error {
    io::Error::new(ErrorKind::UnexpectedEof, "it became shorter while it was read")
}

/// As much as there is, up to the whole of it.
fn read_all(file: &OwnedFd, into: &mut [u8], at: u64) -> io::Result<usize> {
    let mut done = 0;
    while done < into.len() {
        match pread(file, &mut into[done..], at + done as u64) {
            Ok(0) => break,
            Ok(long) => done += long,
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(done)
}

fn write_all(file: &OwnedFd, bytes: &[u8], at: u64) -> io::Result<()> {
    let mut done = 0;
    while done < bytes.len() {
        match pwrite(file, &bytes[done..], at + done as u64) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(long) => done += long,
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Reads both, and the copy from the disk as far as the system lets one. Where both are empty nothing is read.
pub(crate) fn is_same(from: &OwnedFd, copy: &OwnedFd, steps: &mut dyn Steps) -> io::Result<bool> {
    let size = size_of(&fstat(from)?);
    if size != size_of(&fstat(copy)?) {
        return Ok(false);
    }
    // What was written is still in the memory, and that says nothing about the disk.
    _ = fadvise(copy, 0, None, Advice::DontNeed);
    let (mut one, mut other) = (vec![0; PART], vec![0; PART]);
    let mut parts = full_parts(from, size)?;
    parts.extend(full_parts(copy, size)?);
    parts.sort_by_key(|part| (part.start, part.end));
    let mut at = 0;
    for part in parts {
        at = part.start.max(at);
        while at < part.end {
            steps.before(Step::Check)?;
            let most = usize::try_from(part.end - at).unwrap_or(PART).min(PART);
            let long = read_all(from, &mut one[..most], at)?;
            if long < most || read_all(copy, &mut other[..most], at)? < most || one[..most] != other[..most] {
                return Ok(false);
            }
            at += most as u64;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File, OpenOptions};
    use std::io;
    use std::os::fd::OwnedFd;
    use std::os::unix::fs::{FileExt, MetadataExt};
    use std::path::Path;

    use super::{PART, Steps, copy, is_same};
    use crate::partner::Step;

    #[derive(Default)]
    struct Count {
        writes: usize,
        bytes: u64,
        /// It goes wrong before this one.
        ends: Option<usize>,
    }

    impl Steps for Count {
        fn before(&mut self, _: Step) -> io::Result<()> {
            self.writes += 1;
            if self.ends == Some(self.writes) { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) }
        }
        fn done(&mut self, bytes: u64) {
            self.bytes += bytes;
        }
    }

    fn open(path: &Path) -> OwnedFd {
        OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path).unwrap().into()
    }

    #[test]
    fn a_copy_goes_on_where_it_ended_and_trusts_nothing() {
        let folder = std::env::temp_dir().join(format!("plumora-data-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (from, to) = (folder.join("from"), folder.join("to"));
        let bytes: Vec<u8> = (0..3 * PART + 5).map(|at| (at * 7 / 3) as u8).collect();
        fs::write(&from, &bytes).unwrap();
        let mut steps = Count { ends: Some(4), ..Count::default() };
        assert!(copy(&open(&from), &open(&to), &mut steps).is_err());
        // The power went, and a part of it has never come to the disk.
        File::options().write(true).open(&to).unwrap().write_all_at(&[0; 100], 9).unwrap();
        let mut steps = Count::default();
        copy(&open(&from), &open(&to), &mut steps).unwrap();
        assert_eq!((fs::read(&to).unwrap() == bytes, steps.bytes), (true, bytes.len() as u64));
        assert!(is_same(&open(&from), &open(&to), &mut Count::default()).unwrap());
        File::options().write(true).open(&to).unwrap().write_all_at(b"x", 2 * PART as u64).unwrap();
        assert!(!is_same(&open(&from), &open(&to), &mut Count::default()).unwrap());
        // One that was longer before is as long as it should be after it.
        fs::write(&from, b"short").unwrap();
        copy(&open(&from), &open(&to), &mut Count::default()).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"short");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_is_empty_needs_no_room() {
        let folder = std::env::temp_dir().join(format!("plumora-holes-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (from, to) = (folder.join("from"), folder.join("to"));
        let size = 6 << 30;
        let file = File::create(&from).unwrap();
        file.set_len(size).unwrap();
        file.write_all_at(b"in the middle", 3 << 30).unwrap();
        let mut steps = Count::default();
        copy(&open(&from), &open(&to), &mut steps).unwrap();
        let is = fs::metadata(&to).unwrap();
        assert_eq!((is.len(), steps.bytes), (size, size));
        assert!(is.blocks() * 512 < 1 << 20, "{}", is.blocks());
        let mut text = [0; 13];
        File::open(&to).unwrap().read_exact_at(&mut text, 3 << 30).unwrap();
        assert_eq!(&text, b"in the middle");
        assert!(is_same(&open(&from), &open(&to), &mut Count::default()).unwrap());
        // Something where the other one is empty is seen.
        File::options().write(true).open(&to).unwrap().write_all_at(b"x", 5 << 30).unwrap();
        assert!(!is_same(&open(&from), &open(&to), &mut Count::default()).unwrap());
        fs::remove_dir_all(folder).unwrap();
    }
}
