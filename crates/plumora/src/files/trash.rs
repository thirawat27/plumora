//! The trash as the specification of freedesktop.org has it, so that the file manager shows the same one.

use super::{Step, disk_of, end_of, rename_new};
use crate::desk::written;
use std::ffi::{OsStr, OsString};
use std::fs::DirBuilder;
use std::io::{ErrorKind, Result, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The one in the home folder.
pub fn trash_folder() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let folder = own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(folder.join("Trash"))
}

pub fn has_trash() -> bool {
    let files = trash_folder().and_then(|folder| folder.join("files").read_dir().ok());
    files.is_some_and(|mut files| files.next().is_some())
}

/// Puts one into the trash of its disk. The date is in local time, such as `2026-12-28T10:00:00`.
pub fn put(path: &Path, date: &str) -> Result<Step> {
    let home = trash_folder().ok_or(ErrorKind::NotFound)?;
    put_into(path, date, &home)
}

/// What is on the disk of the home folder goes into this trash.
pub(super) fn put_into(path: &Path, date: &str, home: &Path) -> Result<Step> {
    let disk = disk_of(path)?;
    let parent = path.parent().ok_or(ErrorKind::InvalidInput)?.canonicalize()?;
    let real = parent.join(path.file_name().ok_or(ErrorKind::InvalidInput)?);
    make_private(home)?;
    if home.metadata()?.dev() == disk {
        return put_there(path, date, home, &real);
    }
    let top = parent
        .ancestors()
        .take_while(|folder| folder.metadata().is_ok_and(|data| data.dev() == disk))
        .last()
        .ok_or(ErrorKind::CrossesDevices)?;
    let trash = trash_of_disk(top)?;
    put_there(path, date, &trash, real.strip_prefix(top).unwrap_or(&real))
}

/// The one for this person at the top of another disk. Where everybody can write, such as in `/tmp`, somebody
/// else could have made it to see what comes.
pub(super) fn trash_of_disk(top: &Path) -> Result<PathBuf> {
    let person = rustix::process::getuid().as_raw();
    let owners = [person, 0, top.metadata()?.uid()];
    let is_safe = |folder: &Path| folder.metadata().is_ok_and(|data| owners.contains(&data.uid()));
    let shared = top.join(".Trash");
    // It must be a folder in which nobody can touch the files of others.
    if shared.symlink_metadata().is_ok_and(|data| data.is_dir() && data.permissions().mode() & 0o1000 != 0) {
        let own = shared.join(person.to_string());
        if make_private(&own).is_ok() && is_safe(&own) {
            return Ok(own);
        }
    }
    let own = top.join(format!(".Trash-{person}"));
    make_private(&own)?;
    if is_safe(&own) { Ok(own) } else { Err(ErrorKind::PermissionDenied.into()) }
}

fn make_private(folder: &Path) -> Result<()> {
    match folder.symlink_metadata() {
        Ok(data) if data.is_dir() => Ok(()),
        // Somebody else could have put a link there.
        Ok(_) if folder.metadata().is_ok_and(|data| data.is_dir() && is_own(&data)) => Ok(()),
        Ok(_) => Err(ErrorKind::NotADirectory.into()),
        Err(_) => DirBuilder::new().recursive(true).mode(0o700).create(folder),
    }
}

fn is_own(data: &std::fs::Metadata) -> bool {
    data.uid() == rustix::process::getuid().as_raw()
}

fn put_there(path: &Path, date: &str, trash: &Path, was: &Path) -> Result<Step> {
    let (files, notes) = (trash.join("files"), trash.join("info"));
    make_private(&files)?;
    make_private(&notes)?;
    let name = path.file_name().unwrap_or_default();
    let text = format!("[Trash Info]\nPath={}\nDeletionDate={date}\n", written(was));
    for number in 1_u32.. {
        let name = numbered(name, number);
        let mut note = name.clone();
        note.push(".trashinfo");
        let (to, note) = (files.join(name), notes.join(note));
        // The note comes first: with it the name is ours.
        match std::fs::File::create_new(&note) {
            Ok(mut file) => {
                let moved = file.write_all(text.as_bytes()).and_then(|()| rename_new(path, &to));
                match moved {
                    Ok(()) => return Ok(Step::Trashed { from: path.to_path_buf(), to, note }),
                    Err(error) => {
                        _ = std::fs::remove_file(&note);
                        // One without a note, which some program has left.
                        if error.kind() != ErrorKind::AlreadyExists {
                            return Err(error);
                        }
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// `a.txt`, then `a.2.txt`. The end of the note must find room after it.
fn numbered(name: &OsStr, number: u32) -> OsString {
    let name = name.as_bytes();
    let (begin, end) = name.split_at(end_of(name, false));
    let number = if number == 1 { String::new() } else { format!(".{number}") };
    let most = super::LONGEST - ".trashinfo".len() - number.len() - end.len();
    OsString::from_vec([super::cut(begin, most), number.as_bytes(), end].concat())
}
