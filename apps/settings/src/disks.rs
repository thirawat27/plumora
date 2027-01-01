//! What needs the room on the disks.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, thread};

use plumora_files::size_of;

/// What the folders in the home folder need, the largest first, as far as it is counted.
#[derive(Clone, Default)]
pub struct Folders(Arc<Mutex<Counted>>);

#[derive(Clone, Default)]
pub struct Counted {
    pub all: Vec<(PathBuf, u64)>,
    pub is_done: bool,
}

impl Folders {
    /// Begins to count. That can take minutes, so somebody else does it.
    pub fn count() -> Self {
        let folders = Self::default();
        let counted = folders.clone();
        let _ = thread::Builder::new().name("folders".into()).spawn(move || {
            let home = std::env::var_os("HOME").map(PathBuf::from).filter(|home| home.is_absolute());
            for folder in home.iter().flat_map(fs::read_dir).flatten().flatten() {
                // The page has been closed for long.
                if Arc::strong_count(&counted.0) == 1 {
                    return;
                }
                if folder.file_type().is_ok_and(|kind| kind.is_dir()) {
                    let size = size_of(&folder.path());
                    let mut counted = counted.lock();
                    counted.all.push((folder.path(), size));
                    counted.all.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
                }
            }
            counted.lock().is_done = true;
        });
        folders
    }

    pub fn now(&self) -> Counted {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Counted> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
