//! Where the pictures are: files that others can show, in a folder that lies in the memory of the computer.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Of a file that is PNG, which begins with these and its size.
const START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
/// No side of a picture is longer.
const LONGEST: u32 = 32_768;

pub struct Shelf(PathBuf);

impl Shelf {
    /// Whatever was there before is from a daemon that did not end well.
    pub fn new(folder: PathBuf) -> Self {
        let _ = fs::remove_dir_all(&folder);
        Self(folder)
    }

    pub fn place(&self, number: u32) -> PathBuf {
        self.0.join(format!("{number}.png"))
    }

    pub fn put(&self, number: u32, bytes: &[u8]) -> io::Result<PathBuf> {
        DirBuilder::new().recursive(true).mode(0o700).create(&self.0)?;
        let place = self.place(number);
        let written = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&place);
        if let Err(error) = written.and_then(|mut file| file.write_all(bytes)) {
            self.drop(number);
            return Err(error);
        }
        Ok(place)
    }

    pub fn read(place: &Path) -> Option<Arc<[u8]>> {
        fs::read(place).ok().map(Into::into)
    }

    pub fn drop(&self, number: u32) {
        let _ = fs::remove_file(self.place(number));
    }
}

/// How wide and how high a picture is.
pub fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    let sides = bytes.strip_prefix(START)?;
    let side = |from: usize| Some(u32::from_be_bytes(sides.get(from..from + 4)?.try_into().ok()?));
    Some((side(0)?, side(4)?)).filter(|(wide, high)| [wide, high].iter().all(|it| (1..=LONGEST).contains(*it)))
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, START, size};

    #[test]
    fn a_picture_says_its_size() {
        let picture = |wide: u32, high: u32| [START, &wide.to_be_bytes(), &high.to_be_bytes(), b"rest"].concat();
        assert_eq!(size(&picture(800, 600)), Some((800, 600)));
        assert_eq!((size(&picture(0, 600)), size(&picture(8, LONGEST + 1))), (None, None));
        assert_eq!((size(START), size(b"GIF89a")), (None, None));
    }
}
