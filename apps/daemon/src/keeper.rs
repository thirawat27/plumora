//! The settings: what somebody chooses goes into the file, and what somebody writes into the file counts at once.

use std::fs;
use std::io;
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_link::{Act, State};
use plumora_settings::{Settings, Value, own_lines, tell_manager};
use rustix::fs::inotify::{self, CreateFlags, Reader, WatchFlags};

use crate::hub::Hub;

type Follow = Box<dyn Fn(&Settings) + Send + Sync>;

pub struct Keeper {
    path: PathBuf,
    hub: Arc<Hub>,
    /// Parts of the daemon itself that go by the settings.
    follow: Follow,
    /// Two who change something at the same time go one after the other.
    turn: Mutex<()>,
    tried: Mutex<Option<Tried>>,
    /// How often something was tried.
    times: AtomicU64,
}

/// A setting that goes back unless somebody keeps it.
struct Tried {
    /// Another one for each time.
    number: u64,
    name: String,
    /// What it was before. Nothing if nobody had chosen.
    before: Option<Value>,
}

impl Keeper {
    pub fn start(path: PathBuf, hub: Arc<Hub>, follow: Follow) -> Arc<Self> {
        let keeper = Arc::new(Self {
            path,
            hub,
            follow,
            turn: Mutex::new(()),
            tried: Mutex::default(),
            times: AtomicU64::new(0),
        });
        keeper.read_again();
        let watcher = Arc::clone(&keeper);
        thread::spawn(move || {
            if let Err(error) = watcher.watch() {
                complain!("plumora-daemon: a change in {} counts at the next start: {error}", watcher.path.display());
            }
        });
        keeper
    }

    pub fn act(&self, act: Act) -> Result<(), String> {
        self.change(|settings| match act {
            Act::Set { name, word } => settings.set_typed(&name, &word),
            Act::Forget { name } => {
                settings.forget(&name);
                Ok(())
            }
            _ => Err("that is no setting".into()),
        })
    }

    /// Writes what is changed there, and tells everybody.
    pub fn change(&self, change: impl FnOnce(&mut Settings) -> Result<(), String>) -> Result<(), String> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        // Somebody may have written into it a moment ago.
        let said = |error: io::Error| format!("{}: {error}", self.path.display());
        let mut settings = Settings::load(&self.path).map_err(said)?;
        change(&mut settings)?;
        settings.save(&self.path).map_err(said)?;
        self.tell(&settings);
        Ok(())
    }

    /// Who tries again before the time is over goes back to what was before the first time.
    pub fn try_out(self: &Arc<Self>, name: &str, word: &str, seconds: u32) -> Result<(), String> {
        let now = Settings::load(&self.path).map_err(|error| error.to_string())?;
        let number = {
            let mut tried = self.tried();
            let last = tried.take();
            let number = self.times.fetch_add(1, Ordering::Relaxed);
            let before = match last {
                Some(last) if last.name == name => last.before,
                _ => now.chosen(name),
            };
            *tried = Some(Tried { number, name: name.into(), before });
            number
        };
        if let Err(why) = self.act(Act::Set { name: name.into(), word: word.into() }) {
            self.go_back(Some(number))?;
            return Err(why);
        }
        let keeper = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(seconds.into()));
            if let Err(error) = keeper.go_back(Some(number)) {
                complain!("plumora-daemon: {error}");
            }
        });
        Ok(())
    }

    pub fn keep(&self) -> Result<(), String> {
        self.tried().take().map(drop).ok_or_else(|| "nothing is being tried".into())
    }

    /// Whatever is being tried, or only the one with this number.
    pub fn go_back(&self, number: Option<u64>) -> Result<(), String> {
        let is_it = |tried: &mut Tried| number.is_none_or(|number| tried.number == number);
        let Some(tried) = self.tried().take_if(is_it) else { return Ok(()) };
        self.change(|settings| {
            settings.put_back(&tried.name, tried.before);
            Ok(())
        })
    }

    fn tried(&self) -> MutexGuard<'_, Option<Tried>> {
        self.tried.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, settings: &Settings) {
        // Without a session nobody reads it.
        if let Err(error) = tell_manager(settings) {
            complain!("plumora-daemon: the window manager does not hear of the settings: {error}");
        }
        (self.follow)(settings);
        self.hub.tell(State::Settings(settings.text()));
    }

    fn read_again(&self) {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        match Settings::load(&self.path) {
            Ok(settings) => {
                for wrong in settings.wrong() {
                    complain!("plumora-daemon: {}: {} {}", self.path.display(), wrong.place, wrong.why);
                }
                self.tell(&settings);
            }
            Err(error) => complain!("plumora-daemon: {}: {error}", self.path.display()),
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
