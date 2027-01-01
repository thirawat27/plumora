//! Where videos go. One that is being made is hidden, and takes the place of no other file when it is done.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use plumora_files::{numbered, put};
use plumora_look::Desktop;
use plumora_look::programs::kept_in;
use plumora_look::settings::{Kind, VIDEO_FOLDER};
use plumora_look::words;

pub struct Place {
    /// Until it is whole.
    pub hidden: PathBuf,
    wanted: PathBuf,
    /// Somebody wants exactly this name.
    is_exact: bool,
}

pub fn new(desktop: &Desktop, file: Option<&Path>, ending: &str) -> io::Result<Place> {
    let wanted = match file {
        Some(file) => file.to_path_buf(),
        None => {
            let chosen = desktop.settings.get(&VIDEO_FOLDER);
            let usual = desktop.words.say("Screen recordings");
            let chosen = if chosen == VIDEO_FOLDER.kind.usual() { usual } else { &chosen };
            let folder = kept_in(&|name| std::env::var_os(name), ("VIDEOS", "Videos"), chosen);
            let folder = folder.ok_or_else(|| io::Error::other("there is no HOME"))?;
            let time = words::now().strftime("%Y-%m-%d %H.%M.%S");
            // Without colons, which some file systems do not have.
            folder.join(format!("{} {time}.{ending}", desktop.words.say("Screen recording")))
        }
    };
    let folder = wanted.parent().ok_or(ErrorKind::InvalidFilename)?;
    fs::create_dir_all(folder)?;
    let hidden = folder.join(format!(".plumora-video-{}.{ending}", std::process::id()));
    Ok(Place { hidden, wanted, is_exact: file.is_some() })
}

impl Place {
    pub fn keep(&self) -> io::Result<PathBuf> {
        let name = self.wanted.file_name().unwrap_or_default();
        for number in 1..1000 {
            let place = self.wanted.with_file_name(numbered(name, number));
            match put(&self.hidden, &place) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists && !self.is_exact => {}
                done => return done.map(|()| place),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        // It is not there any more when it was kept.
        let _ = fs::remove_file(&self.hidden);
    }
}
