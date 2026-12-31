//! The programs on the bar. Until the settings exist, they are always the same.

use std::process::{Command, Stdio};
use std::thread;

use plumora_look::Picture;

pub struct Program {
    pub picture: Picture,
    /// The first of these that is installed is started.
    commands: &'static [&'static [&'static str]],
}

macro_rules! picture {
    ($folder:literal, $name:literal) => {
        Picture { name: $name, svg: include_bytes!(concat!("../../../assets/", $folder, "/", $name, ".svg")) }
    };
}

pub const LOGO: Picture = picture!("logo", "plumora");
pub const OVERVIEW: Picture = picture!("icons", "overview");

pub const ALL: [Program; 4] = [
    Program { picture: picture!("icons", "files"), commands: &[&["xdg-open", "."]] },
    Program { picture: picture!("icons", "browser"), commands: &[&["firefox"], &["firefox-esr"]] },
    Program { picture: picture!("icons", "terminal"), commands: &[&["foot"], &["xterm"]] },
    Program { picture: picture!("icons", "editor"), commands: &[&["mousepad"], &["gedit"]] },
];

impl Program {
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
