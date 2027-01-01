//! What somebody has filled in, and the shortcut that comes out of it.

use std::io;
use std::path::{Path, PathBuf};

use plumora_look::programs::{Goal, Program, Shortcut, address, can_run, home, put_program};
use plumora_look::words::to_say;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Program,
    File,
    Page,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Program, Self::File, Self::Page];
}

#[derive(Debug, Default)]
pub struct Form {
    pub kind: Kind,
    pub name: String,
    /// Somebody has written the name. Until then it follows what is opened.
    pub has_own_name: bool,
    /// The command or the word to look for, the path, or the address.
    pub to: String,
    pub icon: String,
    /// The one that was chosen for a new shortcut.
    pub program: Option<Program>,
    /// The shortcut that is changed.
    pub old: Option<PathBuf>,
}

impl Form {
    pub fn of(file: PathBuf, languages: &[&str]) -> Option<Self> {
        let is = Shortcut::read(&file, languages)?;
        let (kind, to) = match is.goal {
            Goal::Program(line) => (Kind::Program, line),
            Goal::Page(page) => (Kind::Page, page),
            Goal::File(path) => (Kind::File, path.to_string_lossy().into_owned()),
        };
        Some(Self { kind, name: is.name, has_own_name: true, to, icon: is.icon, program: None, old: Some(file) })
    }

    pub fn turn(&mut self, kind: Kind) {
        let name = if self.has_own_name { std::mem::take(&mut self.name) } else { String::new() };
        *self = Self { kind, name, has_own_name: self.has_own_name, ..Self::default() };
    }

    pub fn choose(&mut self, program: &Program) {
        if !self.has_own_name {
            self.name.clone_from(&program.name);
        }
        self.icon.clone_from(if program.icon.is_empty() { &program.id } else { &program.icon });
        self.program = Some(program.clone());
    }

    /// The name that goes with what is opened, after that was written.
    pub fn follow(&mut self) {
        if self.has_own_name {
            return;
        }
        let name = match self.kind {
            Kind::Program => return,
            Kind::File => path(&self.to).file_name().map(|name| name.to_string_lossy().into_owned()),
            Kind::Page => address(&self.to).and_then(|page| {
                let host = page.split_once("://")?.1.split(['/', '?', '#', ':']).next()?;
                Some(host.strip_prefix("www.").unwrap_or(host).to_string())
            }),
        };
        self.name = name.unwrap_or_default();
    }

    /// What is still missing, or nothing if it can be made.
    pub fn lacks(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Program if self.old.is_none() && self.program.is_some() => {}
            Kind::Program if can_run(&self.to) => {}
            Kind::Program if self.old.is_none() => return Some(to_say("Choose a program from the list.")),
            Kind::Program => return Some(to_say("Nothing can start with this command.")),
            Kind::File if self.to.trim().is_empty() => return Some(to_say("Choose a file or a folder from the list.")),
            Kind::File if path(&self.to).symlink_metadata().is_err() => return Some(to_say("There is no such file")),
            Kind::File => {}
            Kind::Page if address(&self.to).is_none() => {
                return Some(to_say("Write the address of the page, such as example.com."));
            }
            Kind::Page => {}
        }
        self.name.trim().is_empty().then_some(to_say("It needs a name."))
    }

    /// Makes it in this folder, or changes the one that is there.
    pub fn finish(&self, folder: &Path) -> io::Result<PathBuf> {
        let (name, icon) = (self.name.trim().to_string(), self.icon.clone());
        let goal = match (self.kind, &self.program) {
            (Kind::Program, Some(program)) => {
                let place = put_program(folder, program)?;
                if name == program.name && icon == program.icon {
                    return Ok(place);
                }
                let own = Shortcut { name, icon, goal: Goal::Program(program.edit().line) };
                return own.change(&place);
            }
            (Kind::Program, None) => Goal::Program(self.to.trim().to_string()),
            (Kind::File, _) => Goal::File(path(&self.to)),
            (Kind::Page, _) => Goal::Page(self.to.clone()),
        };
        let shortcut = Shortcut { name, icon, goal };
        match &self.old {
            Some(old) => shortcut.change(old),
            None => shortcut.make(folder),
        }
    }
}

/// As somebody writes it: `~` is the home folder.
pub fn path(text: &str) -> PathBuf {
    let text = text.trim();
    match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => home().join(rest.trim_start_matches('/')),
        _ => PathBuf::from(text),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use plumora_look::programs::Program;

    use super::{Form, Kind, path};

    #[test]
    fn the_name_follows_until_somebody_writes_one() {
        let mut form = Form { kind: Kind::Page, to: "https://www.example.com/a".into(), ..Form::default() };
        form.follow();
        assert_eq!((form.name.as_str(), form.lacks()), ("example.com", None));
        form.to = "exam ple".into();
        form.follow();
        assert!(form.name.is_empty() && form.lacks().is_some());
        (form.name, form.has_own_name) = ("Mine".into(), true);
        form.turn(Kind::File);
        form.to = "/".into();
        form.follow();
        assert_eq!((form.name.as_str(), form.lacks()), ("Mine", None));
        form.turn(Kind::Program);
        assert!(form.lacks().is_some() && form.to.is_empty());
    }

    #[test]
    fn a_home_folder_has_a_short_name() {
        assert!(path("~/a").ends_with("a") && path("~/a").is_absolute());
        assert_eq!(path("~a"), Path::new("~a"));
        assert_eq!(path(" /b c "), Path::new("/b c"));
    }

    #[test]
    fn a_shortcut_is_made_and_changed() {
        let disk = std::env::temp_dir().join(format!("plumora-form-{}", std::process::id()));
        let (own, folder) = (disk.join("web.desktop"), disk.join("Desktop"));
        fs::create_dir_all(&disk).unwrap();
        fs::write(&own, "[Desktop Entry]\nType=Application\nName=Web\nExec=sh\nIcon=web\n").unwrap();
        let mut form = Form::default();
        form.choose(&Program::read(&own, &[]).unwrap());
        assert_eq!((form.lacks(), form.name.as_str()), (None, "Web"));
        (form.name, form.has_own_name) = ("Mine".into(), true);
        let place = form.finish(&folder).unwrap();
        let mut form = Form::of(place.clone(), &[]).unwrap();
        assert_eq!(
            (form.kind, form.name.as_str(), form.to.as_str(), form.icon.as_str()),
            (Kind::Program, "Mine", "sh", "web")
        );
        form.to = "no-such-program".into();
        assert!(form.lacks().is_some());
        (form.to, form.name) = ("sh -c true".into(), "Other".into());
        assert_eq!((form.lacks(), form.finish(&folder).unwrap()), (None, place.clone()));
        assert_eq!(Form::of(place, &[]).unwrap().name, "Other");
        fs::remove_dir_all(&disk).unwrap();
    }
}
