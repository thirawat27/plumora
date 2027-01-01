//! Folders for the tests, a partner that answers as it is told, and a look at what there is.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use plumora_deeds::{Answer, Choice, Conflict, Partner, Step, Trouble};
use rustix::io::Errno;

pub struct Disk(pub PathBuf);

impl Disk {
    pub fn new(name: &str) -> Self {
        Self::at(std::env::temp_dir().join(format!("plumora-deeds-{}-{name}", std::process::id())))
    }

    /// In memory, if there is such a disk, for what is done some thousand times.
    pub fn fast(name: &str) -> Self {
        let name = format!("plumora-deeds-{}-{name}", std::process::id());
        let memory = Path::new("/dev/shm").join(&name);
        if fs::create_dir(&memory).is_ok() { Self::at(memory) } else { Self::new(&name) }
    }

    pub fn at(folder: PathBuf) -> Self {
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        // Some tests take rights away.
        if fs::remove_dir_all(&self.0).is_err() {
            plumora_deeds::remove(&self.0, &plumora_deeds::Control::default(), &mut |_| {});
        }
    }
}

/// Answers the same each time, and lets a step go wrong.
pub struct Told {
    pub answer: Answer,
    pub for_all: bool,
    pub choice: Choice,
    pub asked: usize,
    pub troubles: Vec<(PathBuf, io::ErrorKind)>,
    pub steps: Vec<(Step, PathBuf)>,
    /// What happens before a step, with its number.
    #[allow(clippy::type_complexity)]
    pub before: Box<dyn FnMut(usize, Step, &Path) -> io::Result<()>>,
}

impl Default for Told {
    fn default() -> Self {
        Self {
            answer: Answer::Stop,
            for_all: false,
            choice: Choice::Skip,
            asked: 0,
            troubles: Vec::new(),
            steps: Vec::new(),
            before: Box::new(|_, _, _| Ok(())),
        }
    }
}

impl Told {
    pub fn answers(answer: Answer) -> Self {
        Self { answer, ..Self::default() }
    }

    /// As if the goal were on another disk.
    pub fn far() -> Self {
        Self { before: Box::new(|_, step, _| far(step)), ..Self::default() }
    }
}

pub fn far(step: Step) -> io::Result<()> {
    if step == Step::Rename { Err(Errno::XDEV.into()) } else { Ok(()) }
}

impl Partner for Told {
    fn conflict(&mut self, _: &Conflict) -> (Answer, bool) {
        self.asked += 1;
        (self.answer, self.for_all)
    }

    fn trouble(&mut self, trouble: &Trouble<'_>) -> Choice {
        self.troubles.push((trouble.path.to_path_buf(), trouble.error.kind()));
        self.choice
    }

    fn before(&mut self, step: Step, path: &Path) -> io::Result<()> {
        let number = self.steps.len();
        self.steps.push((step, path.to_path_buf()));
        (self.before)(number, step, path)
    }
}

/// Everything in a folder: what it is, its rights and time, and what is in it.
pub fn look(top: &Path) -> BTreeMap<PathBuf, String> {
    let mut all = BTreeMap::new();
    let mut waiting = vec![top.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let (path, is) = (entry.path(), entry.metadata().unwrap());
            let what = if is.is_dir() {
                waiting.push(path.clone());
                format!("folder {:o}", is.mode() & 0o7777)
            } else if is.is_symlink() {
                format!("link {}", fs::read_link(&path).unwrap().display())
            } else if is.is_file() {
                let sum = fs::read(&path).unwrap().chunks(4096).fold(7u64, |sum, part| {
                    let mut hash = std::hash::DefaultHasher::new();
                    std::hash::Hasher::write(&mut hash, part);
                    sum.wrapping_mul(31) ^ std::hash::Hasher::finish(&hash)
                });
                format!("file {:o} {} {} {sum:x}", is.mode() & 0o7777, is.mtime(), is.len())
            } else {
                "other".into()
            };
            all.insert(path.strip_prefix(top).unwrap().to_path_buf(), what);
        }
    }
    all
}

/// A little of everything that can be in a folder.
pub fn fill(top: &Path) {
    fs::create_dir_all(top.join("inner/empty")).unwrap();
    fs::write(top.join("a.txt"), "the first").unwrap();
    fs::write(top.join("inner/large"), [7; 1_100_000]).unwrap();
    fs::write(top.join("inner/nothing"), "").unwrap();
    fs::write(top.join(OsString::from_vec(b"odd \xff\n%".to_vec())), "odd").unwrap();
    fs::write(top.join("x".repeat(255)), "long").unwrap();
    fs::write(top.join("ภาพ.png"), "ภาพ").unwrap();
    fs::set_permissions(top.join("a.txt"), fs::Permissions::from_mode(0o640)).unwrap();
    symlink("a.txt", top.join("link")).unwrap();
    symlink("/nowhere at all", top.join("inner/broken")).unwrap();
    fs::hard_link(top.join("a.txt"), top.join("inner/same")).unwrap();
    set_times(top, 1_000_000_000);
    fs::set_permissions(top.join("inner"), fs::Permissions::from_mode(0o550)).unwrap();
}

/// Nothing half written is left.
pub fn assert_tidy(top: &Path) {
    let left: Vec<_> = look(top)
        .into_keys()
        .filter(|path| path.as_os_str().as_bytes().windows(9).any(|it| it == b".plumora-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// Each file below is as old as this.
pub fn set_times(top: &Path, seconds: u64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
    for (path, _) in look(top).into_iter().filter(|(_, what)| what.starts_with("file")) {
        fs::File::options().write(true).open(top.join(path)).unwrap().set_modified(time).unwrap();
    }
}
