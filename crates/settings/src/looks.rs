//! How the desktop looks as one file, to keep it or to give it to somebody. It is written like the file with the settings,
//! and has the wallpaper in it.

use std::path::{Path, PathBuf};
use std::{fs, io};

use plumora_base::write_whole;
use toml_edit::{DocumentMut, Item, Table, value};

use crate::file::Settings;
use crate::manager::{CORNERS, GAP, POINTER_SIZE, POINTER_THEME, SHADOWS};
use crate::setting::Named;
use crate::table::{ACCENT, BARS, BLUR, DARK, DESKTOP_CLOCK, DESKTOP_ICONS, FONT, ICONS, WALLPAPER};

/// All that a look is. Nothing else from such a file counts, because it may be from somebody else.
const PARTS: [&dyn Named; 14] = [
    &DARK,
    &ACCENT,
    &BLUR,
    &WALLPAPER,
    &ICONS,
    &FONT,
    &DESKTOP_ICONS,
    &DESKTOP_CLOCK,
    &BARS,
    &GAP,
    &CORNERS,
    &SHADOWS,
    &POINTER_SIZE,
    &POINTER_THEME,
];

const PICTURE: &str = "picture";
/// A picture for a wallpaper is much smaller.
pub(crate) const MOST: u64 = 48 << 20;
const KINDS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "svg"];

/// What goes into the file. `home` stands for the `~` of a wallpaper.
pub fn pack(settings: &Settings, home: &Path) -> io::Result<String> {
    let mut look = Settings::default();
    for part in PARTS {
        look.put_back(part.name(), Some(settings.shown(part)));
    }
    let paper = settings.get(&WALLPAPER);
    let path = paper.strip_prefix("~/").map(|rest| home.join(rest)).or(paper.starts_with('/').then(|| paper.into()));
    let mut text = look.text();
    if let Some(path) = path {
        let said = |why: String| io::Error::other(format!("{}: {why}", path.display()));
        if fs::metadata(&path).map_err(|error| said(error.to_string()))?.len() > MOST {
            return Err(said("is too large for a look".into()));
        }
        let data = fs::read(&path).map_err(|error| said(error.to_string()))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut document = DocumentMut::new();
        let mut table = Table::new();
        table["name"] = value(&*name);
        table["data"] = value(written(&data));
        document[PICTURE] = Item::Table(table);
        text = format!("{text}\n{document}");
    }
    Ok(text)
}

/// Makes the desktop look like the file says. The wallpaper goes into the folder `pictures`.
pub fn unpack(text: &str, settings: &mut Settings, pictures: &Path) -> Result<(), String> {
    let look = Settings::read(text);
    let is_there = |part: &&dyn Named| look.chosen(part.name()).is_some_and(|value| part.fits(&value));
    if !PARTS.iter().any(is_there) {
        return Err("this is no look of a desktop".into());
    }
    let document: DocumentMut = text.parse().unwrap_or_default();
    let picture = match document.get(PICTURE) {
        Some(picture) => Some(put(picture, pictures)?),
        None => None,
    };
    for part in PARTS.iter().filter(|part| is_there(part)) {
        // The path of somebody else says nothing here.
        let is_paper = part.name() == WALLPAPER.name;
        match &picture {
            Some(path) if is_paper => settings.set(&WALLPAPER, &path.to_string_lossy().into_owned()),
            None if is_paper && look.get(&WALLPAPER).contains('/') => {}
            _ => settings.put_back(part.name(), Some(look.shown(*part))),
        }
    }
    Ok(())
}

fn put(picture: &Item, pictures: &Path) -> Result<PathBuf, String> {
    let of = |key: &str| picture.get(key).and_then(Item::as_str);
    let (name, data) = of("name").zip(of("data")).ok_or("its picture is not whole")?;
    let data = read(data).ok_or("its picture is not whole")?;
    check_name(name)?;
    keep(name, &data, pictures)
}

/// Only a plain name of a picture, so that it cannot go anywhere else.
pub(crate) fn check_name(name: &str) -> Result<(), String> {
    let is_plain = !name.contains(['/', '\\']) && !name.contains(char::is_control) && !name.starts_with('.');
    let is_plain = is_plain && name.len() < 200;
    let kind = Path::new(name).extension().and_then(|kind| kind.to_str()).unwrap_or_default().to_lowercase();
    if !is_plain || !KINDS.contains(&kind.as_str()) {
        return Err("its picture has no name of a picture".into());
    }
    Ok(())
}

/// Puts the picture into the folder, beside others of the same name.
pub(crate) fn keep(name: &str, data: &[u8], pictures: &Path) -> Result<PathBuf, String> {
    let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
    // Another picture may have this name already.
    let names = (1..).map(|number| if number == 1 { name.into() } else { format!("{stem} {number}.{end}") });
    for path in names.map(|name| pictures.join(name)) {
        match fs::read(&path) {
            Ok(old) if old == data => return Ok(path),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let written = write_whole(&path, data).map_err(|error| format!("{}: {error}", path.display()));
                return written.map(|()| path);
            }
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
    }
    unreachable!("there are more names than files")
}

const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// As text, in the way that is called base64.
pub(crate) fn written(data: &[u8]) -> String {
    let mut text = String::with_capacity(data.len().div_ceil(3) * 4);
    for three in data.chunks(3) {
        let all = three.iter().fold(0u32, |all, byte| all << 8 | u32::from(*byte)) << (8 * (3 - three.len()));
        for place in 0..4 {
            let sign = SIGNS[(all >> (18 - 6 * place)) as usize & 63];
            text.push(if place <= three.len() { sign.into() } else { '=' });
        }
    }
    text
}

pub(crate) fn read(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=').as_bytes();
    let mut data = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for four in text.chunks(4) {
        let mut all = 0u32;
        for sign in four {
            all = all << 6 | number(*sign)?;
        }
        all <<= 6 * (4 - four.len());
        data.extend(&all.to_be_bytes()[1..four.len()]);
    }
    Some(data)
}

fn number(sign: u8) -> Option<u32> {
    let number = match sign {
        b'A'..=b'Z' => sign - b'A',
        b'a'..=b'z' => sign - b'a' + 26,
        b'0'..=b'9' => sign - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    };
    Some(number.into())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{pack, read, unpack, written};
    use crate::file::Settings;
    use crate::manager::FOLLOW;
    use crate::table::{BARS, DARK, FONT, WALLPAPER};

    #[test]
    fn data_comes_back_as_it_was() {
        assert_eq!((written(b"Man"), written(b"Ma"), written(b"M")), ("TWFu".into(), "TWE=".into(), "TQ==".into()));
        for long in 0..70 {
            let data: Vec<u8> = (0..long).map(|number| (number * 37) as u8).collect();
            assert_eq!(read(&written(&data)), Some(data));
        }
        assert_eq!(read("T*Fu"), None);
    }

    #[test]
    fn a_look_goes_to_another_computer_with_its_picture() {
        let folder = std::env::temp_dir().join(format!("plumora-look-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("sea.jpg"), [0, 255, 7, 9]).unwrap();
        let mut settings = Settings::read("[look]\ndark = true\nwallpaper = \"~/sea.jpg\"\n[windows]\nfollow = true\n");
        let text = pack(&settings, &folder).unwrap();
        let (pictures, mut other) = (folder.join("pictures"), Settings::read("[look]\nfont = \"Sans\"\n"));
        unpack(&text, &mut other, &pictures).unwrap();
        assert!(other.get(&DARK) && !other.get(&FOLLOW));
        assert_eq!((other.get(&FONT).as_str(), other.get(&BARS)), ("Noto Sans", settings.get(&BARS)));
        assert_eq!(other.get(&WALLPAPER), pictures.join("sea.jpg").to_string_lossy());
        assert_eq!(fs::read(pictures.join("sea.jpg")).unwrap(), [0, 255, 7, 9]);
        // Another picture of the same name stays.
        fs::write(folder.join("sea.jpg"), [1]).unwrap();
        settings.set(&FOLLOW, &false);
        unpack(&pack(&settings, &folder).unwrap(), &mut other, &pictures).unwrap();
        assert_eq!(other.get(&WALLPAPER), pictures.join("sea 2.jpg").to_string_lossy());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_from_somebody_cannot_do_anything_else() {
        let mut settings = Settings::default();
        let nowhere = Path::new("/nowhere");
        assert!(unpack("[windows]\nfollow = true\n", &mut settings, nowhere).is_err());
        assert!(unpack("a picture", &mut settings, nowhere).is_err());
        for name in ["../a.png", ".a.png", "a.desktop", "/a.png", "a\\\\nb.png"] {
            let text = format!("[look]\ndark = true\n[picture]\nname = \"{name}\"\ndata = \"TWFu\"\n");
            assert_eq!(unpack(&text, &mut settings, nowhere).unwrap_err(), "its picture has no name of a picture");
        }
        assert_eq!(settings.text(), "");
        let text = "[look]\ndark = true\nwallpaper = \"/etc/passwd\"\n[keyboard]\nkeys = [\"a = run b\"]\n";
        unpack(text, &mut settings, nowhere).unwrap();
        assert_eq!(settings.text(), "[look]\ndark = true\n");
    }
}
