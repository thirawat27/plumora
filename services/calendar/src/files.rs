//! What there is to know of files that others can have written.

use std::fs::{self, DirBuilder, File};
use std::io::{self, Read};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::time::SystemTime;

/// By this it is seen that a file is another one than before.
pub type Look = (u64, Option<SystemTime>, u64);

/// In their order, without those that are hidden.
pub fn names(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let names = files.filter_map(|file| file.file_name().into_string().ok());
    let mut names: Vec<String> = names.filter(|name| !name.starts_with('.')).collect();
    names.sort();
    names
}

pub fn look_of(file: &fs::Metadata) -> Look {
    use std::os::unix::fs::MetadataExt;
    (file.len(), file.modified().ok(), file.ino())
}

pub fn read_file(path: &Path, biggest: u64) -> Result<Vec<u8>, String> {
    let read = || {
        // Not something that never ends, such as a pipe.
        if !fs::metadata(path)?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut bytes = Vec::new();
        File::open(path)?.take(biggest + 1).read_to_end(&mut bytes)?;
        io::Result::Ok(bytes)
    };
    let bytes = read().map_err(|error| error.to_string())?;
    if bytes.len() as u64 > biggest { Err("it is too big".into()) } else { Ok(bytes) }
}

pub fn is_name(uid: &str) -> bool {
    let is_right = |sign: u8| sign.is_ascii_alphanumeric() || b"-_.@".contains(&sign);
    (1..=100).contains(&uid.len()) && !uid.starts_with('.') && uid.bytes().all(is_right)
}

pub fn new_uid() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
/// One that only its owner can open. One that is there stays as it is.
pub fn own_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)
}
