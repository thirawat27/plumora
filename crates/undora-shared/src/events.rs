//! The sounds for what happens: which one is usual, and what the person has chosen in its place.

use std::path::{Path, PathBuf};

/// What happens, and the name of the usual sound for it.
pub const EVENTS: [(&str, &str); 9] = [
    ("message", "message-new-instant"),
    ("login", "service-login"),
    ("logout", "service-logout"),
    ("plugged", "device-added"),
    ("unplugged", "device-removed"),
    ("battery", "battery-low"),
    ("picture", "screen-capture"),
    ("volume", "audio-volume-change"),
    ("timer", "complete"),
];

/// The file with the choices, in the folder of Plumora: a line such as `message=none` for each that is not
/// as usual.
pub const FILE: &str = "event-sounds";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Sound {
    #[default]
    Usual,
    None,
    File(PathBuf),
}

impl Sound {
    /// Only a whole path in one line can be a file.
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            "usual" => Some(Self::Usual),
            "none" => Some(Self::None),
            path if path.starts_with('/') && !path.contains(char::is_control) => {
                Some(Self::File(path.into()))
            }
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Usual => "usual".to_string(),
            Self::None => "none".to_string(),
            Self::File(path) => path.display().to_string(),
        }
    }
}

/// What is chosen for each of `EVENTS`.
pub fn read(text: &str) -> [Sound; EVENTS.len()] {
    EVENTS.map(|(event, _)| {
        let lines = text.lines().filter_map(|line| line.split_once('='));
        let found = lines.filter(|(name, _)| *name == event).find_map(|(_, value)| Sound::from_text(value));
        found.unwrap_or_default()
    })
}

pub fn write(sounds: &[Sound; EVENTS.len()]) -> String {
    let lines = EVENTS.iter().zip(sounds).filter(|(_, sound)| **sound != Sound::Usual);
    lines.map(|((event, _), sound)| format!("{event}={}\n", sound.text())).collect()
}

/// The file to play for a sound of ours. One of the person that is gone gives way to the usual one.
pub fn file(name: &str, text: &str) -> Option<PathBuf> {
    let usual = || PathBuf::from(format!("/usr/share/sounds/plumora/stereo/{name}.wav"));
    let event = EVENTS.iter().position(|(_, sound)| *sound == name);
    match event.map(|event| read(text)[event].clone()).unwrap_or_default() {
        Sound::Usual => Some(usual()),
        Sound::None => None,
        Sound::File(path) => Some(if Path::is_file(&path) { path } else { usual() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_kept_and_found_again() {
        let mut sounds = read("");
        assert!(sounds.iter().all(|sound| *sound == Sound::Usual) && write(&sounds).is_empty());
        (sounds[0], sounds[3]) = (Sound::None, Sound::File("/home/mali/a=b เสียง.ogg".into()));
        assert_eq!(read(&write(&sounds)), sounds);
        // A file of somebody else, or half of one.
        assert_eq!(
            read("message=relative.wav\nmessage\n=none\nother=none\nlogin=none")[..2],
            [Sound::Usual, Sound::None]
        );
    }

    #[test]
    fn the_file_to_play_is_found() {
        let usual = PathBuf::from("/usr/share/sounds/plumora/stereo/service-login.wav");
        assert_eq!(file("service-login", ""), Some(usual.clone()));
        assert_eq!(file("service-login", "login=none"), None);
        assert_eq!(file("service-login", "login=/no/such/file.wav"), Some(usual));
        assert_eq!(file("service-login", "login=/etc/passwd"), Some("/etc/passwd".into()));
        // One that belongs to no event is always there.
        assert_eq!(file("bell", "message=none"), Some("/usr/share/sounds/plumora/stereo/bell.wav".into()));
    }
}
