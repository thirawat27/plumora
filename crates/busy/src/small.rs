//! Reads the small files of the kernel, in which there is one word or one number.

use std::fs;
use std::path::Path;

pub fn text(file: &Path) -> Option<String> {
    let text = String::from_utf8_lossy(&fs::read(file).ok()?).trim_matches(['\0', ' ', '\n', '\t']).to_string();
    Some(text).filter(|text| !text.is_empty())
}

pub fn number(file: &Path) -> Option<u64> {
    text(file)?.parse().ok()
}

/// The names in a folder, in the order of their numbers: `card2` comes before `card10`.
pub fn names(folder: &Path) -> Vec<String> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<String> = all.filter_map(|entry| entry.file_name().into_string().ok()).collect();
    all.sort_by_cached_key(|name| {
        let start = name.trim_end_matches(|sign: char| sign.is_ascii_digit()).to_string();
        let number = name[start.len()..].parse::<u64>().unwrap_or(0);
        (start, number, name.clone())
    });
    all
}

/// How much more there is now, in a second. Nothing runs backwards, as when something was taken out and put in again.
pub fn rate(old: u64, new: u64, seconds: f64) -> u64 {
    if seconds > 0.0 { (new.saturating_sub(old) as f64 / seconds) as u64 } else { 0 }
}

/// A small copy of `/sys` or `/proc` for a test.
#[cfg(test)]
pub fn copy(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("plumora-machine-{name}-{}", std::process::id()));
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    for (file, text) in files {
        let file = folder.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    folder
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{copy, names, number, rate, text};

    #[test]
    fn small_files_are_read_as_they_are() {
        let folder = copy("small", &[("a10", " 12 \n"), ("a2", "x\0"), ("b", "\n"), ("a", "-1")]);
        assert_eq!(names(&folder), ["a", "a2", "a10", "b"]);
        assert_eq!((number(&folder.join("a10")), text(&folder.join("a2")).as_deref()), (Some(12), Some("x")));
        assert_eq!((text(&folder.join("b")), number(&folder.join("a"))), (None, None));
        fs::remove_dir_all(folder).unwrap();
        assert!(names(Path::new("/nowhere")).is_empty());
    }

    #[test]
    fn nothing_runs_backwards() {
        assert_eq!((rate(10, 40, 2.0), rate(40, 10, 2.0), rate(10, 40, 0.0)), (15, 0, 0));
    }
}
