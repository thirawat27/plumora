//! Reading what others have written: it can be broken, without an end, or no file at all.

use std::collections::HashSet;
use std::env::{split_paths, var_os};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::OFlags;

/// How deep folders in `applications` can be. Wine makes four for the menus of Windows.
const DEPTH: usize = 8;

/// The text of a file that is not larger than `most`.
pub fn text_of(path: &Path, most: u64) -> Option<String> {
    // Opening some devices already does something.
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    // It can have become a pipe by now, and nobody may write into that.
    let file = OpenOptions::new().read(true).custom_flags(OFlags::NONBLOCK.bits().cast_signed()).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= most).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

/// The files of programs in a folder and in the folders in it, each with its id: `wine/a.desktop` is `wine-a`.
/// `visit` hears of every folder before it is read.
pub fn programs_in(folder: &Path, visit: &mut dyn FnMut(&Path)) -> Vec<(String, PathBuf)> {
    let mut walk = Walk { seen: HashSet::new(), files: Vec::new(), visit };
    walk.enter(folder, "", DEPTH);
    walk.files
}

struct Walk<'a> {
    /// A link can lead back to where it is.
    seen: HashSet<(u64, u64)>,
    files: Vec<(String, PathBuf)>,
    visit: &'a mut dyn FnMut(&Path),
}

impl Walk<'_> {
    fn enter(&mut self, folder: &Path, before: &str, depth: usize) {
        let Ok(about) = fs::metadata(folder) else { return };
        if !about.is_dir() || !self.seen.insert((about.dev(), about.ino())) {
            return;
        }
        (self.visit)(folder);
        let mut entries: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().collect();
        entries.sort_by_key(|it| it.file_name());
        for entry in entries {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if let Some(name) = name.strip_suffix(".desktop") {
                self.files.push((format!("{before}{name}"), entry.path()));
            } else if depth > 0 && entry.file_type().is_ok_and(|it| it.is_dir() || it.is_symlink()) {
                self.enter(&entry.path(), &format!("{before}{name}-"), depth - 1);
            }
        }
    }
}

/// Where a program is that somebody calls by its name or by its place. A place can begin in `folder`.
pub fn find_program(name: &str, folder: &Path) -> Option<PathBuf> {
    let is_program =
        |path: &PathBuf| fs::metadata(path).is_ok_and(|it| it.is_file() && it.permissions().mode() & 0o111 != 0);
    if name.contains('/') {
        return Some(folder.join(name)).filter(is_program);
    }
    let path = var_os("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into());
    split_paths(&path).filter(|_| !name.is_empty()).map(|it| it.join(name)).find(is_program)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn only_files_with_an_end_are_read() {
        let folder = std::env::temp_dir().join(format!("plumora-read-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a");
        fs::write(&file, b"caf\xe9").unwrap();
        assert_eq!(text_of(&file, 4).as_deref(), Some("caf\u{fffd}"));
        assert_eq!(text_of(&file, 3), None);
        for other in ["/dev/zero", "/dev/null", "/", "/no/such/file"] {
            assert_eq!(text_of(Path::new(other), 9), None, "{other}");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn folders_are_in_the_id_and_links_do_not_lead_around() {
        let folder = std::env::temp_dir().join(format!("plumora-walk-{}", std::process::id()));
        fs::create_dir_all(folder.join("wine/My-Tools")).unwrap();
        for file in ["foot.desktop", "wine/a.desktop", "wine/My-Tools/b-c.desktop", "wine/readme.txt"] {
            fs::write(folder.join(file), "").unwrap();
        }
        for name in ["one", "two", "three"] {
            symlink(&folder, folder.join("wine").join(name)).unwrap();
        }
        let mut folders = 0;
        let files = programs_in(&folder, &mut |_| folders += 1);
        let ids: Vec<&str> = files.iter().map(|it| it.0.as_str()).collect();
        assert_eq!(ids, ["foot", "wine-My-Tools-b-c", "wine-a"]);
        assert_eq!(folders, 3);
        assert!(programs_in(&folder.join("foot.desktop"), &mut |_| {}).is_empty());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn programs_are_found_as_a_shell_finds_them() {
        let find = |name: &str| find_program(name, Path::new("/bin")).is_some();
        assert_eq!(["sh", "/bin/sh", "./sh"].map(find), [true; 3]);
        assert_eq!(["no-such-program", "/etc/passwd", "/etc", "", "./no"].map(find), [false; 5]);
    }
}
