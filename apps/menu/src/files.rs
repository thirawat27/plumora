//! Looks for files by their names. One thread goes through the folders of the person as soon as something is typed, and
//! forgets everything when the menu closes: there is no index that has to be kept.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use plumora_search::{Field, Query};

/// A home folder can have millions of files, and nobody waits for the last one.
const MOST: usize = 120_000;
const LONGEST: Duration = Duration::from_secs(6);
const DEEPEST: usize = 12;
/// So many are told.
pub const MOST_FOUND: usize = 6;
/// Between two answers while it still looks.
const PAUSE: Duration = Duration::from_millis(80);
/// Folders with too much in them that is not for people.
const LEFT_OUT: [&str; 4] = ["node_modules", "__pycache__", "target", "snap"];
/// The name of a file. It counts less than that of a program.
const WEIGHT: u32 = 70;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: PathBuf,
    pub is_folder: bool,
    pub rank: u32,
}

/// What was found for a text so far.
struct Answer {
    text: String,
    files: Vec<File>,
    is_all: bool,
}

pub struct Files {
    ask: Sender<String>,
    told: Receiver<Answer>,
    wanted: String,
    found: Vec<File>,
    looks: bool,
}

impl Files {
    /// The first of the `folders` come first.
    pub fn new(folders: Vec<PathBuf>) -> Option<Self> {
        let ((ask, asked), (tell, told)) = (channel(), channel());
        let beside = thread::Builder::new().name("files".into()).stack_size(256 << 10);
        beside.spawn(move || Walk::new(folders).run(&asked, &tell)).ok()?;
        Some(Self { ask, told, wanted: String::new(), found: Vec::new(), looks: false })
    }

    pub fn look_for(&mut self, text: &str) {
        if self.wanted != text {
            self.wanted = text.to_string();
            // Those that were found stay until there are others, so that the list does not jump.
            self.looks = self.ask.send(self.wanted.clone()).is_ok();
        }
    }

    /// Whether there may be more in a moment.
    pub fn looks(&self) -> bool {
        self.looks
    }

    /// Says whether there is something new.
    pub fn take(&mut self) -> bool {
        let before = std::mem::take(&mut self.found);
        self.found.clone_from(&before);
        for answer in self.told.try_iter().filter(|answer| answer.text == self.wanted) {
            (self.found, self.looks) = (answer.files, !answer.is_all);
        }
        self.found != before
    }

    pub fn found(&self) -> &[File] {
        &self.found
    }
}

struct Walk {
    /// Every folder that was read. A file knows its own by the number.
    folders: Vec<PathBuf>,
    files: Vec<(u32, Box<str>, bool)>,
    /// Those that come next, and how deep they are.
    next: VecDeque<(PathBuf, usize)>,
    end: Option<Instant>,
}

impl Walk {
    fn new(folders: Vec<PathBuf>) -> Self {
        let next = folders.into_iter().map(|folder| (folder, 0)).collect();
        Self { folders: Vec::new(), files: Vec::new(), next, end: None }
    }

    /// Until nobody listens any more.
    fn run(mut self, asked: &Receiver<String>, tell: &Sender<Answer>) {
        let Ok(mut text) = asked.recv() else { return };
        loop {
            // Only the last text counts.
            while let Ok(newer) = asked.try_recv() {
                text = newer;
            }
            match self.answer(&text, asked, tell) {
                Some(newer) => text = newer,
                None => return,
            }
        }
    }

    /// Looks for a text until there is another one.
    fn answer(&mut self, text: &str, asked: &Receiver<String>, tell: &Sender<Answer>) -> Option<String> {
        let query = Query::new(text);
        let (mut best, mut seen) = (Vec::new(), 0);
        let mut told = Instant::now();
        loop {
            // A few at a time, or a new text would wait for all of them.
            let until = self.files.len().min(seen + 4000);
            for (number, (_, name, _)) in self.files.iter().enumerate().take(until).skip(seen) {
                if let Some(rank) = query.rank(&[Field::new(name, WEIGHT)]) {
                    best.push((rank, number));
                }
            }
            seen = until;
            // The shorter name fits better, and what was found first is nearer.
            best.sort_by_key(|(rank, number)| (u32::MAX - rank, self.files[*number].1.len(), *number));
            best.truncate(MOST_FOUND);
            let is_all = query.is_empty() || seen == self.files.len() && !self.read_next();
            if is_all || !best.is_empty() && told.elapsed() > PAUSE {
                told = Instant::now();
                let files = best.iter().map(|(rank, number)| self.file(*number, *rank)).collect();
                tell.send(Answer { text: text.to_string(), files, is_all }).ok()?;
            }
            if is_all {
                return asked.recv().ok();
            }
            match asked.try_recv() {
                Ok(newer) => return Some(newer),
                Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    fn file(&self, number: usize, rank: u32) -> File {
        let (folder, name, is_folder) = &self.files[number];
        File { path: self.folders[*folder as usize].join(&**name), is_folder: *is_folder, rank }
    }

    /// Reads one more folder, the nearest first. Says whether there was one.
    fn read_next(&mut self) -> bool {
        let end = *self.end.get_or_insert_with(|| Instant::now() + LONGEST);
        if self.files.len() >= MOST || Instant::now() > end {
            self.next.clear();
        }
        let Some((folder, deep)) = self.next.pop_front() else { return false };
        // The folders of the person are in the home folder, too.
        if self.folders.contains(&folder) {
            return true;
        }
        let own = self.folders.len() as u32;
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten().take(MOST - self.files.len()) {
            let Ok(name) = entry.file_name().into_string() else { continue };
            // Where a link leads may be anywhere, so nobody follows it.
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if name.starts_with('.') {
                continue;
            }
            if is_folder && deep < DEEPEST && !LEFT_OUT.contains(&name.as_str()) {
                self.next.push_back((entry.path(), deep + 1));
            }
            self.files.push((own, name.into(), is_folder));
        }
        self.folders.push(folder);
        true
    }
}

/// The folder of a file for people: `~/Documents`.
pub fn folder_of(path: &Path, home: Option<&Path>) -> String {
    let folder = path.parent().unwrap_or(path);
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(inside) if inside.as_os_str().is_empty() => "~".into(),
        Some(inside) => format!("~/{}", inside.display()),
        None => folder.display().to_string(),
    }
}

/// Waits for what the thread has found. Only for tests.
#[cfg(test)]
fn wait(files: &mut Files) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(10);
    while files.looks() {
        assert!(Instant::now() < end, "it takes too long");
        match files.told.recv_timeout(Duration::from_millis(50)) {
            Ok(answer) if answer.text == files.wanted => (files.found, files.looks) = (answer.files, !answer.is_all),
            Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => panic!("nobody looks any more"),
        }
    }
    files.found.iter().map(|file| file.path.file_name().unwrap().to_str().unwrap().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use super::{Files, MOST_FOUND, folder_of, wait};

    #[test]
    fn files_are_found_and_what_is_hidden_is_not() {
        let home = std::env::temp_dir().join(format!("plumora-menu-files-{}", std::process::id()));
        for folder in ["Documents/2026/deep", ".cache", "node_modules/report", "many"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        for file in ["Documents/2026/deep/Report.pdf", ".cache/report", "my report.txt", ".report", "รายงาน.odt"]
        {
            fs::write(home.join(file), "").unwrap();
        }
        (0..20).for_each(|number| fs::write(home.join(format!("many/list {number}")), "").unwrap());
        // It leads back to where it is.
        symlink(&home, home.join("Documents/around")).unwrap();
        let mut files = Files::new(vec![home.join("Documents"), home.clone(), "/none".into()]).unwrap();
        files.look_for("report");
        assert_eq!(wait(&mut files), ["Report.pdf", "my report.txt"]);
        assert_eq!(files.found()[0].path, home.join("Documents/2026/deep/Report.pdf"));
        files.look_for("รายงาน");
        assert_eq!(wait(&mut files), ["รายงาน.odt"]);
        // Only the last text counts.
        ["d", "do", "doc", "document"].iter().for_each(|text| files.look_for(text));
        assert_eq!(wait(&mut files), ["Documents"]);
        assert!(files.found()[0].is_folder);
        files.look_for("list");
        assert_eq!(wait(&mut files).len(), MOST_FOUND);
        files.look_for("");
        assert!(wait(&mut files).is_empty());
        files.look_for("nothing like that");
        assert!(wait(&mut files).is_empty());
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn folders_are_written_as_people_know_them() {
        let home = PathBuf::from("/home/a");
        let of = |path: &str| folder_of(Path::new(path), Some(&home));
        assert_eq!((of("/home/a/b"), of("/home/a/b/c")), ("~".into(), "~/b".into()));
        assert_eq!((of("/srv/c"), of("/")), ("/srv".into(), "/".into()));
        assert_eq!(folder_of(Path::new("/home/a/b"), None), "/home/a");
    }
}
