//! What was copied before, one file for each. The last of it is in the cache, where the oldest goes when there is too
//! much, and what the person wants to have for longer is with their data.

use crate::folders;
use crate::notices::Small;
use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, ErrorKind, Read};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// So much of a text is shown.
const SHOWN: usize = 100;
/// Nobody keeps more of them by hand.
const MOST_KEPT: usize = 100;
/// So many are remembered by themselves, and together they have so many bytes at most.
const MOST: usize = 200;
const MOST_BYTES: u64 = 128 << 20;
const LARGEST: usize = 8 << 20;
/// What the list shows of one is known from its beginning.
const BEGINNING: u64 = 64 << 10;

/// Where one of them is.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Place {
    /// The name of its file in the cache.
    Lately(String),
    /// The name of its file with the data of the person.
    Kept(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Text(String),
    /// What is known of a picture, such as `1920 × 1080 · png · 2 MiB`.
    Picture(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub place: Place,
    pub what: What,
}

impl Clip {
    pub fn is_kept(&self) -> bool {
        matches!(self.place, Place::Kept(_))
    }

    pub fn text(&self) -> &str {
        let (What::Text(text) | What::Picture(text)) = &self.what;
        text
    }
}

/// Where the kept ones are.
fn folder() -> Option<PathBuf> {
    Some(folders::data()?.join("plumora/copied"))
}

/// Where the last ones are.
fn cache() -> Option<PathBuf> {
    Some(folders::cache()?.join("plumora/copied"))
}

/// Everything, the kept ones first and then the newest.
pub fn all() -> Vec<Clip> {
    let read = |folder: Option<PathBuf>| folder.map(|folder| files_in(&folder)).unwrap_or_default();
    let (mut kept, mut lately) = (read(folder()), read(cache()));
    kept.truncate(MOST_KEPT);
    // A kept one that was copied again is there already.
    lately.retain(|new| kept.iter().all(|old| old.name != new.name));
    let kept = kept.into_iter().map(|file| (file.path, Place::Kept(file.name)));
    let lately = lately.into_iter().take(MOST).map(|file| (file.path, Place::Lately(file.name)));
    kept.chain(lately)
        .filter_map(|(path, place)| {
            let what = what_begins(&path)?;
            // An empty line has nothing to choose by.
            (!matches!(&what, What::Text(text) if text.is_empty())).then_some(Clip { place, what })
        })
        .collect()
}

struct OwnFile {
    path: PathBuf,
    name: String,
    size: u64,
    time: SystemTime,
}

/// Our files in a folder, the newest first.
fn files_in(folder: &Path) -> Vec<OwnFile> {
    let Ok(entries) = folder.read_dir() else { return Vec::new() };
    let mut files: Vec<OwnFile> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok().filter(|name| is_name(name))?;
            let data = entry.metadata().ok().filter(|data| data.is_file())?;
            Some(OwnFile { path: entry.path(), name, size: data.len(), time: data.modified().ok()? })
        })
        .collect();
    files.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.name.cmp(&b.name)));
    files
}

fn what_begins(path: &Path) -> Option<What> {
    let file = fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let mut beginning = Vec::new();
    file.take(BEGINNING).read_to_end(&mut beginning).ok()?;
    Some(what_is(&beginning, size))
}

/// Remembers what was copied just now and comes in here. `state` is what `wl-paste` says of it.
pub fn remember(mut from: impl Read, state: Option<&str>) -> Result<(), String> {
    let folder = cache().ok_or("there is no home folder")?;
    match state {
        Some("sensitive" | "nil") => return Ok(()),
        // Its program takes back what it had put there.
        Some("clear") => {
            return files_in(&folder).first().map_or(Ok(()), |last| gone(fs::remove_file(&last.path)));
        }
        _ => {}
    }
    let mut contents = Vec::new();
    from.by_ref().take(LARGEST as u64 + 1).read_to_end(&mut contents).map_err(|error| error.to_string())?;
    if contents.len() > LARGEST || contents.trim_ascii().is_empty() {
        return Ok(());
    }
    remember_in(&folder, &contents)
}

/// It is the newest then, also if it was there before. The oldest make room.
fn remember_in(folder: &Path, contents: &[u8]) -> Result<(), String> {
    let file = keep_in(folder, contents)?;
    let now =
        fs::File::options().append(true).open(&file).and_then(|file| file.set_modified(SystemTime::now()));
    now.map_err(|error| format!("{}: {error}", file.display()))?;
    let mut bytes = 0;
    for (index, file) in files_in(folder).into_iter().enumerate() {
        bytes += file.size;
        if index >= MOST || bytes > MOST_BYTES {
            gone(fs::remove_file(&file.path))?;
        }
    }
    Ok(())
}

/// Two of us can take the same one away.
fn gone(removed: std::io::Result<()>) -> Result<(), String> {
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

fn read_file(path: &Path) -> Option<Vec<u8>> {
    let mut contents = Vec::new();
    fs::File::open(path).ok()?.take(LARGEST as u64 + 1).read_to_end(&mut contents).ok()?;
    (contents.len() <= LARGEST).then_some(contents)
}

/// What stands for it in the list. `contents` can be only the beginning of its `size` bytes.
fn what_is(contents: &[u8], size: u64) -> What {
    if let Some(kind) = kind_of(contents) {
        let sides = png::Decoder::new(Cursor::new(contents))
            .read_info()
            .map(|reader| format!("{} × {} · ", reader.info().width, reader.info().height));
        let size = match size {
            size @ 0..1024 => format!("{size} B"),
            size @ 1024..1_048_576 => format!("{} KiB", size / 1024),
            size => format!("{} MiB", size / 1_048_576),
        };
        return What::Picture(format!("{}{kind} · {size}", sides.unwrap_or_default()));
    }
    let text = String::from_utf8_lossy(contents);
    // Only the beginning is looked at: a text can be very long.
    let words = text.split_whitespace().take(SHOWN).collect::<Vec<_>>().join(" ");
    What::Text(match words.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}…", &words[..end]),
        None => words,
    })
}

/// The kind of a picture, by how its file begins.
fn kind_of(contents: &[u8]) -> Option<&'static str> {
    match contents {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

/// All of it, as it was copied.
fn contents(place: &Place) -> Result<Vec<u8>, String> {
    let file = file(place)?;
    read_file(&file).ok_or_else(|| format!("{} cannot be read", file.display()))
}

/// Copies it again.
pub fn copy(place: &Place) -> Result<(), String> {
    let contents = contents(place)?;
    let kind = kind_of(&contents)
        .map_or_else(|| "text/plain;charset=utf-8".to_string(), |kind| format!("image/{kind}"));
    undora_shared::run::copy(&kind, &contents)
}

/// A small picture of it.
pub fn small(place: &Place) -> Option<Small> {
    let contents = contents(place).ok()?;
    (kind_of(&contents) == Some("png")).then(|| Small::from_png(contents)).flatten()
}

/// Keeps it until the person takes it away.
pub fn keep(place: &Place) -> Result<(), String> {
    let Place::Lately(_) = place else { return Ok(()) };
    keep_in(&folder().ok_or("there is no home folder")?, &contents(place)?)?;
    remove(place)
}

/// What was copied can be a secret, so that nobody else may read it. Tells where it is.
fn keep_in(folder: &Path, contents: &[u8]) -> Result<PathBuf, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(failed)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).map_err(failed)?;
    let file = folder.join(name_for(contents));
    // What is written then has the rights of the file that is there.
    fs::OpenOptions::new().append(true).create(true).mode(0o600).open(&file).map_err(failed)?;
    undora_shared::files::write_whole(&file, contents).map_err(failed)?;
    Ok(file)
}

/// It is one of many again.
pub fn let_go(place: &Place) -> Result<(), String> {
    let Place::Kept(_) = place else { return Ok(()) };
    // It goes only when it is back there.
    remember_in(&cache().ok_or("there is no home folder")?, &contents(place)?)?;
    remove(place)
}

/// Takes it away for good.
pub fn remove(place: &Place) -> Result<(), String> {
    gone(fs::remove_file(file(place)?))
}

/// Forgets what was copied lately. With `kept` also what the person wanted to have for longer.
pub fn forget(kept: bool) -> Result<(), String> {
    for folder in [cache(), folder().filter(|_| kept)].into_iter().flatten() {
        for file in files_in(&folder) {
            gone(fs::remove_file(&file.path))?;
        }
    }
    // Up to 0.3 another program remembered it, and what that has is not to stay behind.
    folders::cache().map_or(Ok(()), |cache| gone(fs::remove_file(cache.join("cliphist/db"))))
}

fn file(place: &Place) -> Result<PathBuf, String> {
    let (folder, name) = match place {
        Place::Lately(name) => (cache(), name),
        Place::Kept(name) => (folder(), name),
    };
    Ok(folder.filter(|_| is_name(name)).ok_or("there is no such file")?.join(name))
}

/// Only files that we have made: sixteen digits.
fn is_name(name: impl AsRef<OsStr>) -> bool {
    let name = name.as_ref().as_encoded_bytes();
    name.len() == 16 && name.iter().all(|letter| matches!(letter, b'0'..=b'9' | b'a'..=b'f'))
}

/// The same contents have the same name, so that they are there only once. This is FNV-1a.
fn name_for(contents: &[u8]) -> String {
    let mix = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3);
    format!("{:016x}", contents.iter().fold(0xCBF2_9CE4_8422_2325, mix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_texts_and_pictures() {
        let what_is = |contents: &[u8]| super::what_is(contents, contents.len() as u64);
        assert_eq!(what_is(b" a\n\tb  c "), What::Text("a b c".into()));
        let long = "ก".repeat(150);
        assert_eq!(what_is(long.as_bytes()), What::Text(format!("{}…", "ก".repeat(100))));
        assert_eq!(what_is(b"\xFF\xD8\xFF rest"), What::Picture("jpeg · 8 B".into()));
        let mut file = Vec::new();
        png::Encoder::new(&mut file, 3, 2).write_header().unwrap().write_image_data(&[0; 6]).unwrap();
        assert!(matches!(what_is(&file), What::Picture(text) if text.starts_with("3 × 2 · png · ")));
        // Only its beginning was read.
        assert_eq!(super::what_is(&file, 2 << 20), What::Picture("3 × 2 · png · 2 MiB".into()));
    }

    fn a_folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("undora-{name}-{}", std::process::id()))
    }

    #[test]
    fn what_is_kept_is_there_once_and_for_nobody_else() {
        let folder = a_folder("copied");
        for text in ["one", "two", "one"] {
            keep_in(&folder, text.as_bytes()).unwrap();
        }
        fs::write(folder.join("notes.txt"), "not ours").unwrap();
        assert_eq!(files_in(&folder).len(), 2);
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((rights(&folder), rights(&folder.join(name_for(b"one")))), (0o700, 0o600));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_newest_is_the_first_and_the_oldest_goes() {
        let folder = a_folder("lately");
        for number in 0..MOST {
            let file = keep_in(&folder, number.to_string().as_bytes()).unwrap();
            let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(number as u64 + 1);
            fs::File::options().append(true).open(file).unwrap().set_modified(time).unwrap();
        }
        // The first one again, so that the second is the oldest.
        remember_in(&folder, b"0").unwrap();
        assert_eq!(files_in(&folder)[0].name, name_for(b"0"));
        remember_in(&folder, b"new").unwrap();
        let names: Vec<String> = files_in(&folder).into_iter().map(|file| file.name).collect();
        assert_eq!((names.len(), &names[0]), (MOST, &name_for(b"new")));
        assert!(names.contains(&name_for(b"0")) && !names.contains(&name_for(b"1")));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn no_name_leads_out_of_the_folder() {
        assert!(is_name(name_for(b"")) && is_name("0123456789abcdef"));
        for name in ["", "..", "../../.ssh/id_rsa", "0123456789abcde/", "0123456789ABCDEF"] {
            for place in [Place::Kept(name.into()), Place::Lately(name.into())] {
                assert!(!is_name(name) && remove(&place).is_err(), "{name}");
            }
        }
    }
}
