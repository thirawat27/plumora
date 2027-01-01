//! What can lie over the files, and what it has to know.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use alovira::Id;
use plumora_deeds::{Change, Control, Left, Pattern, Sum, changes, sum};
use plumora_files::Trashed;
use plumora_look::files::of_file;
use plumora_look::programs::{Folders, Kind, Program, kind_of};
use plumora_look::settings::FileOrder;
use plumora_look::{Desktop, Field};

use crate::ahead::Ahead;
use crate::bell::Bell;
use crate::commands::Own;
use crate::entry::{Entry, Place, read, sort};
use crate::pane::Pane;

pub enum Dialog {
    /// For good: what lies in the trash, and what does not.
    Erase {
        trashed: Vec<Trashed>,
        paths: Vec<PathBuf>,
        is_all: bool,
    },
    /// A job that was interrupted.
    Left(Left),
    Connect(Field),
    Renames(Renames),
    About(Box<About>),
    With(With),
    Preview(Preview),
    Commands(Edited),
}

pub fn kind_of_file(folders: &Folders, path: &Path, languages: &[String]) -> Kind {
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    kind_of(folders, path, &languages)
}

pub struct About {
    pub paths: Vec<PathBuf>,
    pub is: Option<Is>,
    pub kind: Ahead<String>,
    /// Everything in it, and whether that is all of it.
    pub sum: Ahead<(Sum, bool)>,
    /// Ends the counting.
    pub control: Control,
}

/// What the disk says of the only one.
pub struct Is {
    pub is_folder: bool,
    pub leads_to: Option<PathBuf>,
    pub time: Option<SystemTime>,
    pub mode: u32,
    pub user: u32,
}

impl Drop for About {
    fn drop(&mut self) {
        self.control.stop();
    }
}

pub fn look(path: &Path) -> Option<Is> {
    let own = fs::symlink_metadata(path).ok()?;
    let is = fs::metadata(path).unwrap_or_else(|_| own.clone());
    Some(Is {
        is_folder: is.is_dir(),
        leads_to: own.is_symlink().then(|| fs::read_link(path).ok()).flatten(),
        time: is.modified().ok(),
        mode: is.mode(),
        user: is.uid(),
    })
}

impl About {
    pub fn new(paths: Vec<PathBuf>, bell: &Bell, desktop: &Desktop) -> Self {
        let control = Control::default();
        let (all, stops) = (paths.clone(), control.clone());
        let sum = Ahead::new(bell, move |tell| {
            // A large folder shows how far it is.
            let mut whole = Sum::default();
            for path in &all {
                let inside = fs::symlink_metadata(path).is_ok_and(|is| is.is_dir());
                let parts: Vec<PathBuf> = if inside {
                    whole.folders += 1;
                    fs::read_dir(path).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
                } else {
                    vec![path.clone()]
                };
                for part in parts {
                    let more = sum(&[part], &stops);
                    whole.bytes += more.bytes;
                    whole.room += more.room;
                    whole.files += more.files;
                    whole.folders += more.folders;
                    tell((whole, false));
                }
            }
            tell((whole, true));
        });
        let ((folders, languages), first) = (desktop.programs.of_kinds(), paths.first().cloned());
        let kind = Ahead::new(bell, move |tell| {
            if let Some(path) = first {
                tell(kind_of_file(&folders, &path, &languages).name);
            }
        });
        let is = paths.first().filter(|_| paths.len() == 1).and_then(|path| look(path));
        Self { paths, is, kind, sum, control }
    }
}

pub struct With {
    pub paths: Vec<PathBuf>,
    pub kind: Kind,
    pub field: Field,
    /// The id of the one that is marked.
    pub marked: Option<String>,
    pub is_for_all: bool,
}

impl With {
    pub fn new(paths: Vec<PathBuf>, desktop: &Desktop) -> Self {
        let (folders, languages) = desktop.programs.of_kinds();
        let kind = kind_of_file(&folders, &paths[0], &languages);
        Self { paths, kind, field: Field::default(), marked: None, is_for_all: false }
    }

    /// Those that say that they can come first, and then all others that open files.
    pub fn programs<'a>(&self, desktop: &'a Desktop) -> Vec<&'a Program> {
        let wanted = self.field.text().trim().to_lowercase();
        let can = |program: &&Program| program.opens.contains(&self.kind.id);
        let all = desktop.programs.all().iter().filter(|program| program.is_for_people && program.opens_files());
        let all = all.filter(|program| wanted.is_empty() || program.name.to_lowercase().contains(&wanted));
        let (mut first, mut others): (Vec<_>, Vec<_>) = all.partition(can);
        for some in [&mut first, &mut others] {
            some.sort_by_cached_key(|program| program.name.to_lowercase());
        }
        let usual = desktop.programs.of_kind(&self.kind.id).map(|program| &program.id);
        first.sort_by_key(|program| Some(&program.id) != usual);
        first.extend(others);
        first
    }
}

/// More of a text is not shown.
const MOST: u64 = 64 << 10;

pub enum Inside {
    Text(String),
    Folder(Vec<Entry>),
    Nothing,
}

pub struct Preview {
    pub entry: Entry,
    pub shows_hidden: bool,
    pub is_picture: bool,
    pub inside: Ahead<Inside>,
}

/// What stands beside the files.
pub struct Aside {
    pub entry: Entry,
    pub shows_hidden: bool,
    /// When somebody came to it.
    pub since: f64,
    /// It is read only when somebody stays there.
    pub preview: Option<Preview>,
}

/// The beginning of a text, or nothing if it is none.
fn text_of(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    // Another kind of file, such as a pipe, could never end.
    path.metadata().ok().filter(std::fs::Metadata::is_file)?;
    File::open(path).ok()?.take(MOST).read_to_end(&mut bytes).ok()?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // The last letter can be cut in two.
        Err(error) if error.error_len().is_none() => std::str::from_utf8(&bytes[..error.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    let is_odd = |sign: char| sign.is_control() && !matches!(sign, '\n' | '\t' | '\r');
    (!text.contains(is_odd)).then(|| text.replace('\r', "").replace('\t', "    "))
}

fn inside(path: PathBuf, is_folder: bool, shows_hidden: bool) -> Inside {
    if is_folder {
        let mut all = read(&path).unwrap_or_default();
        all.retain(|entry| shows_hidden || !entry.is_hidden());
        sort(&mut all, FileOrder::Name, false);
        return Inside::Folder(all);
    }
    text_of(&path).map_or(Inside::Nothing, Inside::Text)
}

impl Preview {
    pub fn new(entry: Entry, bell: &Bell, shows_hidden: bool) -> Self {
        let is_picture = !entry.is_folder && of_file(entry.name.as_ref()).name == "file-picture";
        let (path, is_folder) = (entry.path.clone(), entry.is_folder);
        let inside = Ahead::new(bell, move |tell| {
            tell(if is_picture { Inside::Nothing } else { inside(path, is_folder, shows_hidden) });
        });
        Self { entry, shows_hidden, is_picture, inside }
    }
}

pub struct Renames {
    pub folder: PathBuf,
    pub names: Vec<OsString>,
    pub others: HashSet<OsString>,
    pub pattern: Pattern,
    pub first: String,
    pub fields: Vec<Id>,
}

impl Renames {
    /// Only for files that are all in one folder.
    pub fn of(pane: &Pane) -> Option<Self> {
        let taken = pane.taken();
        let folder = taken.first()?.path.parent()?.to_path_buf();
        if !taken.iter().all(|entry| entry.path.parent() == Some(&folder)) {
            return None;
        }
        let others = match &pane.place {
            Place::Folder(_) => pane.names(),
            _ => std::fs::read_dir(&folder).ok()?.flatten().map(|entry| entry.file_name()).collect(),
        };
        let names = taken.iter().map(|entry| entry.name.clone()).collect();
        Some(Self { folder, names, others, pattern: Pattern::default(), first: "1".into(), fields: Vec::new() })
    }

    pub fn changes(&self) -> Vec<Change> {
        changes(&self.names, &self.pattern, &self.others)
    }
}

pub struct Edited {
    pub all: Vec<Own>,
    pub fields: Vec<Id>,
}

impl Edited {
    pub fn new(all: &[Own]) -> Self {
        let mut all = all.to_vec();
        if all.is_empty() {
            all.push(Own::default());
        }
        Self { all, fields: Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::text_of;
    use crate::testing::Disk;

    #[test]
    fn only_texts_are_shown_as_texts() {
        let disk = Disk::new("preview");
        let of = |bytes: &[u8]| {
            fs::write(disk.path("a"), bytes).unwrap();
            text_of(&disk.path("a"))
        };
        assert_eq!(of("ที่\tb\r\n".as_bytes()).as_deref(), Some("ที่    b\n"));
        assert_eq!((of(&[1, 2]), of(&[b'a', 0xff, b'b'])), (None, None));
        let long = "ก".repeat(40_000);
        assert!(of(long.as_bytes()).is_some_and(|text| text.len() <= 64 << 10 && text.ends_with('ก')));
        assert!(text_of(&disk.0).is_none());
    }
}
