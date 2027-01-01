//! What belongs to a file beside what is in it: its rights, its owner, its times and its labels.

use std::ffi::OsStr;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;

use rustix::fs::{
    Gid, Mode, Stat, Timespec, Timestamps, Uid, XattrFlags, fchmod, fchown, fgetxattr, flistxattr, fsetxattr, futimens,
};

/// No system has longer ones.
const LONGEST: usize = 64 * 1024;
/// Everybody may have these rights, and they give no more than they say.
const PLAIN: u32 = 0o777;

/// Gives `to` what `from` has. What a disk cannot keep, such as rights on a stick, is left out: the file is still whole.
pub(crate) fn dress(from: &OwnedFd, to: &OwnedFd, is: &Stat, keeps_owner: bool) {
    labels(from, to, keeps_owner);
    let is_owned = keeps_owner && fchown(to, Some(Uid::from_raw(is.st_uid)), Some(Gid::from_raw(is.st_gid))).is_ok();
    // A program that runs as its owner must not become one that runs as somebody else.
    let rights = if is_owned { is.st_mode & 0o7777 } else { is.st_mode & PLAIN };
    _ = fchmod(to, Mode::from_raw_mode(rights));
    // By its time somebody sees later that it is the same one.
    _ = futimens(to, &times(is));
}

#[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
pub(crate) fn times(is: &Stat) -> Timestamps {
    let time = |seconds, parts| Timespec { tv_sec: seconds, tv_nsec: parts };
    Timestamps {
        last_access: time(is.st_atime as _, is.st_atime_nsec as _),
        last_modification: time(is.st_mtime as _, is.st_mtime_nsec as _),
    }
}

fn labels(from: &OwnedFd, to: &OwnedFd, all: bool) {
    let mut names = vec![0; LONGEST];
    let Ok(long) = flistxattr(from, names.as_mut_slice()) else { return };
    names.truncate(long);
    for name in names.split(|byte| *byte == 0).filter(|name| !name.is_empty()) {
        // Rights for single people go with a file, and what the system has written about it only if it moves.
        let is_own = name.starts_with(b"user.") || name == b"system.posix_acl_access";
        if !(is_own || all) {
            continue;
        }
        let (name, mut value) = (OsStr::from_bytes(name), vec![0; LONGEST]);
        if let Ok(long) = fgetxattr(from, name, value.as_mut_slice()) {
            _ = fsetxattr(to, name, &value[..long], XattrFlags::empty());
        }
    }
}
