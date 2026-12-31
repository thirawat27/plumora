//! The picture of whoever uses the desktop. It is a small file in the home folder, where the locked screens and most
//! other programs look for it, and the accounts service gets it for the login.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use plumora_base::write_whole;
use plumora_look::portrait;
use plumora_look::programs::home;
use zbus::Connection;

use crate::people::set_picture;

/// The accounts service takes no file of more than a megabyte, and with this one has at most 0.6.
const SIDE: u32 = 384;

pub fn place() -> PathBuf {
    home().join(".face")
}

/// The picture that was chosen, cut to a square. Nothing when it is none.
pub fn cut(path: &str) -> Option<Vec<u8>> {
    let path = path.strip_prefix("~/").map_or_else(|| PathBuf::from(path), |rest| home().join(rest));
    portrait(&path, SIDE)
}

/// `person` is where the accounts service has them.
pub fn keep(connection: &Connection, person: &str, png: &[u8]) -> zbus::Result<()> {
    let place = place();
    put(&place, Some(png))?;
    set_picture(connection, person, &place.to_string_lossy())
}

pub fn remove(connection: &Connection, person: &str) -> zbus::Result<()> {
    put(&place(), None)?;
    set_picture(connection, person, "")
}

/// It can be a link to a photo of somebody, which has to stay as it is.
fn put(place: &Path, png: Option<&[u8]>) -> std::io::Result<()> {
    match fs::remove_file(place) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    png.map_or(Ok(()), |png| write_whole(place, png))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::put;

    #[test]
    fn the_photo_behind_a_link_stays() {
        let folder = std::env::temp_dir().join(format!("plumora-face-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (photo, face) = (folder.join("photo"), folder.join(".face"));
        fs::write(&photo, "sea").unwrap();
        symlink(&photo, &face).unwrap();
        put(&face, Some(b"small")).unwrap();
        assert_eq!((fs::read(&photo).unwrap(), fs::read(&face).unwrap()), (b"sea".into(), b"small".into()));
        put(&face, None).unwrap();
        put(&face, None).unwrap();
        assert!(!face.exists() && photo.exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
