//! Starts programs, which then have nothing to do with whoever has started them.

use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Instant;

use crate::cards::{Card, other_card};
use crate::crashed::{self, Crashed};
use crate::exec::{Line, Target, Wrong, program_in};
use crate::files::find_program;
use crate::folders::home;
use crate::program::Program;
use crate::terminal;

/// How a program is started. The default is as from the menu.
#[derive(Clone, Copy, Debug, Default)]
pub struct Start<'a> {
    /// The id of one of its actions.
    pub action: Option<&'a str>,
    pub targets: &'a [Target],
    /// With this token of `xdg-activation` its window may come to the front.
    pub token: Option<&'a str>,
    /// It uses the graphics card that it would not use otherwise.
    pub on_other_card: bool,
}

/// Why a program did not start. The words are for people; whoever has them in other languages asks for the kind.
#[derive(Debug)]
pub enum StartError {
    /// The file names a program that is not installed.
    Missing { name: String, program: String },
    /// Its file does not say how to start it.
    Broken { name: String },
    /// It has no action with this id.
    NoAction { name: String, action: String },
    /// It needs a terminal, and none is installed.
    NoTerminal { name: String },
    /// It was to open something, and opens nothing.
    OpensNothing { name: String },
    /// It opens only files that are on this computer.
    NoFile { name: String, address: String },
    /// The system said no.
    Failed { name: String, error: io::Error },
}

impl Display for StartError {
    fn fmt(&self, to: &mut Formatter) -> fmt::Result {
        match self {
            Self::Missing { name, program } => write!(to, "{name} cannot start: {program} is not installed"),
            Self::Broken { name } => write!(to, "{name} cannot start: its .desktop file does not say how"),
            Self::NoAction { name, action } => write!(to, "{name} has no action {action}"),
            Self::NoTerminal { name } => write!(to, "{name} needs a terminal, and none is installed"),
            Self::OpensNothing { name } => write!(to, "{name} does not open files"),
            Self::NoFile { name, address } => write!(to, "{name} opens only files on this computer, not {address}"),
            Self::Failed { name, error } => write!(to, "{name} cannot start: {error}"),
        }
    }
}

impl Error for StartError {}

impl Program {
    /// Starts it and does not wait. A program that takes only one file starts once for each.
    pub fn start(&self, how: &Start) -> Result<(), StartError> {
        self.start_seen(how).map(drop)
    }

    /// The same, and says which numbers its processes have.
    pub fn start_seen(&self, how: &Start) -> Result<Vec<u32>, StartError> {
        let name = || self.name.clone();
        let line = match how.action {
            None => &self.line,
            Some(id) => {
                let action = self.actions.iter().find(|it| it.id == id);
                &action.ok_or_else(|| StartError::NoAction { name: name(), action: id.to_string() })?.line
            }
        };
        let commands = Line::read(line).and_then(|it| it.commands(how.targets, &self.about()));
        let commands = commands.map_err(|wrong| match wrong {
            Wrong::Broken => StartError::Broken { name: name() },
            Wrong::OpensNothing => StartError::OpensNothing { name: name() },
            Wrong::NoFile(address) => StartError::NoFile { name: name(), address },
        })?;
        let folder = self.folder.clone().filter(|it| it.is_dir()).unwrap_or_else(home);
        let mut token = how.token;
        let card = self.card(how.on_other_card, other_card);
        let mut all = Vec::with_capacity(commands.len());
        for words in commands {
            // It counts only once.
            all.push(self.run(words, &folder, token.take(), card.as_ref())?);
        }
        Ok(all)
    }

    /// The one that does not draw the desktop, if it is for this program.
    fn card(&self, wants_other: bool, find: impl Fn() -> Option<Card>) -> Option<Card> {
        if !wants_other && !self.is_heavy {
            return None;
        }
        find().filter(|card| (self.is_heavy && card.is_strong) != wants_other)
    }

    fn run(
        &self,
        mut words: Vec<OsString>,
        folder: &Path,
        token: Option<&str>,
        card: Option<&Card>,
    ) -> Result<u32, StartError> {
        let missing = |program: &str| StartError::Missing { name: self.name.clone(), program: program.to_string() };
        // A terminal or `env` starts all the same, and nobody would hear that the program is not there.
        let mut file = None;
        if let Some(program) = program_in(&words) {
            file = Some(find_program(program, folder).ok_or_else(|| missing(program))?);
        }
        let is_terminal = self.in_terminal || self.categories.iter().any(|it| it == "TerminalEmulator");
        if self.in_terminal {
            let wanted = std::env::var("TERMINAL").ok();
            let before = terminal::before(wanted.as_deref(), |it| find_program(it, folder).is_some());
            let before = before.ok_or_else(|| StartError::NoTerminal { name: self.name.clone() })?;
            words.splice(0..0, before.into_iter().map(OsString::from));
        }
        let first = words[0].to_string_lossy();
        let place = find_program(&first, folder).ok_or_else(|| missing(&first))?;
        let told = card.map(|card| &card.told[..]).unwrap_or_default();
        let who = Who {
            program: self.id.clone(),
            name: self.name.clone(),
            file: file.unwrap_or_else(|| place.clone()),
            says_own: !is_terminal,
        };
        let started = start(&place, &words, folder, (token, told), who);
        started.map_err(|error| StartError::Failed { name: self.name.clone(), error })
    }
}

/// Starts something that has no .desktop file, such as a tool of the desktop, and does not wait. It is looked for as a
/// shell does.
pub fn run(words: &[OsString]) -> Result<(), StartError> {
    let name = words.first().map(|word| word.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = home();
    let missing = || StartError::Missing { name: name.clone(), program: name.clone() };
    let place = find_program(&name, &folder).ok_or_else(missing)?;
    let called = place.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let who = Who { program: String::new(), name: called, file: place.clone(), says_own: false };
    let started = start(&place, words, &folder, (None, &[]), who);
    started.map(drop).map_err(|error| StartError::Failed { name: name.clone(), error })
}

/// Opens a file or a folder with the program that is chosen for it.
pub fn open(path: &Path) -> Result<(), StartError> {
    let path = path.as_os_str();
    // A system can lack any of them.
    let ways: [&[&str]; 3] = [&["xdg-open"], &["gio", "open"], &["exo-open"]];
    let mut result = Err(StartError::Missing { name: path.to_string_lossy().into_owned(), program: "xdg-open".into() });
    for way in ways {
        let words: Vec<OsString> = way.iter().map(OsString::from).chain([path.into()]).collect();
        result = run(&words);
        if !matches!(result, Err(StartError::Missing { .. })) {
            break;
        }
    }
    result
}

/// Who it is, for when it ends by itself.
struct Who {
    program: String,
    name: String,
    file: PathBuf,
    /// The number with which it ends is its own, and not that of something in it.
    says_own: bool,
}

/// It is told a token, and how it finds its card.
fn start(
    place: &Path,
    words: &[OsString],
    folder: &Path,
    (token, told): (Option<&str>, &[(&str, String)]),
    who: Who,
) -> io::Result<u32> {
    let mut command = Command::new(place);
    command.arg0(&words[0]).args(&words[1..]).current_dir(folder);
    // The input of a part of the desktop is its connection to the window manager, which can do more than others may.
    // What a program prints would keep the journal of the desktop open.
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.env_remove("WAYLAND_SOCKET");
    // These were for whoever starts the program.
    command.env_remove("XDG_ACTIVATION_TOKEN").env_remove("DESKTOP_STARTUP_ID");
    if let Some(token) = token {
        command.env("XDG_ACTIVATION_TOKEN", token);
    }
    command.envs(told.iter().map(|(name, word)| (name, word)));
    // What ends the group of the desktop does not end the program.
    command.process_group(0);
    let mut child = command.spawn()?;
    let process = child.id();
    let begun = Instant::now();
    // Somebody has to hear that it has ended, or it stays as a zombie. Without a thread it goes with the desktop.
    let _ = thread::Builder::new().name("program".into()).stack_size(64 << 10).spawn(move || {
        let Ok(ended) = child.wait() else { return };
        let after = begun.elapsed();
        if let Some(why) = crashed::why(ended, after, who.says_own) {
            let Who { program, name, file, .. } = who;
            crashed::tell(Crashed { program, name, file, process, why, after });
        }
    });
    Ok(process)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Card;
    use crate::program::Program;

    #[test]
    fn only_what_wants_it_gets_the_other_card() {
        let program = |more: &str| {
            let text = format!("[Desktop Entry]\nType=Application\nName=A\nExec=a\n{more}");
            Program::of_text("a", Path::new("a.desktop"), &text, &[]).unwrap()
        };
        let card = |is_strong| move || Some(Card { told: Vec::new(), is_strong });
        let (usual, heavy) = (program(""), program("PrefersNonDefaultGPU=true\n"));
        let gets = |program: &Program, other, is_strong| program.card(other, card(is_strong)).is_some();
        assert_eq!([gets(&usual, false, true), gets(&usual, true, true)], [false, true]);
        // Who chooses the other one for a game wants the one that saves energy.
        assert_eq!([gets(&heavy, false, true), gets(&heavy, true, true)], [true, false]);
        assert_eq!([gets(&heavy, false, false), gets(&heavy, true, false)], [false, true]);
        assert!(usual.card(true, || None).is_none());
    }
}
