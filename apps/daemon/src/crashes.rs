//! Programs that end by themselves: somebody hears of it, can open them again, and finds the details later.

mod list;

use std::fs;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use list::{List, Say};
use plumora_base::{complain, write_whole};
use plumora_link::{Button, Crash, CrashAct, Ended, State};
use plumora_notices::{Notices, Own};
use plumora_programs::{Crashed, Why};
use plumora_settings::{CRASHES, Settings};

use crate::reminders::Says;

/// When a session ends, programs lose their windows and some of them break. This process ends with it, too: so whoever
/// waits a moment never tells of them.
const SETTLED: Duration = Duration::from_millis(1500);
/// So many seconds after somebody has asked the windows to close.
const LEAVING: i64 = 60;
/// The system needs some time to write down what was in the memory of a large program.
const RECORD: [Duration; 2] = [Duration::from_secs(3), Duration::from_secs(20)];
const TAG: &str = "crash ";
const MANY: &str = "crashes";
const AGAIN: &str = "again";
const DETAILS: &str = "details";

type Done = Result<(), String>;

/// What the buttons of a notice do.
pub struct Opens {
    /// Starts the program with this id.
    pub program: fn(&str) -> Done,
    /// Shows the page with the details.
    pub details: Box<dyn Fn() -> Done + Send + Sync>,
}

pub struct Crashes {
    place: PathBuf,
    list: Mutex<List>,
    is_wanted: AtomicBool,
    heard: Mutex<Option<Sender<Crash>>>,
    notices: Arc<Notices>,
    says: Arc<Says>,
    tell: Box<dyn Fn(State) + Send + Sync>,
    opens: Opens,
}

impl Crashes {
    pub fn start(
        place: PathBuf,
        notices: Arc<Notices>,
        says: Arc<Says>,
        tell: impl Fn(State) + Send + Sync + 'static,
        opens: Opens,
    ) -> Arc<Self> {
        let list = Mutex::new(List::read(&fs::read_to_string(&place).unwrap_or_default()));
        let (sender, heard) = channel();
        let crashes = Arc::new(Self {
            place,
            list,
            is_wanted: AtomicBool::new(true),
            heard: Mutex::new(Some(sender)),
            notices,
            says,
            tell: Box::new(tell),
            opens,
        });
        crashes.tell(&crashes.list());
        let own = Arc::clone(&crashes);
        thread::spawn(move || own.run(&heard));
        crashes
    }

    pub fn follow(&self, settings: &Settings) {
        self.is_wanted.store(settings.get(&CRASHES), Ordering::Relaxed);
    }

    /// One that this process has started.
    pub fn hear(&self, crashed: Crashed) {
        let how = match crashed.why {
            Why::Signal(number) => Ended::Signal(number),
            Why::Code(number) => Ended::Code(number),
        };
        self.add(Crash {
            number: 0,
            program: crashed.program,
            name: crashed.name,
            file: crashed.file.to_string_lossy().into_owned(),
            process: crashed.process,
            how,
            time: now(),
            long: crashed.after.as_secs(),
            times: 1,
            is_part: false,
            record: None,
        });
    }

    fn add(&self, crash: Crash) {
        if let Some(sender) = &*self.heard.lock().unwrap_or_else(PoisonError::into_inner) {
            let _ = sender.send(crash);
        }
    }

    pub fn act(&self, does: CrashAct) -> Done {
        let mut list = self.list();
        match does {
            CrashAct::Tell(crash) => {
                drop(list);
                self.add(Crash { time: now(), record: None, ..crash });
                return Ok(());
            }
            CrashAct::Leaving => {
                list.leave(now(), LEAVING);
                return Ok(());
            }
            CrashAct::Forget(number) if !list.forget(number) => {
                return Err(format!("there is none with the number {number}"));
            }
            CrashAct::Forget(_) => {}
            CrashAct::ForgetAll => list.forget_all(),
        }
        self.keep(&list)
    }

    /// Whether a notice with this tag was one of these. Without a button somebody has only closed it.
    pub fn answer(&self, tag: &str, button: Option<&str>) -> bool {
        let number = tag.strip_prefix(TAG).and_then(|number| number.parse::<u32>().ok());
        if number.is_none() && tag != MANY {
            return false;
        }
        let program = number.and_then(|number| {
            let list = self.list();
            list.all().iter().find(|one| one.number == number).map(|one| one.program.clone())
        });
        let done = match button {
            Some(AGAIN) => {
                let program = program.ok_or_else(|| "it is not in the list any more".to_string());
                program.and_then(|program| (self.opens.program)(&program))
            }
            Some(DETAILS) => (self.opens.details)(),
            _ => Ok(()),
        };
        if let Err(why) = done {
            complain!("plumora-daemon: {why}");
        }
        true
    }

    fn list(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, list: &List) {
        (self.tell)(State::Crashes(list.all().to_vec()));
    }

    fn keep(&self, list: &List) -> Done {
        self.tell(list);
        // Nobody else can read it, and it stays so when it is written again.
        let made = self
            .place
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::OpenOptions::new().append(true).create(true).mode(0o600).open(&self.place));
        made.and_then(|_| write_whole(&self.place, list.write().as_bytes()))
            .map_err(|error| format!("{}: {error}", self.place.display()))
    }

    fn run(self: Arc<Self>, heard: &Receiver<Crash>) {
        for crash in heard {
            thread::sleep(SETTLED.saturating_sub(crash_age(&crash)));
            if !self.is_wanted.load(Ordering::Relaxed) {
                continue;
            }
            let process = crash.process;
            let mut list = self.list();
            let say = list.add(crash);
            let number = list.all().iter().find(|one| one.process == process).map(|one| one.number);
            if let Err(why) = self.keep(&list) {
                complain!("plumora-daemon: {why}");
            }
            drop(list);
            self.say(say);
            if let Some(number) = number {
                let own = Arc::clone(&self);
                thread::spawn(move || own.look_for_record(number, process));
            }
        }
    }

    fn look_for_record(&self, number: u32, process: u32) {
        for wait in RECORD {
            thread::sleep(wait);
            if let Some(record) = record_of(process) {
                let mut list = self.list();
                list.keep_record(number, record);
                if let Err(why) = self.keep(&list) {
                    complain!("plumora-daemon: {why}");
                }
                return;
            }
        }
    }

    fn say(&self, say: Say) {
        let words = &self.says.words;
        let button = |name: &str, text: &str| Button { name: name.into(), text: text.into() };
        let details = button(DETAILS, words.say("Details"));
        let own = Own { icon: "warning".into(), is_short: true, ..Own::default() };
        let (crash, title, text) = match say {
            Say::Nothing => return,
            Say::Many => {
                let title = words.say("Several programs have ended by themselves").into();
                return self.notices.ring(Own { tag: MANY.into(), title, buttons: vec![details], ..own });
            }
            Say::Again(crash, count) => {
                let title = words.fill("{name} ends again and again", &[("name", &crash.name)]);
                let text = words.fill("It has ended by itself {count} times.", &[("count", &count.to_string())]);
                (crash, title, text)
            }
            Say::One(crash) if matches!(crash.how, Ended::Code(126 | 127)) => {
                let title = words.fill("{name} did not start", &[("name", &crash.name)]);
                (crash, title, words.say("Something that it needs is missing or broken.").to_string())
            }
            Say::One(crash) => {
                let title = words.fill("{name} has ended by itself", &[("name", &crash.name)]);
                (crash, title, words.say("What was not saved in it may be lost.").to_string())
            }
        };
        let again = (!crash.program.is_empty()).then(|| button(AGAIN, words.say("Open again")));
        let buttons = again.into_iter().chain([details]).collect();
        self.notices.ring(Own { tag: format!("{TAG}{}", crash.number), title, text, buttons, ..own });
    }
}

/// The file that systemd-coredump has made of this process, where there is one. Nothing here needs it.
fn record_of(process: u32) -> Option<String> {
    const FOLDER: &str = "/var/lib/systemd/coredump";
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?.trim().replace('-', "");
    record_in(Path::new(FOLDER), &boot, process)
}

/// `core.<name>.<user>.<boot>.<process>.<time>.zst`, and a name can have points in it.
fn record_in(folder: &Path, boot: &str, process: u32) -> Option<String> {
    let part = format!(".{boot}.{process}.");
    let mut files = fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path());
    let file = files.find(|file| file.file_name().is_some_and(|name| name.to_string_lossy().contains(&part)))?;
    Some(file.to_string_lossy().into_owned())
}

/// Those that came while another one was handled have waited already.
fn crash_age(crash: &Crash) -> Duration {
    Duration::from_secs((now() - crash.time - 1).max(0).unsigned_abs())
}

fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().cast_signed()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::record_in;

    #[test]
    fn the_record_of_a_process_is_found_by_its_number() {
        let folder = std::env::temp_dir().join(format!("plumora-records-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let name = "core.a\\x20b.1000.abc.77.1700000000000000.zst";
        fs::write(folder.join(name), "").unwrap();
        assert_eq!(record_in(&folder, "abc", 77), Some(folder.join(name).to_string_lossy().into_owned()));
        assert!(
            [("abd", 77), ("abc", 7)].into_iter().all(|(boot, process)| record_in(&folder, boot, process).is_none())
        );
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(record_in(&folder, "abc", 77), None);
    }
}
