//! The look as one file, for another computer or another person: an archive with the settings of the look
//! and the pictures of the wallpaper. Themes and fonts are only named in it.

use super::*;
use crate::unpack::{THEME, pack, unpack};
use std::io::{Error, ErrorKind, Result};

/// The file with the settings, and the pictures by the settings that name them.
const SETTINGS: &str = "look";
const PICTURES: [&str; 2] = ["picture", "picture-evening"];
/// Beside those of the table.
const DARK: &str = "dark";
const ANIMATIONS: &str = "animations";
/// A picture that is larger than this is not a wallpaper.
const MOST: u64 = 100 << 20;

/// What a file of a look can change, and nothing else: not the clock, the light of the screens or what
/// starts, and not the screens that only this computer has.
fn is_look(about: &crate::setting::About) -> bool {
    let is_page = |page: Page| {
        matches!(page, Page::Look | Page::Desk | Page::Bar | Page::BarParts | Page::Windows | Page::Mouse)
    };
    let is_of_screens = matches!(about.act, Act::OnScreen | Act::BarScreens | Act::OwnBars | Act::IconScreen);
    about.places.iter().all(|place| is_page(place.page())) && !is_of_screens
}

/// Whether a picture is on every computer with this desktop.
fn is_everywhere(path: &str) -> bool {
    path.starts_with(PAPERS_FOLDER)
}

fn write(style: &Style, dark: bool, still: bool, to: &Path) -> Result<()> {
    let yes = |on: bool| if on { "yes" } else { "no" };
    let mut text = format!("{DARK}={}\n{ANIMATIONS}={}\n", yes(dark), yes(!still));
    let mut pictures = Vec::new();
    for setting in style::LOOK.iter().filter(|setting| is_look(&setting.about)) {
        let (name, mut value) = (setting.about.name, setting.text(style));
        if PICTURES.contains(&name) && !value.is_empty() && !is_everywhere(&value) {
            if std::fs::metadata(&value)?.len() > MOST {
                return Err(Error::new(ErrorKind::FileTooLarge, value));
            }
            pictures.push((name, std::fs::read(&value)?));
            value = name.to_string();
        }
        text += &format!("{name}={value}\n");
    }
    let files = std::iter::once((SETTINGS, text.as_bytes()));
    let files: Vec<_> = files.chain(pictures.iter().map(|(name, bytes)| (*name, &bytes[..]))).collect();
    undora_shared::files::write_whole(to, &pack(&files))
}

/// The look that a file describes, on top of what is so now, and whether it is dark and moves. Its pictures
/// go into a folder of ours, in the place of those of the last file.
fn read(file: &Path, now: &Style, home: &Path) -> Result<(Style, Option<bool>, Option<bool>)> {
    let folder = home.join(".local/share/plumora/look");
    let new = home.join(".local/share/plumora/.look-new");
    _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new)?;
    let text = unpack(file, &new, THEME).and_then(|()| {
        let text = new.join(SETTINGS);
        if !text.metadata()?.is_file() || text.metadata()?.len() > 1 << 20 {
            return Err(Error::new(ErrorKind::InvalidData, "these are no settings"));
        }
        std::fs::read_to_string(text)
    });
    let text = text.inspect_err(|_| _ = std::fs::remove_dir_all(&new))?;
    let (mut style, mut dark, mut moves) = (now.clone(), None, None);
    for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
        match name {
            DARK => dark = Some(value == "yes"),
            ANIMATIONS => moves = Some(value == "yes"),
            _ => {
                let is_known = style::LOOK.iter().any(|it| it.about.name == name && is_look(&it.about));
                let own = folder.join(name);
                let value = match value {
                    _ if !PICTURES.contains(&name) => value.into(),
                    "" => value.into(),
                    // Only what came with the file, or what is on every computer.
                    path if is_everywhere(path) && !path.contains("..") => value.into(),
                    _ if new.join(name).is_file() => own.to_string_lossy(),
                    _ => continue,
                };
                // What this version does not know is left out, as in the file of the person.
                if let Some(changed) = style.with(name, &value).filter(|_| is_known) {
                    style = changed;
                }
            }
        }
    }
    crate::files::change_places(&new, &folder)?;
    _ = std::fs::remove_dir_all(&new);
    Ok((style, dark, moves))
}

impl Shell {
    pub fn save_look(&mut self, file: &str) {
        let (style, dark, still) = (self.style.clone(), self.dark, self.still);
        let file = PathBuf::from(file);
        let save = move || write(&style, dark, still, &file).map_err(|error| (file, error));
        self.worker.change("look file", save, |shell, saved| {
            if let Err((file, error)) = saved {
                shell.tell_not_added(&file, &error);
            }
        });
    }

    pub fn take_look(&mut self, file: &str) {
        let (now, file) = (self.style.clone(), PathBuf::from(file));
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let take = move || read(&file, &now, &home).map_err(|error| (file, error));
        self.worker.ask("look file", take, |shell, taken| match taken {
            Ok((style, dark, moves)) => {
                style.keep();
                shell.turn_of_paper += 1;
                // It sees by the old one what is different now.
                shell.take_style(style);
                if let Some(moves) = moves.filter(|moves| *moves == shell.still) {
                    shell.set_still(!moves);
                }
                if let Some(dark) = dark.filter(|dark| *dark != shell.dark) {
                    shell.set_dark(dark);
                }
            }
            Err((file, error)) => shell.tell_not_added(&file, &error),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_comes_to_another_computer() {
        let home = std::env::temp_dir().join(format!("plumora-look-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let (picture, file) = (home.join("cat.png"), home.join("my.plumora-look"));
        std::fs::write(&picture, "a cat").unwrap();
        let look = Style {
            accent: 0x123456,
            corners: 3,
            half_days: true,
            picture: Some(picture.clone()),
            picture_evening: Some(Path::new(PAPERS_FOLDER).join("tide.png")),
            ..Style::default()
        };
        write(&look, true, false, &file).unwrap();
        std::fs::remove_file(&picture).unwrap();
        let now = Style { reopen: true, ..Style::default() };
        let (new, dark, moves) = read(&file, &now, &home).unwrap();
        assert_eq!((new.accent, new.corners, dark, moves), (0x123456, 3, Some(true), Some(true)));
        assert_eq!(new.picture_evening, look.picture_evening);
        // How somebody reads the clock and what starts is no look.
        assert!(!new.half_days && new.reopen);
        let there = home.join(".local/share/plumora/look/picture");
        assert_eq!(
            (new.picture.as_deref(), std::fs::read_to_string(&there).unwrap()),
            (Some(&*there), "a cat".into())
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_look_from_a_stranger_changes_nothing_else() {
        let home = std::env::temp_dir().join(format!("plumora-strange-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let file = home.join("a");
        let text = b"accent=#000001\npicture=/etc/passwd\npicture-evening=picture-evening\nreopen=yes\n\
              pictures=DP-1:/etc/passwd\ncorners=900\nfont=<b>\nof-later=1\nold";
        std::fs::write(&file, pack(&[(SETTINGS, text)])).unwrap();
        let (new, dark, _) = read(&file, &Style::default(), &home).unwrap();
        assert_eq!((new, dark), (Style { accent: 1, ..Style::default() }, None));
        for wrong in [&pack(&[("other", b"")])[..], b"no archive"] {
            std::fs::write(&file, wrong).unwrap();
            assert!(read(&file, &Style::default(), &home).is_err());
        }
        std::fs::remove_dir_all(&home).unwrap();
    }
}
