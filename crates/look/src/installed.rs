//! The programs that are installed, with their icons in the theme that somebody has chosen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::os::fd::{AsFd, BorrowedFd};

use plumora_programs::{Changes, Defaults, Folders, Icons, Program, Role, Start, installed, of_window};
use plumora_words::Language;

use crate::pictures::{Icon, PROGRAM};

pub struct Programs {
    folders: Folders,
    languages: Vec<String>,
    /// Nothing if the system cannot tell. Then they stay as they are.
    changes: Option<Changes>,
    all: Vec<Program>,
    defaults: Defaults,
    theme: String,
    icons: RefCell<Icons>,
    /// By their names and their sizes in pixels, also those that are not there.
    known: RefCell<HashMap<(String, u32), Icon>>,
    /// Goes up when a file may have become another one.
    age: u32,
}

impl Programs {
    pub(crate) fn new(folders: Folders, language: &Language, theme: String) -> Self {
        // Before the first look, so that nothing is missed.
        let changes = Changes::new(&folders);
        let changes = changes.map_err(|error| eprintln!("plumora: new programs are not seen: {error}")).ok();
        let languages = language.names();
        Self {
            all: read(&folders, &languages),
            defaults: Defaults::read(&folders),
            icons: RefCell::new(Icons::new(&folders, &theme)),
            known: RefCell::default(),
            age: 0,
            folders,
            languages,
            changes,
            theme,
        }
    }

    pub(crate) fn file(&self) -> Option<BorrowedFd<'_>> {
        self.changes.as_ref().map(AsFd::as_fd)
    }

    /// Looks again if something was installed or removed, or if the theme is another one. Whether that is so.
    pub(crate) fn take(&mut self, theme: String) -> bool {
        let changed = self.changes.as_mut().map(Changes::changed).unwrap_or(Ok(false));
        let is_new = changed.unwrap_or_else(|error| {
            eprintln!("plumora: new programs are not seen any more: {error}");
            self.changes = None;
            false
        });
        if is_new {
            self.all = read(&self.folders, &self.languages);
            self.defaults = Defaults::read(&self.folders);
            self.age += 1;
        }
        if is_new || self.theme != theme {
            self.theme = theme;
            self.icons = RefCell::new(Icons::new(&self.folders, &self.theme));
            self.known.borrow_mut().clear();
            return true;
        }
        false
    }

    pub fn all(&self) -> &[Program] {
        &self.all
    }

    /// By its id, or by a word for what it does, such as `browser`.
    pub fn called(&self, name: &str) -> Option<&Program> {
        let known = self.all.iter().find(|program| program.id == name);
        known.or_else(|| self.defaults.of(Role::called(name)?, &self.all))
    }

    /// Whose window it is.
    pub fn of_window(&self, app_id: &str) -> Option<&Program> {
        of_window(&self.all, app_id)
    }

    pub fn icon(&self, program: &Program, pixels: u32) -> Icon {
        let name = if program.icon.is_empty() { &program.id } else { &program.icon };
        self.icon_called(name, pixels)
    }

    /// Also for a window of which nobody knows the program: its icon often has the same name.
    pub fn icon_of_window(&self, app_id: &str, pixels: u32) -> Icon {
        match self.of_window(app_id) {
            Some(program) => self.icon(program, pixels),
            None => self.icon_called(app_id, pixels),
        }
    }

    pub fn icon_called(&self, name: &str, pixels: u32) -> Icon {
        let mut known = self.known.borrow_mut();
        let key = (name.to_string(), pixels);
        let find = || {
            let mut icons = self.icons.borrow_mut();
            let file = icons.find(name, pixels).or_else(|| icons.find(&name.to_lowercase(), pixels));
            file.map_or(Icon::Drawing(PROGRAM), |file| Icon::File(file.into(), self.age))
        };
        known.entry(key).or_insert_with(find).clone()
    }
}

/// Starts it, and says in the log why it does not.
pub fn start(program: &Program, how: &Start) {
    if let Err(error) = program.start(how) {
        eprintln!("plumora: {error}");
    }
}

fn read(folders: &Folders, languages: &[String]) -> Vec<Program> {
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    installed(folders, &languages)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use plumora_programs::Folders;
    use plumora_words::Language;

    use super::Programs;
    use crate::pictures::{Icon, PROGRAM};

    #[test]
    fn a_window_has_the_icon_and_the_name_of_its_program() {
        let data = std::env::temp_dir().join(format!("plumora-installed-{}", std::process::id()));
        for folder in ["applications", "pixmaps"] {
            fs::create_dir_all(data.join(folder)).unwrap();
        }
        let entry = "[Desktop Entry]\nType=Application\nName=Web\nName[th]=เว็บ\nExec=true\nIcon=globe\n";
        let entry = format!("{entry}Categories=WebBrowser;\n");
        fs::write(data.join("applications/org.a.Web.desktop"), entry).unwrap();
        for icon in ["globe", "lonely"] {
            fs::write(data.join(format!("pixmaps/{icon}.svg")), "").unwrap();
        }
        let folders = Folders::new(vec![data.clone()], None);
        let mut programs = Programs::new(folders, &Language::from_locale("th_TH.UTF-8"), "none".into());
        let file = |name: &str, age| Icon::File(data.join("pixmaps").join(name).into(), age);
        assert_eq!(programs.called("browser").map(|program| program.name.as_str()), Some("เว็บ"));
        assert_eq!(programs.called("org.a.Web"), programs.of_window("org.a.web"));
        assert_eq!(programs.icon_of_window("org.a.Web", 32), file("globe.svg", 0));
        assert_eq!(programs.icon_of_window("Lonely", 32), file("lonely.svg", 0));
        assert_eq!(programs.icon_of_window("", 32), Icon::Drawing(PROGRAM));
        assert_eq!((programs.called("terminal"), programs.called("")), (None, None));
        assert!(!programs.take("none".into()) && programs.take("other".into()));
        fs::remove_file(data.join("applications/org.a.Web.desktop")).unwrap();
        // It waits for more, because an installation changes many files.
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !programs.take("other".into()) {
            assert!(std::time::Instant::now() < end, "nobody has heard it");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(programs.all().is_empty());
        assert_eq!(programs.icon_of_window("lonely", 32), file("lonely.svg", 1));
        fs::remove_dir_all(&data).unwrap();
    }
}
