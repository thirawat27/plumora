//! The programs that are installed, with their icons in the theme that somebody has chosen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use plumora_base::complain;
use plumora_link::{Act, Crash, CrashAct, Drawn, Ended, Sign, Talk, socket};
use plumora_programs::{
    Changes, Defaults, Folders, Icons, Kind, Program, Role, Start, Why, installed, kinds, of_window, on_crash,
};
use plumora_words::Language;

use crate::pictures::{Icon, PROGRAM};

/// More icons are not remembered.
const MOST_KNOWN: usize = 4000;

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
        let changes = changes.map_err(|error| complain!("plumora: new programs are not seen: {error}")).ok();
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
            complain!("plumora: new programs are not seen any more: {error}");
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

    /// The one that somebody has chosen for this, or that is usual.
    pub fn of_role(&self, role: Role) -> Option<&Program> {
        self.defaults.of(role, &self.all)
    }

    /// All that could be chosen for it.
    pub fn for_role(&self, role: Role) -> Vec<&Program> {
        role.programs(&self.all)
    }

    /// The kinds of files that they open. It reads many files.
    pub fn kinds(&self) -> Vec<Kind> {
        let languages: Vec<&str> = self.languages.iter().map(String::as_str).collect();
        kinds(&self.folders, &self.all, &languages)
    }

    /// What another thread needs to ask for the [kind of a file](plumora_programs::kind_of).
    pub fn of_kinds(&self) -> (Folders, Vec<String>) {
        (self.folders.clone(), self.languages.clone())
    }

    /// The one that is chosen for a kind of files, such as `image/png`.
    pub fn of_kind(&self, kind: &str) -> Option<&Program> {
        self.defaults.of_kind(kind, &self.all)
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

    /// What its program says, or else the icon of the program itself.
    pub fn icon_of_sign(&self, sign: &Sign, pixels: u32) -> Icon {
        self.icon_drawn(&sign.icon, pixels).unwrap_or_else(|| self.icon_of_window(&sign.id, pixels))
    }

    /// The theme of the person comes before the folder of the program.
    pub fn icon_drawn(&self, drawn: &Drawn, pixels: u32) -> Option<Icon> {
        let Drawn { name, folder, pixels: own } = drawn;
        let named = Some(name).filter(|name| !name.is_empty()).and_then(|name| {
            let found = self.icon_called(name, pixels);
            if found != Icon::Drawing(PROGRAM) {
                return Some(found);
            }
            if !folder.starts_with('/') || name.contains('/') {
                return None;
            }
            let key = (format!("{folder}/{name}"), pixels);
            let find = || {
                let file = inside(Path::new(folder), &["png", "svg", "xpm"].map(|end| format!("{name}.{end}")), 4);
                file.map_or(Icon::Drawing(PROGRAM), |file| Icon::File(file.into(), self.age))
            };
            let mut known = self.known.borrow_mut();
            // Some programs make a new file for each change.
            if known.len() > MOST_KNOWN {
                known.clear();
            }
            Some(known.entry(key).or_insert_with(find).clone()).filter(|icon| *icon != Icon::Drawing(PROGRAM))
        });
        named.or_else(|| own.clone().map(|own| Icon::Pixels(Arc::new(own))))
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

/// Below the folder in which a program keeps its own icons. Some have the whole tree of a theme there.
fn inside(folder: &Path, names: &[String], deepest: usize) -> Option<PathBuf> {
    /// Nobody needs more for a few icons.
    const MOST: usize = 200;
    let here = names.iter().map(|name| folder.join(name)).find(|file| file.is_file());
    if here.is_some() || deepest == 0 {
        return here;
    }
    let mut folders: Vec<PathBuf> =
        fs::read_dir(folder).ok()?.take(MOST).flatten().map(|it| it.path()).filter(|it| it.is_dir()).collect();
    // `scalable` and the large sizes come last.
    let size = |path: &PathBuf| {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u32>().unwrap_or(u32::MAX)
    };
    folders.sort_by_key(size);
    folders.iter().rev().find_map(|folder| inside(folder, names, deepest - 1))
}

/// In the menu of a program, on a computer with two of them.
pub const OTHER_CARD: &str = plumora_words::to_say("Open with the other graphics card");

/// Starts it, and says in the log why it does not.
pub fn start(program: &Program, how: &Start) {
    if let Err(error) = program.start(how) {
        complain!("plumora: {error}");
    }
}

/// Tells the daemon of the programs that this one has started and that end by themselves.
pub(crate) fn tell_crashes() {
    on_crash(|crashed| {
        let how = match crashed.why {
            Why::Signal(number) => Ended::Signal(number),
            Why::Code(number) => Ended::Code(number),
        };
        let crash = Crash {
            number: 0,
            program: crashed.program,
            name: crashed.name,
            file: crashed.file.to_string_lossy().into_owned(),
            process: crashed.process,
            how,
            time: 0,
            long: crashed.after.as_secs(),
            times: 1,
            is_part: false,
            record: None,
        };
        // A connection of its own: that of the desktop belongs to the thread that draws.
        let told = socket().and_then(|place| {
            let told = Talk::begin(&place).and_then(|mut talk| talk.act(Act::Crash(CrashAct::Tell(crash))));
            told.map_err(|error| error.to_string())
        });
        if let Err(error) = told {
            complain!("plumora: nobody hears that a program has ended by itself: {error}");
        }
    });
}

fn read(folders: &Folders, languages: &[String]) -> Vec<Program> {
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    installed(folders, &languages)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use plumora_link::{Drawn, Pixels, Sign};
    use plumora_programs::Folders;
    use plumora_words::Language;

    use super::Programs;
    use crate::pictures::{Icon, PROGRAM};

    #[test]
    fn a_sign_has_the_icon_that_its_program_says() {
        let data = std::env::temp_dir().join(format!("plumora-signs-{}", std::process::id()));
        let (own, deep) = (data.join("own"), data.join("own/hicolor/22x22/apps"));
        for folder in [&data.join("pixmaps"), &deep] {
            fs::create_dir_all(folder).unwrap();
        }
        for file in [data.join("pixmaps/known.svg"), own.join("known.png"), own.join("flat.png"), deep.join("deep.svg")]
        {
            fs::write(file, "").unwrap();
        }
        let programs =
            Programs::new(Folders::new(vec![data.clone()], None), &Language::from_locale("C"), "none".into());
        let pixels = Pixels { size: (1, 1), bytes: vec![1; 4] };
        let icon = |name: &str, pixels: Option<Pixels>| {
            let folder = own.to_str().unwrap().to_string();
            programs.icon_drawn(&Drawn { name: name.into(), folder, pixels }, 22)
        };
        let file = |path: std::path::PathBuf| Some(Icon::File(path.into(), 0));
        assert_eq!(icon("known", None), file(data.join("pixmaps/known.svg")));
        assert_eq!(icon("flat", None), file(own.join("flat.png")));
        assert_eq!(icon("deep", None), file(deep.join("deep.svg")));
        assert_eq!(icon("../own/flat", None), None);
        assert_eq!(icon("none", Some(pixels.clone())), Some(Icon::Pixels(pixels.into())));
        let sign = Sign { id: "known".into(), ..Sign::default() };
        assert_eq!(Some(programs.icon_of_sign(&sign, 22)), file(data.join("pixmaps/known.svg")));
        fs::remove_dir_all(&data).unwrap();
    }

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
