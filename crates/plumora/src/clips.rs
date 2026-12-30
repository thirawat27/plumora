//! What was copied before. `cliphist` keeps the last of it, and what the person wants to have for longer is in a folder
//! of our own, one file for each, because `cliphist` forgets the oldest when there is too much.

use crate::folders;
use crate::notices::Small;
use std::ffi::OsStr;
use std::fs;
use std::io::{Cursor, Read};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use undora_shared::run::filter;

/// So much of a text is shown, as `cliphist` does it.
const SHOWN: usize = 100;
/// Nobody keeps more of them by hand, and `cliphist` itself has none that is larger.
const MOST: usize = 100;
const LARGEST: usize = 8 << 20;

/// Where one of them is.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Place {
    /// The line with which `cliphist` finds it: its number, and the beginning of the text.
    Lately(String),
    /// The name of our file.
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

fn folder() -> Option<PathBuf> {
    Some(folders::data()?.join("plumora/copied"))
}

/// Everything, the kept ones first and then the newest.
pub fn all() -> Vec<Clip> {
    let mut clips = folder().map(|folder| kept_in(&folder)).unwrap_or_default();
    // Without its file there is nothing yet, and it would fail.
    if folders::cache().is_none_or(|cache| cache.join("cliphist/db").exists()) {
        match filter("cliphist", &["list"], b"") {
            Ok(list) => {
                let lately = read_list(&String::from_utf8_lossy(&list));
                let kept: Vec<What> = clips.iter().map(|clip| clip.what.clone()).collect();
                // A kept one that was copied again is there already. Two pictures can only look alike.
                let is_new =
                    |clip: &Clip| matches!(clip.what, What::Picture(_)) || !kept.contains(&clip.what);
                clips.extend(lately.into_iter().filter(is_new));
            }
            Err(error) => eprintln!("what was copied is not known: {error}"),
        }
    }
    clips
}

/// The lines of `cliphist list`: a number, a tab and the beginning of the text.
fn read_list(text: &str) -> Vec<Clip> {
    let read = |line: &str| {
        let (number, shown) = line.split_once('\t')?;
        number.parse::<u64>().ok()?;
        let what = picture(shown).map_or_else(|| What::Text(shown.trim().to_string()), What::Picture);
        // An empty line has nothing to choose by.
        (!matches!(&what, What::Text(text) if text.is_empty()))
            .then(|| Clip { place: Place::Lately(line.to_string()), what })
    };
    text.lines().filter_map(read).collect()
}

/// Reads `[[ binary data 2 MiB png 1920x1080 ]]`.
fn picture(shown: &str) -> Option<String> {
    let inner = shown.strip_prefix("[[ binary data ")?.strip_suffix(" ]]")?;
    let words: Vec<&str> = inner.split(' ').collect();
    let [size, unit, kind, sides] = words[..] else { return None };
    Some(format!("{} · {kind} · {size} {unit}", sides.replacen('x', " × ", 1)))
}

fn kept_in(folder: &Path) -> Vec<Clip> {
    let Ok(entries) = folder.read_dir() else { return Vec::new() };
    let mut clips: Vec<(SystemTime, Clip)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok().filter(|name| is_name(name))?;
            let time = entry.metadata().ok().filter(|data| data.is_file())?.modified().ok()?;
            let what = what_is(&read_file(&entry.path())?);
            Some((time, Clip { place: Place::Kept(name), what }))
        })
        .collect();
    clips.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.text().cmp(b.1.text())));
    clips.truncate(MOST);
    clips.into_iter().map(|(_, clip)| clip).collect()
}

fn read_file(path: &Path) -> Option<Vec<u8>> {
    let mut contents = Vec::new();
    fs::File::open(path).ok()?.take(LARGEST as u64 + 1).read_to_end(&mut contents).ok()?;
    (contents.len() <= LARGEST).then_some(contents)
}

/// What stands for it in the list, in the same form as that of `cliphist`.
fn what_is(contents: &[u8]) -> What {
    if let Some(kind) = kind_of(contents) {
        let sides = png::Decoder::new(Cursor::new(contents))
            .read_info()
            .map(|reader| format!("{} × {} · ", reader.info().width, reader.info().height));
        let size = match contents.len() {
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
    match place {
        Place::Lately(line) => filter("cliphist", &["decode"], line.as_bytes()),
        Place::Kept(name) => {
            let file = file(name)?;
            read_file(&file).ok_or_else(|| format!("{} cannot be read", file.display()))
        }
    }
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
    let Place::Lately(line) = place else { return Ok(()) };
    let contents = contents(place)?;
    if contents.is_empty() || contents.len() > LARGEST {
        return Err("this is too large to be kept".to_string());
    }
    keep_in(&folder().ok_or("there is no home folder")?, &contents)?;
    filter("cliphist", &["delete"], line.as_bytes()).map(|_| ())
}

/// What was copied can be a secret, so that nobody else may read it.
fn keep_in(folder: &Path, contents: &[u8]) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(failed)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).map_err(failed)?;
    let file = folder.join(name_for(contents));
    // What is written then has the rights of the file that is there.
    fs::OpenOptions::new().append(true).create(true).mode(0o600).open(&file).map_err(failed)?;
    undora_shared::files::write_whole(&file, contents).map_err(failed)
}

/// It is one of many again.
pub fn let_go(place: &Place) -> Result<(), String> {
    let Place::Kept(name) = place else { return Ok(()) };
    // It goes only when it is back there.
    filter("cliphist", &["-max-items", "200", "store"], &contents(place)?)?;
    fs::remove_file(file(name)?).map_err(|error| error.to_string())
}

/// Takes it away for good.
pub fn remove(place: &Place) -> Result<(), String> {
    match place {
        Place::Lately(line) => filter("cliphist", &["delete"], line.as_bytes()).map(|_| ()),
        Place::Kept(name) => fs::remove_file(file(name)?).map_err(|error| error.to_string()),
    }
}

/// Forgets what was copied lately. With `kept` also what the person wanted to have for longer.
pub fn forget(kept: bool) -> Result<(), String> {
    if kept && let Some(folder) = folder() {
        for clip in kept_in(&folder) {
            remove(&clip.place)?;
        }
    }
    filter("cliphist", &["wipe"], b"").map(|_| ())
}

fn file(name: &str) -> Result<PathBuf, String> {
    let folder = folder().filter(|_| is_name(name)).ok_or("there is no such file")?;
    Ok(folder.join(name))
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
        let list =
            "12\thello  world\n11\t[[ binary data 2 MiB png 1920x1080 ]]\n10\t \nno line\n9\t[[ odd ]]\n";
        let clips = read_list(list);
        assert_eq!(clips.len(), 3);
        assert_eq!(clips[0].what, What::Text("hello  world".into()));
        assert_eq!(clips[0].place, Place::Lately("12\thello  world".into()));
        assert_eq!(clips[1].what, What::Picture("1920 × 1080 · png · 2 MiB".into()));
        assert_eq!(clips[2].what, What::Text("[[ odd ]]".into()));
    }

    #[test]
    fn a_kept_one_looks_like_that_of_the_list() {
        assert_eq!(what_is(b" a\n\tb  c "), What::Text("a b c".into()));
        let long = "ก".repeat(150);
        assert_eq!(what_is(long.as_bytes()), What::Text(format!("{}…", "ก".repeat(100))));
        assert_eq!(what_is(b"\xFF\xD8\xFF rest"), What::Picture("jpeg · 8 B".into()));
        let mut file = Vec::new();
        png::Encoder::new(&mut file, 3, 2).write_header().unwrap().write_image_data(&[0; 6]).unwrap();
        assert!(matches!(what_is(&file), What::Picture(text) if text.starts_with("3 × 2 · png · ")));
    }

    #[test]
    fn what_is_kept_is_there_once_and_for_nobody_else() {
        let folder = std::env::temp_dir().join(format!("undora-copied-{}", std::process::id()));
        for text in ["one", "two", "one"] {
            keep_in(&folder, text.as_bytes()).unwrap();
        }
        fs::write(folder.join("notes.txt"), "not ours").unwrap();
        let clips = kept_in(&folder);
        assert_eq!(clips.len(), 2);
        assert!(clips.iter().all(Clip::is_kept));
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((rights(&folder), rights(&folder.join(name_for(b"one")))), (0o700, 0o600));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn no_name_leads_out_of_the_folder() {
        assert!(is_name(name_for(b"")) && is_name("0123456789abcdef"));
        for name in ["", "..", "../../.ssh/id_rsa", "0123456789abcde/", "0123456789ABCDEF"] {
            assert!(!is_name(name) && remove(&Place::Kept(name.into())).is_err(), "{name}");
        }
    }
}
