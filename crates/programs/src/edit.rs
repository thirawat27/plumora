//! What somebody has changed of a program for himself: its name, how it starts, and whether the menus have it. The changed
//! file lies in his own folder and also has what was there before, so that it can be set back.

use std::{fs, io};

use crate::entry::{Entry, written};
use crate::exec::Line;
use crate::files::{programs_in, text_of};
use crate::folders::Folders;
use crate::program::{LARGEST, Program};

const PART: &str = "[Desktop Entry]";
/// Stands before what was there. A key that was not there has nothing behind it.
const WAS: &str = "X-Plumora-Was-";
const NAME: &str = "Name";
const LINE: &str = "Exec";
const HIDDEN: &str = "NoDisplay";

/// What somebody can change of a program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    pub name: String,
    /// The command with which it starts.
    pub line: String,
    pub is_shown: bool,
}

impl Program {
    pub fn edit(&self) -> Edit {
        Edit { name: self.name.clone(), line: self.line.clone(), is_shown: self.is_shown }
    }

    /// As it is without the changes. Nothing if there are none.
    pub fn before_edit(&self, languages: &[&str]) -> Option<Edit> {
        let text = text_of(&self.file, LARGEST)?;
        let before = without_changes(&text);
        (before != text).then(|| self.of_same(&before, languages)).flatten().map(|it| it.edit())
    }

    /// Changes it for whoever is logged in, or sets it back if that is how it was.
    pub fn change(&self, folders: &Folders, languages: &[&str], to: &Edit) -> io::Result<()> {
        let broken = |why: &str| io::Error::new(io::ErrorKind::InvalidInput, why.to_string());
        if to.name.trim().is_empty() || (to.name.clone() + &to.line).contains(char::is_control) {
            return Err(broken("that is no name and no command"));
        }
        if Line::read(&to.line).and_then(|line| line.commands(&[], &self.about())).is_err() {
            return Err(broken("nothing could start like that"));
        }
        let gone = || io::Error::new(io::ErrorKind::NotFound, "the file of the program has gone");
        let before = without_changes(&text_of(&self.file, LARGEST).ok_or_else(gone)?);
        let was = self.of_same(&before, languages).ok_or_else(gone)?.edit();
        let mut changes = Vec::new();
        if to.name.trim() != was.name {
            changes.push((NAME, written(to.name.trim())));
        }
        if to.line != was.line {
            changes.push((LINE, written(&to.line)));
        }
        if to.is_shown != was.is_shown {
            changes.push((HIDDEN, (!to.is_shown).to_string()));
        }
        let mut places = folders.applications();
        let own = places.next().ok_or_else(|| io::Error::other("HOME is not set"))?;
        let is_own = self.file.starts_with(&own);
        let mut is_elsewhere =
            || places.any(|folder| programs_in(&folder, &mut |_| {}).iter().any(|(id, _)| *id == self.id));
        if changes.is_empty() && is_own && is_elsewhere() {
            return fs::remove_file(&self.file);
        }
        let file = if is_own { self.file.clone() } else { own.join(format!("{}.desktop", self.id)) };
        plumora_base::write_whole(&file, with_changes(&before, &changes).as_bytes())
    }

    fn of_same(&self, text: &str, languages: &[&str]) -> Option<Self> {
        Entry::read(text).part("Desktop Entry")?;
        Self::of_text(&self.id, &self.file, text, languages)
    }
}

/// Each line, and whether it belongs to the program itself and not to one of its actions.
pub(crate) fn lines(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut is_inside = false;
    text.lines().map(move |line| {
        let is_head = line.trim_start().starts_with('[');
        if is_head {
            is_inside = line.trim() == PART;
        }
        (line, is_inside && !is_head)
    })
}

/// `Name` of `Name[th]=ไฟล์`.
pub(crate) fn key(line: &str) -> &str {
    let key = line.split_once('=').map_or("", |(key, _)| key.trim());
    key.split('[').next().unwrap_or(key)
}

fn without_changes(text: &str) -> String {
    let changed: Vec<&str> = lines(text).filter(|it| it.1).filter_map(|it| key(it.0).strip_prefix(WAS)).collect();
    let mut before = String::new();
    for (line, is_inside) in lines(text) {
        let line = match line.strip_prefix(WAS) {
            Some(was) if is_inside && was.split_once('=').is_some_and(|(_, value)| !value.is_empty()) => was,
            Some(_) if is_inside => continue,
            _ if is_inside && changed.contains(&key(line)) => continue,
            _ => line,
        };
        before.extend([line, "\n"]);
    }
    before
}

fn with_changes(text: &str, changes: &[(&str, String)]) -> String {
    let mut after = String::new();
    let mut is_begun = false;
    for (line, is_inside) in lines(text) {
        if is_inside && changes.iter().any(|(changed, _)| *changed == key(line)) {
            after.push_str(WAS);
        }
        after.extend([line, "\n"]);
        if line.trim() == PART && !std::mem::replace(&mut is_begun, true) {
            for (changed, value) in changes {
                if !lines(text).any(|(line, is_inside)| is_inside && key(line) == *changed) {
                    after.extend([WAS, changed, "=\n"]);
                }
                after.extend([changed, "=", value.as_str(), "\n"]);
            }
        }
    }
    after
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{Edit, with_changes, without_changes};
    use crate::folders::Folders;
    use crate::program::{Program, installed};

    const FILES: &str = "[Desktop Entry]\nType=Application\nName=Files\nName[th]=ไฟล์\nExec=sh %U\nActions=new;\n\
                         [Desktop Action new]\nName=New\nExec=sh -n\n";

    #[test]
    fn changes_can_be_taken_back() {
        let changes = [("Name", "ของฉัน".to_string()), ("NoDisplay", "true".to_string())];
        let changed = with_changes(FILES, &changes);
        assert!(changed.contains("\nName=ของฉัน\n") && changed.contains("\nX-Plumora-Was-Name[th]=ไฟล์\n"));
        assert!(changed.contains("[Desktop Action new]\nName=New\n"), "an action is not the program");
        assert_eq!(without_changes(&changed), FILES);
        assert_eq!(without_changes(FILES), FILES);
        assert_eq!(with_changes(FILES, &[]), FILES);
    }

    #[test]
    fn the_file_of_the_system_stays_as_it_is() {
        let disk = std::env::temp_dir().join(format!("plumora-edit-{}", std::process::id()));
        let (own, system) = (disk.join("own"), disk.join("system"));
        let write = |folder: &PathBuf, name: &str| {
            let file = folder.join("applications").join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, FILES).unwrap();
            file
        };
        let (files, mine) = (write(&system, "org/files.desktop"), write(&own, "mine.desktop"));
        let folders = Folders::new(vec![own.clone(), system], None);
        let find = |id: &str| -> Program {
            installed(&folders, &["th"]).into_iter().find(|program| program.id == id).unwrap()
        };
        let program = find("org-files");
        assert_eq!((program.edit().name.as_str(), program.before_edit(&["th"])), ("ไฟล์", None));
        let to = Edit { name: "  แฟ้ม ".into(), line: r"sh -c 'a\b' %U".into(), is_shown: false };
        program.change(&folders, &["th"], &to).unwrap();
        let changed = find("org-files");
        assert_eq!(changed.edit(), Edit { name: "แฟ้ม".into(), ..to });
        assert_eq!(changed.actions[0].name, "New");
        assert_eq!(changed.before_edit(&["th"]), Some(program.edit()));
        assert_eq!(fs::read_to_string(&files).unwrap(), FILES);
        // Only the name is changed now, and then nothing: the file of the system counts again.
        changed.change(&folders, &["th"], &Edit { name: "แฟ้ม".into(), ..program.edit() }).unwrap();
        assert!(find("org-files").is_shown);
        find("org-files").change(&folders, &["th"], &program.edit()).unwrap();
        assert_eq!(find("org-files").file, files);
        // One that only this person has must not go with its changes.
        let own_one = find("mine");
        own_one.change(&folders, &["th"], &Edit { is_shown: false, ..own_one.edit() }).unwrap();
        assert!(!find("mine").is_shown && find("mine").is_for_people, "it still opens files");
        find("mine").change(&folders, &["th"], &own_one.edit()).unwrap();
        assert_eq!(fs::read_to_string(&mine).unwrap(), FILES);
        for (name, line) in [(" ", "sh"), ("a", ""), ("a\nExec=b", "sh"), ("a", "sh 'open")] {
            let to = Edit { name: name.into(), line: line.into(), is_shown: true };
            assert!(find("mine").change(&folders, &["th"], &to).is_err(), "{name} {line}");
        }
        fs::remove_dir_all(&disk).unwrap();
    }
}
