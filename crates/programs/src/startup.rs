//! The programs that start with the login. Their files are in the folder `autostart`, where all desktops look.

use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

use crate::entry::Entry;
use crate::files::programs_in;
use crate::folders::Folders;
use crate::program::{Program, is_for_us, is_gone};

const FOLDER: &str = "autostart";
const PART: &str = "[Desktop Entry]";
/// Some desktops write the second one, and it means the opposite.
const OFF: &str = "Hidden";
const ON: &str = "X-GNOME-Autostart-enabled";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startup {
    pub program: Program,
    /// It is on the list, but somebody has turned it off.
    pub is_on: bool,
    /// Only this person has it, so it can be taken from the list.
    pub is_own: bool,
}

/// All that this desktop would start, by their names.
pub fn startup(folders: &Folders, languages: &[&str]) -> Vec<Startup> {
    let own = folders.own_choices().map(|folder| folder.join(FOLDER));
    let mut found: BTreeMap<String, (std::path::PathBuf, bool)> = BTreeMap::new();
    for folder in folders.all_choices().iter().map(|folder| folder.join(FOLDER)) {
        for (id, path) in programs_in(&folder, &mut |_| {}) {
            // The first one counts, and those behind it only tell that it is not from this person alone.
            let is_own = own.as_ref() == Some(&folder);
            found.entry(id).and_modify(|(_, only)| *only = false).or_insert((path, is_own));
        }
    }
    let read = |(id, (path, is_own)): (String, (std::path::PathBuf, bool))| {
        let text = fs::read_to_string(&path).ok()?;
        let entry = Entry::read(&text);
        let part = entry.part("Desktop Entry")?;
        if is_gone(part) || !is_for_us(part) {
            return None;
        }
        let is_on = !part.yes(OFF) && part.raw(ON) != Some("false");
        Some(Startup { program: Program::of_text(&id, &path, &text, languages)?, is_on, is_own })
    };
    let mut all: Vec<Startup> = found.into_iter().filter_map(read).collect();
    all.sort_by_key(|it| it.program.name.to_lowercase());
    all
}

impl Startup {
    /// Turns it on or off for this person, whoever has put it on the list.
    pub fn set(&self, folders: &Folders, is_on: bool) -> io::Result<()> {
        write(folders, &self.program, is_on)
    }

    /// Takes one that only this person has from the list.
    pub fn remove(&self) -> io::Result<()> {
        if !self.is_own {
            return Err(io::Error::other("it belongs to the system"));
        }
        fs::remove_file(&self.program.file)
    }
}

/// Starts this program with each login from now on.
pub fn add_startup(folders: &Folders, program: &Program) -> io::Result<()> {
    write(folders, program, true)
}

fn write(folders: &Folders, program: &Program, is_on: bool) -> io::Result<()> {
    let folder = folders.own_choices().ok_or_else(|| io::Error::other("HOME is not set"))?.join(FOLDER);
    let text = fs::read_to_string(&program.file)?;
    let file = folder.join(Path::new(&format!("{}.desktop", program.id)));
    plumora_base::write_whole(&file, turned(&text, is_on).as_bytes())
}

/// The same file, but on or off.
fn turned(text: &str, is_on: bool) -> String {
    let mut is_inside = false;
    let mut lines = String::new();
    for line in text.lines() {
        let key = line.split_once('=').map(|(key, _)| key.trim());
        if is_inside && key.is_some_and(|key| key == OFF || key == ON) {
            continue;
        }
        lines.push_str(line);
        lines.push('\n');
        if line.trim_start().starts_with('[') {
            is_inside = line.trim() == PART;
            if is_inside && !is_on {
                lines.push_str(OFF);
                lines.push_str("=true\n");
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{add_startup, startup, turned};
    use crate::folders::Folders;

    #[test]
    fn a_file_is_turned_off_and_on() {
        let text = "# a\n[Desktop Entry]\nName=A\nHidden = false\n[Desktop Action b]\nHidden=true\n";
        let off = "# a\n[Desktop Entry]\nHidden=true\nName=A\n[Desktop Action b]\nHidden=true\n";
        assert_eq!(turned(text, false), off);
        assert_eq!(turned(off, true), "# a\n[Desktop Entry]\nName=A\n[Desktop Action b]\nHidden=true\n");
        let gnome = "[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n";
        assert_eq!(turned(gnome, true), "[Desktop Entry]\n");
    }

    #[test]
    fn the_own_file_counts_and_the_system_stays_as_it_is() {
        let disk = std::env::temp_dir().join(format!("plumora-startup-{}", std::process::id()));
        let (own, system) = (disk.join("own"), disk.join("system"));
        let folders = Folders::with_choices(vec![own.clone(), system.clone()]);
        let write = |name: &str, more: &str| {
            let file = system.join("autostart").join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            let line = name.trim_end_matches(".desktop");
            fs::write(file, format!("[Desktop Entry]\nType=Application\nName={line}\nExec=sh\n{more}")).unwrap();
        };
        write("cloud.desktop", "NoDisplay=true\n");
        write("other.desktop", "OnlyShowIn=GNOME;\n");
        write("gone.desktop", "TryExec=no-such-program\n");
        write("quiet.desktop", "X-GNOME-Autostart-enabled=false\n");
        let now = || -> Vec<(String, bool, bool)> {
            startup(&folders, &[]).into_iter().map(|it| (it.program.id, it.is_on, it.is_own)).collect()
        };
        let is = |name: &str, on, own| (name.to_string(), on, own);
        assert_eq!(now(), [is("cloud", true, false), is("quiet", false, false)]);
        startup(&folders, &[])[0].set(&folders, false).unwrap();
        startup(&folders, &[])[1].set(&folders, true).unwrap();
        assert_eq!(now(), [is("cloud", false, false), is("quiet", true, false)]);
        assert!(!fs::read_to_string(system.join("autostart/cloud.desktop")).unwrap().contains("Hidden"));
        let mut mine = startup(&folders, &[])[0].program.clone();
        mine.id = "mine".into();
        add_startup(&folders, &mine).unwrap();
        let mine = startup(&folders, &[]).into_iter().find(|it| it.program.id == "mine").unwrap();
        assert!(mine.is_on && mine.is_own);
        mine.remove().unwrap();
        assert!(startup(&folders, &[])[0].remove().is_err());
        assert_eq!(now().len(), 2);
        fs::remove_dir_all(disk).unwrap();
    }
}
