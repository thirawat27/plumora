//! Finds the files of icons.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::folders::Folders;
use crate::theme::{LAST, Size, Theme};

/// More themes do not build on each other.
const MOST: usize = 16;
/// In one folder a picture counts before a drawing, and both before what only old programs have.
const KINDS: [&str; 3] = ["png", "svg", "xpm"];

/// The icons of a theme and of those that it builds on. It remembers what it has seen, so take a new one when
/// [`Changes`](crate::Changes) tells of something, or when the person takes another theme.
pub struct Icons {
    folders: Vec<Folder>,
    /// The folders in the order for a size in pixels.
    orders: HashMap<u32, Vec<usize>>,
    found: HashMap<(String, u32), PathBuf>,
}

struct Folder {
    path: PathBuf,
    /// The most important theme has the lowest number.
    theme: usize,
    /// Nothing for icons that belong to no theme.
    size: Option<Size>,
    /// Which files are in it, as numbers in their order, because large themes have a hundred thousand. Asking the disk
    /// for each icon in each folder takes much longer.
    files: Option<Vec<u64>>,
}

impl Icons {
    /// A theme that is not there is left out.
    pub fn new(folders: &Folders, theme: &str) -> Self {
        let bases = folders.icons();
        let (mut next, mut seen, mut themes) = (vec![theme.to_string()], HashSet::from([LAST.to_string()]), Vec::new());
        while let Some(name) = next.pop() {
            if themes.len() < MOST
                && seen.insert(name.clone())
                && let Some(theme) = Theme::read(&name, &bases)
            {
                next.extend(theme.parents.into_iter().rev());
                themes.push(theme.folders);
            }
        }
        themes.extend(Theme::read(LAST, &bases).map(|it| it.folders));
        let last = themes.len();
        let of_themes = themes.into_iter().enumerate().flat_map(|(theme, folders)| {
            folders.into_iter().map(move |(path, size)| Folder { path, theme, size: Some(size), files: None })
        });
        let loose = bases.into_iter().chain(folders.pixmaps());
        let loose = loose.map(|path| Folder { path, theme: last, size: None, files: None });
        Self { folders: of_themes.chain(loose).collect(), orders: HashMap::new(), found: HashMap::new() }
    }

    /// The picture that fits best for so many pixels. `name` is what `Icon=` says, also the place of a file.
    pub fn find(&mut self, name: &str, pixels: u32) -> Option<PathBuf> {
        if name.starts_with('/') {
            return Some(PathBuf::from(name)).filter(|it| is_picture(it) && it.is_file());
        }
        // Some names end in the kind of the file, although they should not.
        let name = [".png", ".svg", ".xpm"].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name);
        if name.is_empty() || name.contains('/') {
            return None;
        }
        let key = (name.to_string(), pixels);
        if let Some(found) = self.found.get(&key) {
            return Some(found.clone());
        }
        let files = KINDS.map(|kind| format!("{name}.{kind}")).map(|file| (number(file.as_ref()), file));
        let folders = &mut self.folders;
        let order = self.orders.entry(pixels).or_insert_with(|| {
            let mut order: Vec<usize> = (0..folders.len()).collect();
            // A worse size of a theme counts before a better one of the next theme.
            order.sort_by_key(|it| (folders[*it].theme, folders[*it].size.as_ref().map(|it| it.distance(pixels))));
            order
        });
        let found = order.iter().find_map(|it| folders[*it].find(&files))?;
        self.found.insert(key, found.clone());
        Some(found)
    }
}

impl Folder {
    fn find(&mut self, files: &[(u64, String)]) -> Option<PathBuf> {
        let known = self.files.get_or_insert_with(|| {
            let entries = fs::read_dir(&self.path).into_iter().flatten().flatten();
            let names = entries.map(|it| it.file_name()).filter(|it| is_picture(Path::new(it)));
            let mut files: Vec<u64> = names.map(|it| number(&it)).collect();
            files.sort_unstable();
            files
        });
        let may_be = files.iter().filter(|it| known.binary_search(&it.0).is_ok());
        may_be.map(|it| self.path.join(&it.1)).find(|it| it.is_file())
    }
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|end| KINDS.iter().any(|it| end.eq_ignore_ascii_case(it)))
}

/// Two names can have the same one, but hardly ever do.
fn number(name: &OsStr) -> u64 {
    let mut number = DefaultHasher::new();
    name.hash(&mut number);
    number.finish()
}
/// The names of all themes that have such a file or folder: `index.theme`, or `cursors` for those of the pointer.
pub fn themes(part: &str) -> Vec<String> {
    let folders = Folders::of_session().icons();
    let inside = folders.iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten();
    let is_one = |folder: &std::path::Path| match part {
        // One without folders only points to another theme.
        "index.theme" => std::fs::read_to_string(folder.join(part)).is_ok_and(|text| text.contains("\nDirectories=")),
        _ => folder.join(part).exists(),
    };
    let mut names: Vec<String> =
        inside.filter(|it| is_one(&it.path())).filter_map(|it| it.file_name().into_string().ok()).collect();
    // The one that all others build on is no choice of its own.
    names.retain(|name| name != LAST);
    names.sort();
    names.dedup();
    names
}
