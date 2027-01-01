//! The programs from their .desktop files.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::entry::{Entry, Part, list, plain, shown};
use crate::exec::{About, Line, program_in};
use crate::files::{find_program, programs_in, text_of};
use crate::folders::Folders;

/// How files call this desktop.
const DESKTOP: &str = "Plumora";
/// No file of a program is larger, not even with a hundred languages.
pub(crate) const LARGEST: u64 = 1 << 20;
/// What the file said before somebody hid the program: see `edit`.
const WAS_HIDDEN: &str = "X-Plumora-Was-NoDisplay";
/// They run the programs of others, so their name says nothing about a window.
const RUNNERS: [&str; 10] = ["sh", "bash", "python", "python3", "perl", "java", "flatpak", "snap", "steam", "wine"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The name of its file: `org.gnome.Nautilus`.
    pub id: String,
    pub file: PathBuf,
    /// In the language of the person.
    pub name: String,
    /// The name without a language, by which many people search too.
    pub plain_name: String,
    /// What kind of program it is, such as "Web Browser". Often empty.
    pub generic: String,
    /// In the language of the person, and those without a language.
    pub keywords: Vec<String>,
    pub categories: Vec<String>,
    /// The kinds of files and addresses that it opens, such as `text/plain`.
    pub opens: Vec<String>,
    /// For [`Icons::find`](crate::Icons::find). If it is empty, there can be one with the name of the id.
    pub icon: String,
    /// Whether a menu has it. The others can have windows, too.
    pub is_shown: bool,
    /// Whether people use it: also one that somebody only does not want to see in the menu.
    pub is_for_people: bool,
    pub actions: Vec<Action>,
    pub(crate) in_terminal: bool,
    /// It wants the faster graphics card, such as a game.
    pub(crate) is_heavy: bool,
    /// How it starts, as in the file.
    pub(crate) line: String,
    /// Where it starts.
    pub(crate) folder: Option<PathBuf>,
    /// What its windows are called, if the file says so.
    pub(crate) window: String,
    /// The last part of its id.
    pub(crate) short: String,
    /// The name of what is started, if that says something.
    pub(crate) command: String,
}

/// Something that a program can do right away, such as "New Window".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub(crate) line: String,
}

/// All programs that are installed, by their ids, with names in the first of the languages that they know, such as
/// `["th_TH", "th"]`. Also those that no menu shows, because they can have windows.
pub fn installed(folders: &Folders, languages: &[&str]) -> Vec<Program> {
    let mut found = BTreeMap::new();
    for folder in folders.applications() {
        for (id, path) in programs_in(&folder, &mut |_| {}) {
            // The first one counts, whatever is in it: people hide programs with an empty file.
            found.entry(id).or_insert_with_key(|id| read(id, &path, languages));
        }
    }
    found.into_values().flatten().collect()
}

impl Program {
    /// The program of a file that is somewhere else, such as on the desktop.
    pub fn read(file: &Path, languages: &[&str]) -> Option<Self> {
        read(file.file_stem()?.to_str()?, file, languages)
    }

    /// The program of a file with this text, also if somebody has hidden it.
    pub(crate) fn of_text(id: &str, file: &Path, text: &str, languages: &[&str]) -> Option<Self> {
        of_entry(id, file, &Entry::read(text), languages)
    }

    /// Whether it opens files or addresses.
    pub fn opens_files(&self) -> bool {
        Line::read(&self.line).is_ok_and(|it| it.opens())
    }

    pub(crate) fn about(&self) -> About<'_> {
        About { name: &self.name, icon: &self.icon, file: &self.file }
    }
}

fn read(id: &str, path: &Path, languages: &[&str]) -> Option<Program> {
    let text = text_of(path, LARGEST)?;
    let entry = Entry::read(&text);
    let part = entry.part("Desktop Entry")?;
    if part.yes("Hidden") || is_gone(part) { None } else { of_entry(id, path, &entry, languages) }
}

fn of_entry(id: &str, path: &Path, entry: &Entry, languages: &[&str]) -> Option<Program> {
    let part = entry.part("Desktop Entry")?;
    if part.raw("Type") != Some("Application") {
        return None;
    }
    let name = local(part, "Name", languages);
    let line = part.text("Exec")?;
    if name.is_empty() {
        return None;
    }
    let mut keywords = list(part.local("Keywords", languages).unwrap_or_default());
    for word in part.list("Keywords") {
        if !keywords.contains(&word) {
            keywords.push(word);
        }
    }
    let plain_name = part.raw("Name").map(shown).filter(|it| !it.is_empty()).unwrap_or_else(|| name.clone());
    let icon = local(part, "Icon", languages);
    let mut program = Program {
        id: id.to_string(),
        file: path.to_path_buf(),
        plain_name,
        generic: local(part, "GenericName", languages),
        keywords,
        categories: part.list("Categories"),
        opens: part.list("MimeType"),
        icon,
        is_shown: !part.yes("NoDisplay") && is_for_us(part),
        is_for_people: (!part.yes("NoDisplay") || is_hidden_by_somebody(part)) && is_for_us(part),
        actions: actions(entry, part, languages),
        in_terminal: part.yes("Terminal"),
        is_heavy: part.yes("PrefersNonDefaultGPU") || part.yes("X-KDE-RunOnDiscreteGpu"),
        folder: part.text("Path").map(PathBuf::from).filter(|it| it.is_absolute()),
        window: part.text("StartupWMClass").unwrap_or_default(),
        short: short(id, path).to_lowercase(),
        command: String::new(),
        name,
        line,
    };
    program.command = command(&program).unwrap_or_default();
    Some(program)
}

fn local(part: &Part, key: &str, languages: &[&str]) -> String {
    part.local(key, languages).map(shown).unwrap_or_default()
}

fn is_hidden_by_somebody(part: &Part) -> bool {
    part.raw(WAS_HIDDEN).is_some() && !part.yes(WAS_HIDDEN)
}

/// Whether its file is there without the program.
pub(crate) fn is_gone(part: &Part) -> bool {
    part.text("TryExec").is_some_and(|it| find_program(&it, Path::new("/")).is_none())
}

pub(crate) fn is_for_us(part: &Part) -> bool {
    let names_us = |key: &str| part.list(key).iter().any(|it| it == DESKTOP);
    (part.raw("OnlyShowIn").is_none() || names_us("OnlyShowIn")) && !names_us("NotShowIn")
}

fn actions(entry: &Entry, part: &Part, languages: &[&str]) -> Vec<Action> {
    let read = |id: String| {
        let part = entry.part(&format!("Desktop Action {id}"))?;
        let name = local(part, "Name", languages);
        let line = part.raw("Exec").map(plain)?;
        (!name.is_empty() && !line.is_empty()).then(|| Action { id, name, icon: local(part, "Icon", languages), line })
    };
    part.list("Actions").into_iter().filter_map(read).collect()
}

/// `Nautilus` of `org.gnome.Nautilus`. A snap has its own name before that of the program: `firefox_firefox`.
fn short<'a>(id: &'a str, path: &Path) -> &'a str {
    let sign = if path.components().any(|it| it.as_os_str() == "snapd") { '_' } else { '.' };
    id.rsplit(sign).next().unwrap_or(id)
}

fn command(program: &Program) -> Option<String> {
    let words = Line::read(&program.line).ok()?.commands(&[], &program.about()).ok()?.pop()?;
    let name = Path::new(program_in(&words)?).file_name()?.to_str()?.to_lowercase();
    (!RUNNERS.contains(&name.as_str())).then_some(name)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Disk(PathBuf);

    impl Disk {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("plumora-programs-{}-{name}", std::process::id())))
        }

        fn write(&self, path: &str, text: impl AsRef<[u8]>) -> PathBuf {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        fn ids(&self) -> Vec<String> {
            let folders = Folders::new(vec![self.0.join("own"), self.0.join("system")], None);
            installed(&folders, &[]).into_iter().map(|it| it.id).collect()
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const SMALL: &str = "[Desktop Entry]\nType=Application\nName=A\nExec=a\n";

    #[test]
    fn everything_about_a_program_is_read() {
        let disk = Disk::new("whole");
        let file = disk.write(
            "org.example.Edit.desktop",
            "[Desktop Entry]\nType=Application\nName=Edit\nName[th]=แก้ไข\nGenericName=Editor\nKeywords=text;write;\n\
             Keywords[th]=ข้อความ;text;\nExec=/opt/Edit %F\nIcon=edit\nCategories=Utility;TextEditor;\nTerminal=true\n\
             Path=/opt\nStartupWMClass=Edit-1\nActions=new;gone;empty;\n[Desktop Action new]\nName=New\nName[th]=ใหม่\n\
             Exec=edit --new\nIcon=plus\n[Desktop Action empty]\nName=Empty\n",
        );
        let program = Program::read(&file, &["th_TH", "th"]).unwrap();
        assert_eq!((program.id.as_str(), program.name.as_str()), ("org.example.Edit", "แก้ไข"));
        assert_eq!((program.plain_name.as_str(), program.generic.as_str()), ("Edit", "Editor"));
        assert_eq!(program.keywords, ["ข้อความ", "text", "write"]);
        assert_eq!(program.categories, ["Utility", "TextEditor"]);
        assert!(program.is_shown && program.in_terminal && program.opens_files());
        assert_eq!((program.window.as_str(), program.short.as_str()), ("Edit-1", "edit"));
        assert_eq!((program.command.as_str(), program.folder.as_deref()), ("edit", Some(Path::new("/opt"))));
        let new =
            Action { id: "new".into(), name: "ใหม่".into(), icon: "plus".into(), line: "edit --new".into() };
        assert_eq!(program.actions, [new]);
    }

    #[test]
    fn the_own_file_counts_before_that_of_the_system() {
        let disk = Disk::new("order");
        for id in ["changed", "deleted", "empty", "plain"] {
            disk.write(&format!("system/applications/{id}.desktop"), SMALL);
        }
        disk.write("system/applications/wine/a.desktop", SMALL);
        disk.write("own/applications/changed.desktop", SMALL.replace("Name=A", "Name=B"));
        disk.write("own/applications/deleted.desktop", format!("{SMALL}Hidden=true\n"));
        disk.write("own/applications/empty.desktop", "");
        assert_eq!(disk.ids(), ["changed", "plain", "wine-a"]);
        let folders = Folders::new(vec![disk.0.join("own"), disk.0.join("system")], None);
        assert_eq!(installed(&folders, &[])[0].name, "B");
        assert!(installed(&Folders::new(vec!["/no/such".into()], None), &[]).is_empty());
    }

    #[test]
    fn broken_files_stop_nobody() {
        let disk = Disk::new("broken");
        let applications = "system/applications";
        let good = disk.write(&format!("{applications}/good.desktop"), SMALL);
        let pipe = good.with_file_name("x.desktop");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        std::os::unix::fs::symlink("/dev/zero", good.with_file_name("zero.desktop")).unwrap();
        std::os::unix::fs::symlink("nowhere", good.with_file_name("nowhere.desktop")).unwrap();
        fs::create_dir(good.with_file_name("folder.desktop")).unwrap();
        disk.write(&format!("{applications}/large.desktop"), format!("{SMALL}#{}", "x".repeat(1 << 20)));
        disk.write(&format!("{applications}/filled.desktop"), format!("{SMALL}#{}", "x".repeat((1 << 20) - 99)));
        disk.write(
            &format!("{applications}/bytes.desktop"),
            [SMALL.as_bytes(), b"Name[de]=\xff\xfe\nComment=\0"].concat(),
        );
        disk.write(&format!("{applications}/noise.desktop"), [0xffu8, 0, 10, 91, 93, 61].repeat(999));
        for (id, without) in [("nameless", "Name=A\n"), ("lineless", "Exec=a\n"), ("kindless", "Type=Application\n")] {
            disk.write(&format!("{applications}/{id}.desktop"), SMALL.replace(without, ""));
        }
        assert_eq!(disk.ids(), ["bytes", "filled", "good"]);
    }

    #[test]
    fn some_programs_are_not_for_this_desktop() {
        let disk = Disk::new("shown");
        let shown = |line: &str| {
            let file = disk.write("a.desktop", format!("{SMALL}{line}\n"));
            Program::read(&file, &[]).map(|it| it.is_shown)
        };
        for line in ["", "OnlyShowIn=XFCE;Plumora;", "NotShowIn=GNOME;", "TryExec=sh", "TryExec=", "NoDisplay=false"] {
            assert_eq!(shown(line), Some(true), "{line}");
        }
        for line in ["OnlyShowIn=GNOME;", "OnlyShowIn=", "NotShowIn=KDE;Plumora", "NoDisplay=true"] {
            assert_eq!(shown(line), Some(false), "{line}");
        }
        for line in ["TryExec=no-such-program", "TryExec=../bin/no", "Hidden=true", "Type=Link"] {
            assert_eq!(shown(line), None, "{line}");
        }
    }
}
