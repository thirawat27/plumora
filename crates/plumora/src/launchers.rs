//! What the person changes about a program of the start menu: its name, its picture, its command, its group,
//! and whether it is there. By the rules of the desktops that is a file of the person with the same name.

use crate::apps::{self, App, Group};
use crate::words::Language;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use undora_shared::files::write_whole;

const PART: &str = "Desktop Entry";
/// In every file that is made here.
const MARK: &str = "X-Plumora-Changed";

/// What can be changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launcher {
    pub name: String,
    pub icon: String,
    pub command: String,
    pub group: Option<Group>,
    /// Whether the start menu has it.
    pub shown: bool,
}

/// Where the files of the person are, and those that they had there before a change.
struct Folders {
    own: PathBuf,
    before: PathBuf,
}

fn folders() -> Option<Folders> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(Folders {
        own: home.join(".local/share/applications"),
        before: home.join(".config/plumora/launchers"),
    })
}

/// How a program is now, and whether that was changed here.
pub fn read(id: &str, language: &Language) -> Option<(Launcher, bool)> {
    let text = apps::files_of(id).into_iter().next()?.1;
    Some((parse(&text, &language.keys())?, text_has_mark(&text)))
}

fn text_has_mark(text: &str) -> bool {
    apps::values(text, PART).contains_key(MARK)
}

fn parse(text: &str, languages: &[&str]) -> Option<Launcher> {
    let values = apps::values(text, PART);
    let value = |key: &str| values.get(key).copied().unwrap_or_default().to_string();
    Some(Launcher {
        name: apps::name_in(&values, languages)?.to_string(),
        icon: value("Icon"),
        command: value("Exec"),
        group: Some(Group::of(&value("Categories"))),
        shown: !["NoDisplay", "Hidden"].iter().any(|key| values.get(key) == Some(&"true")),
    })
}

/// Writes what is new into a file of the person.
pub fn change(id: &str, new: &Launcher, language: &Language) -> Result<()> {
    let folders = folders().ok_or(ErrorKind::NotFound)?;
    change_in(&folders, id, &apps::files_of(id), new, &language.keys())
}

fn change_in(
    folders: &Folders,
    id: &str,
    files: &[(PathBuf, String)],
    new: &Launcher,
    languages: &[&str],
) -> Result<()> {
    if id.contains('/') || id.starts_with('.') {
        return Err(ErrorKind::InvalidInput.into());
    }
    let (path, shown) = files.first().ok_or(ErrorKind::NotFound)?;
    let now = parse(shown, languages).ok_or(ErrorKind::InvalidData)?;
    if now == *new {
        return Ok(());
    }
    let text = changed(&whole(shown, files), &now, new);
    let is_own = path.starts_with(&folders.own);
    if is_own && !text_has_mark(shown) {
        // The person has made this one, or a program that is for the person alone.
        std::fs::create_dir_all(&folders.before)?;
        write_whole(&folders.before.join(id), shown.as_bytes())?;
    }
    std::fs::create_dir_all(&folders.own)?;
    let own = if is_own { path.clone() } else { folders.own.join(format!("{id}.desktop")) };
    write_whole(&own, text.as_bytes())
}

/// Takes all changes back.
pub fn set_back(id: &str) -> Result<()> {
    let folders = folders().ok_or(ErrorKind::NotFound)?;
    set_back_in(&folders, id, &apps::files_of(id))
}

fn set_back_in(folders: &Folders, id: &str, files: &[(PathBuf, String)]) -> Result<()> {
    let (path, _) = files
        .first()
        .filter(|(path, text)| path.starts_with(&folders.own) && text_has_mark(text))
        .ok_or_else(|| Error::new(ErrorKind::NotFound, "nothing was changed"))?;
    let before = folders.before.join(id);
    if !before.is_file() {
        return std::fs::remove_file(path);
    }
    write_whole(path, &std::fs::read(&before)?)?;
    std::fs::remove_file(before)
}

/// The programs that were taken out of the start menu here.
pub fn hidden(language: &Language) -> Vec<App> {
    let Some(folders) = folders() else { return Vec::new() };
    let read = |(id, path): (String, PathBuf)| {
        let text = std::fs::read_to_string(&path).ok().filter(|text| text_has_mark(text))?;
        let is_hidden = !parse(&text, &[])?.shown;
        is_hidden.then(|| apps::from_text(&id, &text, &language.keys()))?
    };
    let mut hidden: Vec<App> = apps::files_below(&folders.own).into_iter().filter_map(read).collect();
    hidden.sort_by_cached_key(|app| apps::dictionary(&app.name));
    hidden
}

/// Where the file of a program is, if only the person has it.
pub fn own_file(id: &str) -> Option<PathBuf> {
    let (own, files) = (folders()?.own, apps::files_of(id));
    let is_own = files.len() == 1 && files[0].0.starts_with(&own);
    is_own.then(|| files.into_iter().next().map(|(path, _)| path))?
}

/// Puts a copy on the desktop that can be started from there.
pub fn to_desktop(id: &str) -> Result<()> {
    let (_, text) = apps::files_of(id).into_iter().next().ok_or(ErrorKind::NotFound)?;
    let folder = crate::desk::folder().ok_or(ErrorKind::NotFound)?;
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(format!("{id}.desktop"));
    if path.exists() {
        return Ok(());
    }
    write_whole(&path, text.as_bytes())?;
    crate::desk::trust(&path);
    Ok(())
}

/// The file that is shown can say less than the one of the program itself. What only that one has, such as the
/// files that the program opens, stays.
fn whole(shown: &str, files: &[(PathBuf, String)]) -> String {
    let Some((_, other)) = files.last().filter(|(_, other)| other != shown) else { return shown.to_string() };
    let known = apps::values(shown, PART);
    let mut text = shown.to_string();
    let more: Vec<_> = apps::values(other, PART)
        .into_iter()
        .filter(|(key, _)| ["MimeType", "Actions", "StartupWMClass", "StartupNotify"].contains(key))
        .filter(|(key, _)| !known.contains_key(key))
        .collect();
    for (key, value) in &more {
        text = with(&text, key, Some(value));
    }
    if more.iter().any(|(key, _)| *key == "Actions")
        && let Some(at) = other.find("\n[Desktop Action ")
    {
        text = format!("{}\n{}", text.trim_end(), &other[at..]);
    }
    text
}

fn changed(text: &str, now: &Launcher, new: &Launcher) -> String {
    let clean = |text: &str| text.trim().replace(|c: char| c.is_control(), " ");
    let mut text = text.to_string();
    if new.name != now.name {
        text = with(&text, "Name", Some(&clean(&new.name).replace('\\', "\\\\")));
    }
    if new.icon != now.icon {
        text = with(&text, "Icon", Some(&clean(&new.icon)));
    }
    if new.command != now.command {
        text = with(&text, "Exec", Some(&clean(&new.command)));
        // These would start or ask for the program as it was.
        text = with(&with(&text, "TryExec", None), "DBusActivatable", None);
    }
    if let Some(group) = new.group.filter(|_| new.group != now.group) {
        text = with(&text, "Categories", Some(group.category()));
    }
    if new.shown != now.shown {
        text = with(&text, "Hidden", None);
        text = with(&text, "NoDisplay", (!new.shown).then_some("true"));
    }
    with(&text, MARK, Some("true"))
}

/// The text with another value in its first part, or without it. What it said in other languages goes.
fn with(text: &str, key: &str, value: Option<&str>) -> String {
    let is_it = |line: &str| {
        let name = line.split_once('=').map(|(name, _)| name.trim());
        name.is_some_and(|name| {
            name.strip_prefix(key).is_some_and(|rest| rest.is_empty() || rest.starts_with('['))
        })
    };
    let (mut new, mut is_inside) = (String::new(), false);
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            is_inside = line.trim() == format!("[{PART}]");
            new += &format!("{line}\n");
            if let Some(value) = value.filter(|_| is_inside) {
                new += &format!("{key}={value}\n");
            }
        } else if !is_inside || !is_it(line) {
            new += &format!("{line}\n");
        }
    }
    new
}

/// Whether the picture of a program can be found by this name, and the names of others that have these letters.
pub fn pictures_like(wanted: &str, most: usize) -> Vec<(String, PathBuf)> {
    let wanted = wanted.trim().to_lowercase();
    if wanted.is_empty() || wanted.starts_with('/') {
        return Vec::new();
    }
    let mut names = std::collections::BTreeSet::new();
    for folder in apps::icon_folders() {
        for file in Path::new(&folder).read_dir().into_iter().flatten().flatten() {
            let path = file.path();
            let is_picture = path.extension().is_some_and(|end| end == "svg" || end == "png");
            let name = path.file_stem().and_then(|name| name.to_str()).filter(|_| is_picture);
            if let Some(name) = name.filter(|name| name.to_lowercase().contains(&wanted)) {
                names.insert((!name.to_lowercase().starts_with(&wanted), name.len(), name.to_string()));
            }
        }
    }
    let picture = |(.., name): (bool, usize, String)| Some((name.clone(), apps::icon_named(&name)?));
    names.into_iter().filter_map(picture).take(most).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDITOR: &str = "# made by hand\n[Desktop Entry]\nType=Application\nName=Editor\nName[de]=Texteditor\n\
        Icon=editor\nExec=editor %F\nTryExec=editor\nCategories=Utility;TextEditor;\nMimeType=text/plain;\n\
        Actions=new;\n\n[Desktop Action new]\nName=New\nExec=editor --new\n";

    #[test]
    fn a_change_leaves_everything_else() {
        let now = parse(EDITOR, &["de"]).unwrap();
        assert_eq!((now.name.as_str(), now.group, now.shown), ("Texteditor", Some(Group::Office), true));
        let text = changed(EDITOR, &now, &Launcher { name: "Schreiben".to_string(), ..now.clone() });
        for part in ["# made by hand", "Name=Schreiben", "MimeType=text/plain;", "TryExec=editor", "Name=New"]
        {
            assert!(text.contains(part), "{part}");
        }
        assert!(!text.contains("Texteditor") && !text.contains("Name=Editor"));
        // It is called so in every language.
        assert_eq!(parse(&text, &["th"]).unwrap().name, "Schreiben");
        assert!(text_has_mark(&text) && !text_has_mark(EDITOR));

        let new = Launcher { command: "other\n[x]".to_string(), group: Some(Group::Media), ..now.clone() };
        let text = changed(EDITOR, &now, &new);
        let read = parse(&text, &["de"]).unwrap();
        assert_eq!((read.command.as_str(), read.group), ("other [x]", Some(Group::Media)));
        assert!(!text.contains("TryExec") && text.contains("Exec=editor --new"));
    }

    #[test]
    fn a_hidden_program_comes_back() {
        let now = parse(EDITOR, &[]).unwrap();
        let hidden = changed(EDITOR, &now, &Launcher { shown: false, ..now.clone() });
        let read = parse(&hidden, &[]).unwrap();
        assert!(!read.shown);
        assert_eq!(parse(&changed(&hidden, &read, &now), &[]).unwrap(), now);
    }

    #[test]
    fn what_the_shown_file_does_not_say_is_kept() {
        let ours = "[Desktop Entry]\nType=Application\nName=Text\nIcon=our-editor\nExec=editor %F\n";
        let files = [("/ours".into(), ours.to_string()), ("/usr".into(), EDITOR.to_string())];
        let text = whole(ours, &files);
        assert_eq!(parse(&text, &["de"]).unwrap().icon, "our-editor");
        for part in ["MimeType=text/plain;", "Actions=new;", "[Desktop Action new]\nName=New"] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert_eq!(whole(ours, &files[..1]), ours);
    }

    #[test]
    fn a_change_can_be_taken_back() {
        let home = std::env::temp_dir().join(format!("undora-launchers-{}", std::process::id()));
        let folders = Folders { own: home.join("own"), before: home.join("before") };
        let own = folders.own.join("editor.desktop");
        let new = |name: &str| Launcher { name: name.to_string(), ..parse(EDITOR, &[]).unwrap() };
        let read = || std::fs::read_to_string(&own).unwrap();

        // One of the system gets a file of the person, and loses it again.
        let system = [(PathBuf::from("/usr/share/applications/editor.desktop"), EDITOR.to_string())];
        change_in(&folders, "editor", &system, &new("Editor"), &[]).unwrap();
        assert!(!own.exists());
        change_in(&folders, "editor", &system, &new("One"), &[]).unwrap();
        let files = [(own.clone(), read()), system[0].clone()];
        change_in(&folders, "editor", &files, &new("Two"), &[]).unwrap();
        assert!(read().contains("Name=Two"));
        set_back_in(&folders, "editor", &[(own.clone(), read())]).unwrap();
        assert!(!own.exists() && !folders.before.exists());

        // One that the person had becomes what it was.
        std::fs::write(&own, EDITOR).unwrap();
        for name in ["One", "Two"] {
            change_in(&folders, "editor", &[(own.clone(), read())], &new(name), &[]).unwrap();
        }
        set_back_in(&folders, "editor", &[(own.clone(), read())]).unwrap();
        assert_eq!(read(), EDITOR);
        assert!(set_back_in(&folders, "editor", &[(own.clone(), read())]).is_err());
        assert!(change_in(&folders, "../editor", &system, &new("x"), &[]).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
