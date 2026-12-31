//! The programs on the bar. Until the settings exist, they are always the same.

use std::process::{Command, Stdio};
use std::thread;

use plumora_look::{Picture, picture};

pub struct Program {
    pub picture: Picture,
    /// The first of these that is installed is started.
    commands: &'static [&'static [&'static str]],
    /// Parts of the names of its windows.
    names: &'static [&'static str],
}

pub const LOGO: Picture = picture!("logo", "plumora");
pub const OVERVIEW: Picture = picture!("icons", "overview");
pub const DESKTOP: Picture = picture!("icons", "folder-desktop");
pub const OTHER: Picture = picture!("icons", "program");

pub const ALL: [Program; 4] = [
    Program {
        picture: picture!("icons", "files"),
        commands: &[&["xdg-open", "."]],
        names: &["thunar", "nautilus", "dolphin", "nemo"],
    },
    Program {
        picture: picture!("icons", "browser"),
        commands: &[&["firefox"], &["firefox-esr"]],
        names: &["firefox", "chrom"],
    },
    Program {
        picture: picture!("icons", "terminal"),
        commands: &[&["foot"], &["xterm"]],
        names: &["foot", "xterm", "konsole"],
    },
    Program {
        picture: picture!("icons", "editor"),
        commands: &[&["mousepad"], &["gedit"]],
        names: &["mousepad", "gedit"],
    },
];

impl Program {
    pub fn owns(&self, window: &str) -> bool {
        let window = window.to_lowercase();
        self.names.iter().any(|name| window.contains(name))
    }

    pub fn start(&self) {
        for words in self.commands {
            let started = Command::new(words[0]).args(&words[1..]).stdin(Stdio::null()).spawn();
            if let Ok(mut child) = started {
                // Somebody has to hear that it has ended.
                thread::spawn(move || child.wait());
                return;
            }
        }
        eprintln!("plumora-bar: {} is not installed", self.commands[0][0]);
    }
}
