//! Which program somebody means who only says what it is for.

use std::path::PathBuf;

use crate::entry::Entry;
use crate::files::text_of;
use crate::folders::Folders;
use crate::program::Program;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Files,
    Browser,
    Terminal,
    Editor,
    Store,
}

/// What is known of a role.
struct About {
    word: &'static str,
    /// The kinds of files that such a program opens.
    opens: &'static [&'static str],
    /// How .desktop files call it.
    category: &'static str,
    /// These come before others, if nobody has chosen one.
    known: &'static [&'static str],
}

/// In which somebody chooses programs for kinds of files, and a terminal.
pub(crate) const FILES: [&str; 2] = ["mimeapps.list", "xdg-terminals.list"];
const LARGEST: u64 = 1 << 20;

impl Role {
    pub const ALL: [Self; 5] = [Self::Files, Self::Browser, Self::Terminal, Self::Editor, Self::Store];

    pub fn called(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.about().word == word)
    }

    fn about(self) -> About {
        match self {
            Self::Files => About {
                word: "files",
                opens: &["inode/directory"],
                category: "FileManager",
                known: &["thunar", "org.gnome.Nautilus", "org.kde.dolphin", "nemo", "pcmanfm-qt"],
            },
            Self::Browser => About {
                word: "browser",
                opens: &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"],
                category: "WebBrowser",
                known: &["firefox", "firefox-esr", "org.mozilla.firefox", "chromium", "google-chrome"],
            },
            Self::Terminal => About {
                word: "terminal",
                opens: &[],
                category: "TerminalEmulator",
                known: &["foot", "org.gnome.Ptyxis", "org.gnome.Console", "org.kde.konsole", "kitty", "Alacritty"],
            },
            Self::Editor => About {
                word: "editor",
                opens: &["text/plain"],
                category: "TextEditor",
                known: &["org.xfce.mousepad", "org.gnome.TextEditor", "org.kde.kwrite", "org.kde.kate"],
            },
            Self::Store => About {
                word: "store",
                opens: &["x-scheme-handler/appstream"],
                category: "PackageManager",
                known: &["org.gnome.Software", "org.kde.discover"],
            },
        }
    }
}

/// The programs that the person or the system has chosen for kinds of files.
#[derive(Clone, Debug, Default)]
pub struct Defaults {
    /// The files `mimeapps.list`, the most important first.
    kinds: Vec<String>,
    terminals: Vec<String>,
}

impl Defaults {
    pub fn read(folders: &Folders) -> Self {
        let texts = |files: Vec<PathBuf>| files.iter().filter_map(|file| text_of(file, LARGEST)).collect();
        Self { kinds: texts(folders.defaults(FILES[0])), terminals: texts(folders.defaults(FILES[1])) }
    }

    /// The program for a role. One that is chosen, but not installed, does not count.
    pub fn of<'a>(&self, role: Role, programs: &'a [Program]) -> Option<&'a Program> {
        let called = |id: &str| programs.iter().find(|program| program.id == id);
        let about = role.about();
        let opens = |kind: &&str| {
            let chosen = |text: &String| -> Vec<String> {
                Entry::read(text).part("Default Applications").map(|part| part.list(kind)).unwrap_or_default()
            };
            self.kinds.iter().flat_map(chosen).find_map(|file| called(file.trim_end_matches(".desktop")))
        };
        let terminal = || {
            let lines = self.terminals.iter().flat_map(|text| text.lines());
            // A word in front of the name says how, and not which.
            lines.filter_map(|line| line.trim().split_once(".desktop")).find_map(|(id, _)| called(id))
        };
        let shown = |program: &&Program| program.is_shown;
        let is_such = |program: &&Program| program.categories.iter().any(|category| category == about.category);
        about
            .opens
            .iter()
            .find_map(opens)
            .or_else(|| (role == Role::Terminal).then(terminal).flatten())
            .or_else(|| about.known.iter().find_map(|id| called(id)))
            .or_else(|| programs.iter().filter(shown).find(is_such))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Defaults, Role};
    use crate::{Folders, installed};

    #[test]
    fn what_somebody_has_chosen_comes_first() {
        let data = std::env::temp_dir().join(format!("plumora-usual-{}", std::process::id()));
        fs::create_dir_all(data.join("applications")).unwrap();
        for (id, more) in [
            ("a.hidden", "Categories=WebBrowser;\nNoDisplay=true"),
            ("firefox", "Categories=WebBrowser;"),
            ("other", "Categories=Network;WebBrowser;"),
            ("term", "Categories=TerminalEmulator;"),
            ("term2", "Categories=TerminalEmulator;"),
            ("words", "Categories=TextEditor;"),
        ] {
            let text = format!("[Desktop Entry]\nType=Application\nName=A\nExec=true\n{more}\n");
            fs::write(data.join("applications").join(format!("{id}.desktop")), text).unwrap();
        }
        let folders = Folders::new(vec![data.clone()], None);
        let programs = installed(&folders, &[]);
        let find = |defaults: &Defaults, role| defaults.of(role, &programs).map(|program| program.id.as_str());
        let none = Defaults::read(&folders);
        assert_eq!(find(&none, Role::Browser), Some("firefox"));
        assert_eq!((find(&none, Role::Terminal), find(&none, Role::Editor)), (Some("term"), Some("words")));
        assert_eq!(find(&none, Role::Files), None);
        let list =
            "[Default Applications]\nx-scheme-handler/https=gone.desktop;other.desktop;\ntext/plain=firefox.desktop\n";
        fs::write(data.join("applications/mimeapps.list"), list).unwrap();
        let mut chosen = Defaults::read(&folders);
        chosen.terminals.push("# mine\ngone.desktop\nterm2.desktop:new\n".into());
        fs::remove_dir_all(&data).unwrap();
        assert_eq!((find(&chosen, Role::Browser), find(&chosen, Role::Editor)), (Some("other"), Some("firefox")));
        assert_eq!(find(&chosen, Role::Terminal), Some("term2"));
        assert_eq!((Role::called("browser"), Role::called("Browser")), (Some(Role::Browser), None));
    }
}
