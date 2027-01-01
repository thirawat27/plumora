//! What the words behind `plumora send` and `plumora receive` ask for.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use plumora_files::title;

use crate::server::Job;

const USAGE: &str = "plumora send <file>..., or plumora receive";
/// More than that is better packed into one.
const MOST: usize = 100;

/// `give <file>...` or `take`. `downloads` is where files of a phone go.
pub fn read(words: &[OsString], downloads: Option<PathBuf>) -> Result<Job, String> {
    let (first, files) = words.split_first().ok_or(USAGE)?;
    match first.to_str() {
        Some("take") if files.is_empty() => {
            let folder = downloads.ok_or("there is no folder for downloads")?;
            fs::create_dir_all(&folder).map_err(|error| format!("cannot use {}: {error}", folder.display()))?;
            Ok(Job::Takes(folder))
        }
        Some("give") if files.len() > MOST => Err(format!("not more than {MOST} files. Pack them into one first")),
        Some("give") if !files.is_empty() => files.iter().map(file).collect::<Result<_, _>>().map(Job::Gives),
        _ => Err(USAGE.into()),
    }
}

/// Where it lies for sure, and its name for people.
fn file(word: &OsString) -> Result<(PathBuf, String), String> {
    let shown = PathBuf::from(word);
    let failed = |error: std::io::Error| format!("cannot read {}: {error}", shown.display());
    let is = fs::metadata(&shown).map_err(failed)?;
    if is.is_dir() {
        return Err(format!("{} is a folder. Pack it into one file first", shown.display()));
    }
    if !is.is_file() {
        return Err(format!("{} is no file", shown.display()));
    }
    fs::File::open(&shown).map_err(failed)?;
    let place = std::path::absolute(&shown).map_err(failed)?;
    let name = title(place.file_name().unwrap_or_default());
    Ok((place, name))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;

    use super::read;
    use crate::server::Job;

    #[test]
    fn only_files_are_sent() {
        let folder = std::env::temp_dir().join(format!("plumora-send-{}-words", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("ก.txt"), "a").unwrap();
        let read = |words: &[OsString]| read(words, Some(folder.join("new")));
        let (give, file) = (OsString::from("give"), folder.join("ก.txt"));
        let Ok(Job::Gives(files)) = read(&[give.clone(), file.clone().into()]) else { panic!("they are sent") };
        assert_eq!(files, [(file.clone(), "ก.txt".to_string())]);
        let why = |words: &[OsString]| read(words).err().unwrap_or_default();
        assert!(why(&[give.clone(), file.clone().into(), folder.clone().into()]).contains("is a folder"));
        assert!(why(&[give.clone(), folder.join("b").into()]).contains("cannot read"));
        assert!(why(&[give.clone(), "/dev/null".into()]).contains("is no file"));
        assert!(why(&vec![give.clone(); 102]).contains("not more than 100"));
        assert!(why(&[give]).contains("plumora send") && why(&[]).contains("plumora send"));
        assert!(matches!(read(&["take".into()]), Ok(Job::Takes(place)) if place.is_dir()));
        fs::remove_dir_all(&folder).unwrap();
    }
}
