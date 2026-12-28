//! Files that a full disk, or a computer that goes off, must not leave empty.

use std::fs::{self, File};
use std::io::{ErrorKind, Result, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Writes a file in one step: whoever reads it finds what was there or what is new, and never a half. A link
/// stays, and so do the rights of the file. If nothing is new, nothing is written: the disk takes its time.
pub fn write_whole(path: &Path, contents: &[u8]) -> Result<()> {
    let place = fs::canonicalize(path).unwrap_or(path.to_path_buf());
    if fs::read(&place).is_ok_and(|there| there == contents) {
        return Ok(());
    }
    let mut name = std::ffi::OsString::from(".");
    name.push(place.file_name().unwrap_or_default());
    name.push(".new");
    let new = place.with_file_name(name);
    let mut file = alone(&new)?;
    let written = (|| {
        // Before there is anything in it that not everybody may read.
        if let Ok(data) = fs::metadata(&place) {
            file.set_permissions(data.permissions())?;
        }
        file.write_all(contents)?;
        // Else the new name can be on the disk before what is in it, and the power goes in between.
        file.sync_all()?;
        fs::rename(&new, &place)
    })();
    if written.is_err() {
        _ = fs::remove_file(&new);
    }
    written
}

/// An empty file that nobody else writes at the same time. Another one of us that has it gives it its name when
/// it is done, and then it is no longer the one with this name.
fn alone(path: &Path) -> Result<File> {
    loop {
        let file = File::options().write(true).create(true).truncate(false).open(path)?;
        // A disk on another computer may not know this. Then it is as good as it can be.
        _ = file.lock();
        let number = |data: fs::Metadata| (data.dev(), data.ino());
        if fs::metadata(path).is_ok_and(|there| file.metadata().is_ok_and(|own| number(own) == number(there)))
        {
            file.set_len(0)?;
            return Ok(file);
        }
    }
}

/// The text of a file, and an empty one if there is none. Anything else that cannot be read is an error: it
/// is not empty, and must not be written over.
pub fn text_of(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        text => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn a_file_changes_in_one_step() {
        let folder = std::env::temp_dir().join(format!("undora-whole-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (file, link) = (folder.join("own"), folder.join("link"));
        write_whole(&file, b"one").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        symlink("own", &link).unwrap();
        write_whole(&link, b"two").unwrap();
        assert_eq!(text_of(&file).unwrap(), "two");
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);

        // What is there already is not written again.
        let number = || fs::metadata(&file).unwrap().ino();
        let before = number();
        write_whole(&file, b"two").unwrap();
        assert_eq!(number(), before);

        // Where nothing can be written, the old one stays and nothing is left over.
        fs::create_dir(folder.join(".own.new")).unwrap();
        assert!(write_whole(&file, b"three").is_err());
        assert_eq!(text_of(&file).unwrap(), "two");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn two_at_once_leave_one_of_them_whole() {
        let folder = std::env::temp_dir().join(format!("undora-both-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("own");
        write_whole(&file, &[b'c'; 9]).unwrap();
        let write = |letter: u8, size: usize| {
            let file = file.clone();
            move || (0..200).for_each(|more| write_whole(&file, &vec![letter; size + more]).unwrap())
        };
        std::thread::scope(|scope| {
            let writers = [scope.spawn(write(b'a', 300_000)), scope.spawn(write(b'b', 90_000))];
            while !writers.iter().all(|writer| writer.is_finished()) {
                let there = fs::read(&file).unwrap();
                let least = if there[0] == b'a' { 300_000 } else { 9 };
                assert!(there.len() >= least && there.iter().all(|letter| *letter == there[0]));
            }
        });
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_cannot_be_read_is_not_empty() {
        let file = std::env::temp_dir().join(format!("undora-text-{}", std::process::id()));
        assert_eq!(text_of(&file).unwrap(), "");
        fs::write(&file, b"/* \xe9 */").unwrap();
        assert!(text_of(&file).is_err());
        fs::remove_file(file).unwrap();
    }
}
