//! Files that are never half written.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes a file so that it is either the old or the new one, also when the power goes, and makes its folder. Where a
/// link stands, the file that it names is written, because some people keep their settings elsewhere.
pub fn write_whole(path: &Path, text: &[u8]) -> io::Result<()> {
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = path.parent().filter(|it| !it.as_os_str().is_empty()).map_or(PathBuf::from("."), PathBuf::from);
    fs::create_dir_all(&folder)?;
    let mut name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_os_string();
    name.push(format!(".new-{}", std::process::id()));
    let new = folder.join(name);
    let written = write(&new, &path, text);
    if written.is_err() {
        // There is nothing more to do about it than to say what went wrong.
        let _ = fs::remove_file(&new);
    }
    written?;
    // The name counts only when the folder is written, too. Not every file system can do that.
    let _ = File::open(&folder).and_then(|folder| folder.sync_all());
    Ok(())
}

fn write(new: &Path, path: &Path, text: &[u8]) -> io::Result<()> {
    let mut file = File::create(new)?;
    if let Ok(old) = fs::metadata(path) {
        file.set_permissions(old.permissions())?;
    }
    file.write_all(text)?;
    file.sync_all()?;
    fs::rename(new, path)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::write_whole;

    #[test]
    fn a_file_is_replaced_where_it_is() {
        let folder = std::env::temp_dir().join(format!("plumora-files-{}", std::process::id()));
        let (real, link) = (folder.join("kept/real"), folder.join("link"));
        write_whole(&real, b"one").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&real, &link).unwrap();
        write_whole(&link, b"two").unwrap();
        assert_eq!(fs::read(&real).unwrap(), b"two");
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read_dir(folder.join("kept")).unwrap().count(), 1);
        assert!(write_whole(&folder.join("kept"), b"a folder is no file").is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }
}
