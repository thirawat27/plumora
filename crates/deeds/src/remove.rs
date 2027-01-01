//! Removes files and folders for good. It never leaves the folder through a link, and never goes on to another disk.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use plumora_files::Trashed;
use rustix::fs::{AtFlags, Mode, Stat, fchmod, unlinkat};
use rustix::io::Errno;
use rustix::process::geteuid;

use crate::partner::Control;
use crate::place::{Folder, is_folder};

struct Level {
    folder: Folder,
    /// In the folder above.
    name: OsString,
    names: Vec<OsString>,
}

/// Says what could not go, and calls `gone` with each thing that has gone.
pub fn remove(path: &Path, control: &Control, gone: &mut dyn FnMut(&Path)) -> Vec<(PathBuf, io::Error)> {
    let mut failed = Vec::new();
    let begun = path.file_name().ok_or_else(|| ErrorKind::InvalidInput.into()).and_then(|name| {
        let above = Folder::open(path.parent().unwrap_or(Path::new("/")))?;
        let is = above.stat(name)?;
        Ok((above, name, is))
    });
    match begun {
        Ok((above, name, is)) => remove_in(above, name, &is, control, gone, &mut failed),
        Err(error) => failed.push((path.to_path_buf(), error)),
    }
    failed
}

fn remove_in(
    above: Folder,
    name: &OsStr,
    is: &Stat,
    control: &Control,
    gone: &mut dyn FnMut(&Path),
    failed: &mut Vec<(PathBuf, io::Error)>,
) {
    let disk = match above.own() {
        Ok(own) => own.st_dev,
        Err(error) => return failed.push((above.path.join(name), error)),
    };
    let first = above.path.join(name);
    let mut levels: Vec<Level> = Vec::new();
    let enter = |folder: &Folder, name: &OsStr, is: &Stat| -> io::Result<Level> {
        if is.st_dev != disk {
            return Err(io::Error::new(ErrorKind::CrossesDevices, "another disk is there"));
        }
        let folder = open_wide(folder, name)?;
        // Somebody can have put another one there.
        if folder.own()?.st_ino != is.st_ino {
            return Err(ErrorKind::ResourceBusy.into());
        }
        Ok(Level { names: folder.names()?, folder, name: name.to_os_string() })
    };
    if !is_folder(is) {
        match drop_name(&above, name, AtFlags::empty()) {
            Ok(()) => gone(&first),
            Err(error) => failed.push((first, error)),
        }
        return;
    }
    match enter(&above, name, is) {
        Ok(level) => levels.push(level),
        Err(error) => return failed.push((first, error)),
    }
    while let Some(level) = levels.last_mut() {
        if !control.passes() {
            return;
        }
        let Some(name) = level.names.pop() else {
            let Some(done) = levels.pop() else { return };
            let folder = levels.last().map_or(&above, |level| &level.folder);
            match drop_name(folder, &done.name, AtFlags::REMOVEDIR) {
                Ok(()) => gone(&done.folder.path),
                // It was said already what stays in it.
                Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty && !failed.is_empty() => {}
                Err(error) => failed.push((done.folder.path, error)),
            }
            continue;
        };
        let path = level.folder.path.join(&name);
        let next = level.folder.stat(&name).and_then(|is| {
            if is_folder(&is) {
                return enter(&level.folder, &name, &is).map(Some);
            }
            drop_name(&level.folder, &name, AtFlags::empty()).map(|()| None)
        });
        match next {
            Ok(Some(next)) => levels.push(next),
            Ok(None) => gone(&path),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => failed.push((path, error)),
        }
    }
}

/// Opens a folder, also one of this person that nobody may read.
fn open_wide(folder: &Folder, name: &OsStr) -> io::Result<Folder> {
    match folder.enter(name) {
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            let flags = rustix::fs::OFlags::PATH | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::CLOEXEC;
            let held = rustix::fs::openat(&folder.fd, name, flags, Mode::empty())?;
            let is = rustix::fs::fstat(&held)?;
            if !is_folder(&is) || is.st_uid != geteuid().as_raw() {
                return Err(error);
            }
            // What is held cannot be changed itself, but under this name it can, whatever happens in the folder.
            let own = format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&held));
            rustix::fs::chmod(own, Mode::RWXU)?;
            folder.enter(name)
        }
        other => other,
    }
}

fn drop_name(folder: &Folder, name: &OsStr, how: AtFlags) -> io::Result<()> {
    match unlinkat(&folder.fd, name, how) {
        Ok(()) => Ok(()),
        // A folder of this person in which nobody may write, such as from an archive.
        Err(Errno::ACCESS) => {
            let own = folder.own()?;
            if own.st_uid != geteuid().as_raw() || own.st_mode & 0o300 == 0o300 {
                return Err(Errno::ACCESS.into());
            }
            fchmod(&folder.fd, Mode::from_raw_mode(own.st_mode & 0o7777) | Mode::RWXU)?;
            Ok(unlinkat(&folder.fd, name, how)?)
        }
        Err(error) => Err(error.into()),
    }
}

/// Takes what lies in the trash away for good, and its note once all of it has gone.
pub fn throw_away(what: &Trashed, control: &Control, tell: &mut dyn FnMut(&Path)) -> Vec<(PathBuf, io::Error)> {
    let mut failed = remove(what.file(), control, tell);
    if failed.is_empty() && fs::symlink_metadata(what.file()).is_err() {
        failed.extend(what.forget().err().map(|error| (what.from.clone(), error)));
    }
    failed
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use super::remove;
    use crate::partner::Control;

    fn disk(name: &str) -> PathBuf {
        let top = std::env::temp_dir().join(format!("plumora-remove-{}-{name}", std::process::id()));
        fs::create_dir_all(&top).unwrap();
        top
    }

    fn gone(path: &Path) -> (usize, usize) {
        let mut count = 0;
        let failed = remove(path, &Control::default(), &mut |_| count += 1);
        (count, failed.len())
    }

    #[test]
    fn what_a_link_names_stays() {
        let top = disk("links");
        for name in ["kept/inner", "tree/a/b"] {
            fs::create_dir_all(top.join(name)).unwrap();
        }
        fs::write(top.join("kept/inner/file"), "precious").unwrap();
        fs::write(top.join("tree/a/b/file"), "x").unwrap();
        symlink(top.join("kept"), top.join("tree/a/link")).unwrap();
        symlink("../../kept/inner/file", top.join("tree/a/file")).unwrap();
        fs::set_permissions(top.join("tree/a/b"), Permissions::from_mode(0o0)).unwrap();
        fs::set_permissions(top.join("tree/a"), Permissions::from_mode(0o500)).unwrap();
        assert_eq!(gone(&top.join("tree")), (6, 0));
        assert_eq!(fs::read_to_string(top.join("kept/inner/file")).unwrap(), "precious");
        symlink(top.join("kept"), top.join("only")).unwrap();
        assert_eq!(gone(&top.join("only")), (1, 0));
        assert!(top.join("kept/inner/file").exists());
        assert_eq!(gone(&top.join("nothing")), (0, 1));
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn a_deep_tree_goes_too() {
        let top = disk("deep");
        let mut inner = crate::place::Folder::open(&top).unwrap();
        // Longer than any path can be.
        for _ in 0..700 {
            rustix::fs::mkdirat(&inner.fd, "deeper", rustix::fs::Mode::RWXU).unwrap();
            inner = inner.enter("deeper".as_ref()).unwrap();
        }
        assert_eq!(gone(&top), (701, 0));
        assert!(!top.exists());
    }
}
