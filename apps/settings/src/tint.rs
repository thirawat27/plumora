//! What can be done about the colors of a screen: whether it has HDR, and the profiles that there are.

use std::path::{Path, PathBuf};

use plumora_look::programs::own_folder;

/// What the page of the screens writes by itself. Everything else that somebody has written of a screen stays.
const WRITTEN: [&str; 11] = ["on", "off", "yes", "no", "true", "false", "size", "rate", "scale", "turn", "place"];

/// What the computer has, which does not change while somebody looks at the page.
pub struct Known {
    /// Of each screen by its name.
    hdr: Vec<(String, bool)>,
    pub profiles: Vec<PathBuf>,
}

impl Known {
    pub fn read<'a>(screens: impl Iterator<Item = &'a str>) -> Self {
        let hdr = screens.map(|screen| (screen.to_string(), has_hdr(Path::new("/sys/class/drm"), screen)));
        Self { hdr: hdr.collect(), profiles: profiles(&folders()) }
    }

    pub fn has_hdr(&self, screen: &str) -> bool {
        self.hdr.iter().any(|(name, has)| name == screen && *has)
    }

    /// Whether it is still about these screens.
    pub fn is_of<'a>(&self, screens: impl Iterator<Item = &'a str>) -> bool {
        self.hdr.iter().map(|(screen, _)| screen.as_str()).eq(screens)
    }
}

/// The parts of the line of a screen that the page does not write by itself.
pub fn kept(line: &str) -> impl Iterator<Item = &str> {
    line.split(',').map(str::trim).filter(|part| {
        let word = part.split_whitespace().next().unwrap_or_default();
        !word.is_empty() && !WRITTEN.iter().any(|it| it.eq_ignore_ascii_case(word))
    })
}

pub fn part<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let after = |part: &'a str| {
        let (first, rest) = part.split_once(char::is_whitespace)?;
        first.eq_ignore_ascii_case(word).then(|| rest.trim())
    };
    line.split(',').map(str::trim).filter_map(after).next_back()
}

/// The line with this instead of what it says now. Nothing takes the word away.
pub fn with(line: &str, word: &str, is: Option<&str>) -> String {
    let first = |part: &str| part.split_whitespace().next().unwrap_or_default().to_string();
    let others = line.split(',').map(str::trim).filter(|it| !it.is_empty() && !first(it).eq_ignore_ascii_case(word));
    let new = is.map(|is| format!("{word} {is}"));
    others.map(String::from).chain(new).collect::<Vec<_>>().join(", ")
}

fn folders() -> Vec<PathBuf> {
    let variable = |name: &str| std::env::var_os(name);
    let own = own_folder(&variable, "XDG_DATA_HOME", ".local/share").map(|data| data.join("icc"));
    let old = variable("HOME").map(|home| Path::new(&home).join(".color/icc"));
    let all = variable("XDG_DATA_DIRS").filter(|all| !all.is_empty());
    let all = all.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    own.into_iter().chain(old).chain(std::env::split_paths(&all).map(|data| data.join("color/icc"))).collect()
}

/// Those for screens in these folders, and in the folders in them.
fn profiles(folders: &[PathBuf]) -> Vec<PathBuf> {
    let inside = |folder: &PathBuf| -> Vec<PathBuf> {
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
    };
    let first: Vec<PathBuf> = folders.iter().flat_map(inside).collect();
    let second = first.iter().filter(|path| path.is_dir()).flat_map(inside);
    let mut all: Vec<PathBuf> = first.iter().cloned().chain(second).filter(|path| is_of_screen(path)).collect();
    all.sort_by_cached_key(|path| path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase());
    all.dedup();
    all
}

/// Also whether the path can stand in a line of the settings.
fn is_of_screen(path: &Path) -> bool {
    use std::io::Read;
    let can_stand = path.to_str().is_some_and(|it| !it.contains([',', '#', '"', '\n']) && !it.contains("  "));
    let mut head = [0; 40];
    can_stand
        && path.is_file()
        && std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut head)).is_ok()
        && (&head[12..20], &head[36..40]) == (b"mntrRGB ", b"acsp")
}

/// What the screen says of itself, which the kernel has in a file for each connector of each card.
fn has_hdr(cards: &Path, screen: &str) -> bool {
    let all = std::fs::read_dir(cards).into_iter().flatten().flatten();
    all.filter(|entry| {
        entry.file_name().to_str().and_then(|name| name.split_once('-')).is_some_and(|it| it.1 == screen)
    })
    .filter_map(|entry| std::fs::read(entry.path().join("edid")).ok())
    .any(|edid| says_hdr(&edid))
}

/// Looks in the blocks of CTA-861 for the one about HDR, and there for the curve that HDR10 uses.
fn says_hdr(edid: &[u8]) -> bool {
    const SIZE: usize = 128;
    let blocks = edid.as_chunks::<SIZE>().0.iter().skip(1).filter(|block| block[0] == 2);
    blocks.into_iter().any(|block| {
        let end = usize::from(block[2]).min(SIZE - 1);
        let mut at = 4;
        while at < end {
            let (kind, long) = (block[at] >> 5, usize::from(block[at] & 31));
            let data = &block[at + 1..(at + 1 + long).min(end)];
            if kind == 7 && data.first() == Some(&6) && data.get(1).is_some_and(|curves| curves & 4 != 0) {
                return true;
            }
            at += 1 + long;
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{has_hdr, kept, part, profiles, says_hdr, with};

    #[test]
    fn what_somebody_has_written_by_hand_stays() {
        let line = "on, size 1920x1080, margin 0 0 40 0, HDR on, profile /a b/c.icc, adaptive fullscreen";
        let all: Vec<&str> = kept(line).collect();
        assert_eq!(all, ["margin 0 0 40 0", "HDR on", "profile /a b/c.icc", "adaptive fullscreen"]);
        assert_eq!((part(line, "hdr"), part(line, "profile")), (Some("on"), Some("/a b/c.icc")));
        assert_eq!(with("scale 2, hdr on", "hdr", None), "scale 2");
        assert_eq!(with("profile /a.icc, scale 2", "profile", Some("/b.icc")), "scale 2, profile /b.icc");
        assert_eq!(with("", "hdr", Some("on")), "hdr on");
    }

    /// One block about the screen, and one of CTA-861 with a block about its sound and this one.
    fn edid(hdr: &[u8]) -> Vec<u8> {
        let mut all = vec![0; 256];
        let blocks = [&[0x23, 9, 7, 7], hdr].concat();
        all[128] = 2;
        all[130] = 4 + blocks.len() as u8;
        all[132..132 + blocks.len()].copy_from_slice(&blocks);
        all
    }

    #[test]
    fn only_a_screen_that_says_so_has_hdr() {
        assert!(says_hdr(&edid(&[0xe3, 6, 0b101, 1])));
        assert!(!says_hdr(&edid(&[0xe3, 6, 0b001, 1])));
        assert!(!says_hdr(&edid(&[0xe3, 5, 0b101, 1])));
        assert!(!says_hdr(&edid(&[])));
        assert!(!says_hdr(&[2; 130]));
        // One that is longer than its block says.
        assert!(!says_hdr(&edid(&[0xff, 6])));
        let folder = std::env::temp_dir().join(format!("plumora-edid-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("card1-DP-1")).unwrap();
        std::fs::write(folder.join("card1-DP-1/edid"), edid(&[0xe3, 6, 4, 1])).unwrap();
        assert!(has_hdr(&folder, "DP-1") && !has_hdr(&folder, "DP-2"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn profiles_of_screens_are_found_by_what_they_are() {
        let folder = std::env::temp_dir().join(format!("plumora-icc-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("maker")).unwrap();
        let mut file = vec![0; 128];
        file[36..40].copy_from_slice(b"acsp");
        file[12..20].copy_from_slice(b"prtrRGB ");
        std::fs::write(folder.join("printer.icc"), &file).unwrap();
        file[12..20].copy_from_slice(b"mntrGRAY");
        std::fs::write(folder.join("gray.icc"), &file).unwrap();
        file[16..20].copy_from_slice(b"RGB ");
        for name in ["maker/Laptop.icc", "desk.icm", "with, comma.icc"] {
            std::fs::write(folder.join(name), &file).unwrap();
        }
        std::fs::write(folder.join("short.icc"), "acsp").unwrap();
        let found: Vec<PathBuf> = profiles(&[folder.clone(), folder.join("nothing")]);
        assert_eq!(found, [folder.join("desk.icm"), folder.join("maker/Laptop.icc")]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
