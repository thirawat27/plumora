//! The settings: what somebody chooses goes into the file, and what somebody writes into the file counts at once.

use std::fs;
use std::io;
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use plumora_link::{Act, State};
use plumora_settings::{Settings, own_lines, tell_manager};
use rustix::fs::inotify::{self, CreateFlags, Reader, WatchFlags};

use crate::hub::Hub;

pub struct Keeper {
    path: PathBuf,
    hub: Arc<Hub>,
    /// Two who change something at the same time go one after the other.
    turn: Mutex<()>,
}

impl Keeper {
    pub fn start(path: PathBuf, hub: Arc<Hub>) -> Arc<Self> {
        let keeper = Arc::new(Self { path, hub, turn: Mutex::new(()) });
        keeper.read_again();
        let watcher = Arc::clone(&keeper);
        thread::spawn(move || {
            if let Err(error) = watcher.watch() {
                eprintln!("plumora-daemon: a change in {} counts at the next start: {error}", watcher.path.display());
            }
        });
        keeper
    }

    pub fn act(&self, act: Act) -> Result<(), String> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        // Somebody may have written into it a moment ago.
        let said = |error: io::Error| format!("{}: {error}", self.path.display());
        let mut settings = Settings::load(&self.path).map_err(said)?;
        match act {
            Act::Set { name, word } => settings.set_typed(&name, &word)?,
            Act::Forget { name } => settings.forget(&name),
            _ => {
                return Err("that is no setting".into());
            }
        }
        settings.save(&self.path).map_err(said)?;
        self.tell(&settings);
        Ok(())
    }

    fn tell(&self, settings: &Settings) {
        // Without a session nobody reads it.
        if let Err(error) = tell_manager(settings) {
            eprintln!("plumora-daemon: the window manager does not hear of the settings: {error}");
        }
        self.hub.tell(State::Settings(settings.text()));
    }

    fn read_again(&self) {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        match Settings::load(&self.path) {
            Ok(settings) => {
                for wrong in settings.wrong() {
                    eprintln!("plumora-daemon: {}: {} {}", self.path.display(), wrong.place, wrong.why);
                }
                self.tell(&settings);
            }
            Err(error) => eprintln!("plumora-daemon: {}: {error}", self.path.display()),
        }
    }

    /// Many programs write a new file and give it the old name, so the folder is watched and not the file.
    fn watch(&self) -> io::Result<()> {
        let folder = self.path.parent().unwrap_or(Path::new("/"));
        fs::create_dir_all(folder)?;
        let watch = inotify::init(CreateFlags::CLOEXEC)?;
        let flags = WatchFlags::CLOSE_WRITE | WatchFlags::MOVED_TO | WatchFlags::DELETE;
        inotify::add_watch(&watch, folder, flags)?;
        let mut names = vec![self.path.file_name().unwrap_or_default().to_os_string()];
        // It may be a link into a folder where somebody keeps all their settings.
        if let Ok(real) = fs::canonicalize(&self.path)
            && real != self.path
            && let (Some(folder), Some(name)) = (real.parent(), real.file_name())
        {
            inotify::add_watch(&watch, folder, flags)?;
            names.push(name.to_os_string());
        }
        // The lines that somebody writes for the window manager go into the same file as what is chosen here.
        for lines in own_lines() {
            if let (Some(folder), Some(name)) = (lines.parent(), lines.file_name())
                && inotify::add_watch(&watch, folder, flags).is_ok()
            {
                names.push(name.to_os_string());
            }
        }
        // Whoever wrote between the first look and now is not missed.
        self.read_again();
        let mut space = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(watch, &mut space);
        loop {
            let event = reader.next()?;
            let name = event.file_name().map(|name| name.to_bytes().to_vec());
            let is_ours = name.is_some_and(|name| names.iter().any(|ours| ours.as_encoded_bytes() == name));
            if is_ours {
                self.read_again();
            }
        }
    }
}
