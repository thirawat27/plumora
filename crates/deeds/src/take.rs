//! Takes originals away whose copies are safe. Only what was copied goes, and only if it is still the same.

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, unlinkat};
use rustix::io::Errno;

use crate::place::{Folder, Stamp, is_folder};

/// Something whose copy is there, with what of its content was copied.
#[derive(Debug)]
pub(crate) struct Copied {
    pub(crate) name: OsString,
    pub(crate) stamp: Stamp,
    /// Of a folder.
    pub(crate) inside: Option<Vec<Copied>>,
}

pub(crate) type Before<'a> = &'a mut dyn FnMut(&Path) -> io::Result<()>;

/// Takes it out of its folder, and says what had to stay.
pub(crate) fn take(from: &Folder, what: &Copied, before: Before<'_>, failed: &mut Vec<(PathBuf, io::Error)>) {
    if let Err(error) = take_one(from, what, before, failed)
        // Somebody has taken it already.
        && error.kind() != ErrorKind::NotFound
    {
        failed.push((from.path.join(&what.name), error));
    }
}

fn take_one(
    from: &Folder,
    what: &Copied,
    before: Before<'_>,
    failed: &mut Vec<(PathBuf, io::Error)>,
) -> io::Result<()> {
    let path = from.path.join(&what.name);
    let is = from.stat(&what.name)?;
    let Some(inside) = &what.inside else {
        if !what.stamp.is_still(&is) {
            return Err(io::Error::new(ErrorKind::ResourceBusy, "it was changed after it was copied"));
        }
        before(&path)?;
        return Ok(unlinkat(&from.fd, &what.name, AtFlags::empty())?);
    };
    if !is_folder(&is) || !what.stamp.is_same_one(&is) {
        return Err(io::Error::new(ErrorKind::ResourceBusy, "something else is there now"));
    }
    let folder = from.enter(&what.name)?;
    inside.iter().for_each(|one| take(&folder, one, before, failed));
    before(&path)?;
    match unlinkat(&from.fd, &what.name, AtFlags::REMOVEDIR) {
        // What was left out, or came later, is still in it.
        Ok(()) | Err(Errno::NOTEMPTY | Errno::EXIST) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
