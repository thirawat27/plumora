//! The calendar: events in plain .ics files, which other programs can share, and when somebody has to be told of them.
//! What stands in it is private, so nothing of it goes into the log.

mod change;
mod event;
mod files;
mod rule;
mod store;
mod text;
mod times;
mod watch;

use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};
use std::{fs, io, thread};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use plumora_base::{Bell, Heard, bell, complain, wait_until, write_whole};
use plumora_link::{CalendarAct, Happening, State};
use store::Store;
use watch::Watch;

/// The zone of the system can change, and nobody says so.
const LOOK: Duration = Duration::from_secs(300);
/// What others write often comes in many files.
const PAUSE: Duration = Duration::from_millis(300);
/// Nobody wants to hear of what was long ago.
const OLDEST: SignedDuration = SignedDuration::from_hours(7 * 24);
/// A clock that is set right goes back a little, and what was told is not told again. More than this is another time.
const SET_BACK: SignedDuration = SignedDuration::from_mins(10);

/// Where all is, and how it reaches the rest.
pub struct Ways<T, R, Z> {
    /// With a folder for each calendar.
    pub folder: PathBuf,
    /// Keeps until when somebody was told of all events.
    pub seen: PathBuf,
    /// The zone of here.
    pub zone: Z,
    /// Hears how everything is, now and whenever it changes.
    pub tell: T,
    /// Hears of the events that begin soon, and in the second list of those that are over already.
    pub remind: R,
}

struct Shared {
    store: Store,
    looked: Option<(Date, Date)>,
    /// What was told, so that the same is not told again.
    told: Option<Vec<Happening>>,
}

type Tell = Box<dyn Fn(State) + Send + Sync>;

pub struct Calendar {
    shared: Arc<Mutex<Shared>>,
    bell: Bell<()>,
    tell: Arc<Tell>,
}

impl Calendar {
    /// Goes on as long as the process.
    pub fn start<T, R, Z>(ways: Ways<T, R, Z>) -> io::Result<Self>
    where
        T: Fn(State) + Send + Sync + 'static,
        R: Fn(Vec<Happening>, Vec<Happening>) + Send + 'static,
        Z: Fn() -> TimeZone + Send + 'static,
    {
        let (bell, heard) = bell()?;
        let tell: Arc<Tell> = Arc::new(Box::new(ways.tell));
        let store = Store::new(ways.folder, (ways.zone)());
        let shared = Arc::new(Mutex::new(Shared { store, looked: None, told: None }));
        let watch = Watch::new()?;
        let mut keeper = Keeper {
            shared: Arc::clone(&shared),
            tell: Arc::clone(&tell),
            remind: Box::new(ways.remind),
            zone: Box::new(ways.zone),
            seen: Seen::read(ways.seen),
            watch,
        };
        thread::spawn(move || keeper.follow(heard));
        Ok(Self { shared, bell, tell })
    }

    /// New events come into the calendar with this folder, or into the usual one without a name.
    pub fn set_own(&self, calendar: &str) {
        lock(&self.shared).store.set_own(calendar);
    }

    pub fn act(&self, does: CalendarAct) -> Result<(), String> {
        let mut shared = lock(&self.shared);
        let now = Timestamp::now();
        let done = match does {
            CalendarAct::Look { from, until } => {
                let is_right = from <= until && until.duration_since(from) <= SignedDuration::from_hours(400 * 24);
                shared.looked = is_right.then_some((from, until));
                if is_right { Ok(()) } else { Err("so many days are too many".into()) }
            }
            CalendarAct::Add(draft) => shared.store.add(&draft, now),
            CalendarAct::Change { event, was, to } => shared.store.change(&event, was, &to, now),
            CalendarAct::Delete { event, only } => shared.store.delete(&event, only, now),
            CalendarAct::Back => shared.store.back(),
            CalendarAct::Open(file) => shared.store.open(file.as_ref()).map(|_| ()),
        };
        // Whoever comes next waits, so that the older state is never told last.
        shared.tell_days(&**self.tell, done.as_ref().err());
        shared.tell_coming(&**self.tell, now);
        drop(shared);
        self.bell.send(());
        done
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn tell_days(&self, tell: &dyn Fn(State), trouble: Option<&String>) {
        if let Some((from, until)) = self.looked {
            let mut days = self.store.days(from, until);
            days.trouble = trouble.cloned().unwrap_or_default();
            tell(State::Days(days));
        }
    }

    /// Says when it is not right any more.
    fn tell_coming(&mut self, tell: &dyn Fn(State), now: Timestamp) -> Option<Timestamp> {
        let (coming, changes) = self.store.coming(now);
        if self.told.as_ref() != Some(&coming) {
            self.told = Some(coming.clone());
            tell(State::Coming(coming));
        }
        changes
    }
}

/// Until when somebody was told of all events. It is kept, so that nothing is told twice and nothing is lost.
struct Seen {
    place: PathBuf,
    time: Timestamp,
    kept: Option<Timestamp>,
}

impl Seen {
    fn read(place: PathBuf) -> Self {
        let now = Timestamp::now();
        let kept = read_seconds(&place);
        let oldest = now.checked_sub(OLDEST).unwrap_or(now);
        Self { place, time: kept.map_or(now, |kept| kept.max(oldest)), kept }
    }

    /// From when until when somebody has to be told now.
    fn pass(&mut self, now: Timestamp) -> (Timestamp, Timestamp) {
        let from = if self.time.duration_since(now) > SET_BACK { now } else { self.time };
        self.time = from.max(now);
        (from, self.time)
    }

    fn keep(&mut self) {
        if self.kept.is_some_and(|kept| kept.as_second() == self.time.as_second()) {
            return;
        }
        self.kept = Some(self.time);
        if let Err(error) = write_whole(&self.place, format!("{}\n", self.time.as_second()).as_bytes()) {
            complain!("plumora-daemon: {}: {error}", self.place.display());
        }
    }
}

fn read_seconds(place: &Path) -> Option<Timestamp> {
    Timestamp::from_second(fs::read_to_string(place).ok()?.trim().parse().ok()?).ok()
}

fn until(time: Timestamp) -> Duration {
    Duration::try_from(time.duration_since(Timestamp::now())).unwrap_or(Duration::ZERO)
}

struct Keeper {
    shared: Arc<Mutex<Shared>>,
    tell: Arc<Tell>,
    remind: Box<dyn Fn(Vec<Happening>, Vec<Happening>) + Send>,
    zone: Box<dyn Fn() -> TimeZone + Send>,
    seen: Seen,
    watch: Watch,
}

impl Keeper {
    fn follow(&mut self, mut heard: Heard<()>) {
        self.read_files();
        let (mut changed, mut is_new) = (None::<SystemTime>, true);
        loop {
            let next = self.look(std::mem::take(&mut is_new));
            // Without an event nothing wakes up the computer.
            let next = next.map(|next| SystemTime::now() + LOOK.min(until(next)));
            if let Err(error) = wait_until(next.into_iter().chain(changed).min(), &[heard.file(), self.watch.as_fd()]) {
                complain!("plumora-daemon: the calendar cannot wait: {error}");
                thread::sleep(LOOK);
            }
            is_new |= !heard.take().is_empty();
            if self.watch.take() {
                changed.get_or_insert(SystemTime::now() + PAUSE);
            }
            // Also when somebody has set the clock back in between.
            if changed.is_some_and(|due| due <= SystemTime::now() || due > SystemTime::now() + PAUSE) {
                changed = None;
                self.read_files();
                lock(&self.shared).tell_days(&**self.tell, None);
                is_new = true;
            }
        }
    }

    fn read_files(&mut self) {
        // What comes after this look is heard.
        let mut shared = lock(&self.shared);
        self.watch.follow(&shared.store.folders());
        shared.store.look();
    }

    /// Reminds of what is due, and says when to look again. `is_new` is whether there may be other events than before.
    fn look(&mut self, is_new: bool) -> Option<Timestamp> {
        let now = Timestamp::now();
        let mut shared = lock(&self.shared);
        if shared.store.set_here(&(self.zone)()) {
            shared.tell_days(&**self.tell, None);
        }
        let (seen, until) = self.seen.pass(now);
        let (fresh, missed, next) = shared.store.reminders(seen, until);
        let changes = shared.tell_coming(&**self.tell, now);
        drop(shared);
        let is_due = !fresh.is_empty() || !missed.is_empty();
        if is_due || is_new && next.is_some() {
            // Before it is told: rather once than twice.
            self.seen.keep();
        }
        if is_due {
            (self.remind)(fresh, missed);
        }
        next.into_iter().chain(changes).min()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    use std::{env, fs, process};

    use jiff::tz::TimeZone;
    use jiff::{Timestamp, ToSpan};
    use plumora_link::{CalendarAct, Draft, Repeat, State};

    use super::{Calendar, SET_BACK, Seen, Ways};

    const LONG: Duration = Duration::from_secs(10);

    #[test]
    fn a_reminder_comes_once_also_after_a_new_start() {
        let folder = env::temp_dir().join(format!("plumora-calendar-start-{}", process::id()));
        let _ = fs::remove_dir_all(&folder);
        let zone = || TimeZone::get("Asia/Bangkok").unwrap();
        let start = || {
            let ((tell, told), (remind, reminded)) = (channel(), channel());
            let ways = Ways {
                folder: folder.join("calendars"),
                seen: folder.join("state/seen"),
                zone,
                tell: move |state| drop(tell.send(state)),
                remind: move |fresh: Vec<_>, missed: Vec<_>| drop(remind.send((fresh, missed))),
            };
            (Calendar::start(ways).unwrap(), told, reminded)
        };
        let (calendar, told, reminded) = start();
        assert_eq!(told.recv_timeout(LONG).unwrap(), State::Coming(Vec::new()));
        let now = Timestamp::now().to_zoned_datetime(zone()).datetime();
        let (from, until) = (now + 61.seconds(), now + 1.hour());
        let title = "Call".to_string();
        let draft = Draft { title, from, until, is_whole: false, repeats: Repeat::Never, reminder: Some(1) };
        calendar.act(CalendarAct::Add(draft)).unwrap();
        let (fresh, missed) = reminded.recv_timeout(LONG).unwrap();
        assert_eq!((fresh.len(), missed.len(), fresh[0].is.title.as_str()), (1, 0, "Call"));
        // Another daemon knows of it, and does not say it again.
        let (_calendar, told, reminded) = start();
        assert!(matches!(told.recv_timeout(LONG).unwrap(), State::Coming(all) if all.len() == 1));
        assert!(reminded.recv_timeout(Duration::from_millis(300)).is_err());
        // Another program writes an event.
        let text = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:x\nDTSTART:20990101\nEND:VEVENT\nEND:VCALENDAR";
        fs::create_dir_all(folder.join("calendars/work")).unwrap();
        fs::write(folder.join("calendars/work/x.ics"), text.replace("2099", &now.year().to_string())).unwrap();
        let next = format!("DTSTART:{}", (now.date() + 1.day()).strftime("%Y%m%d"));
        fs::write(folder.join("calendars/work/x.ics"), text.replace("DTSTART:20990101", &next)).unwrap();
        assert!(matches!(told.recv_timeout(LONG).unwrap(), State::Coming(all) if all.len() == 2));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_clock_that_is_set_right_tells_nothing_twice() {
        let time = |seconds| Timestamp::from_second(seconds).unwrap();
        let mut seen = Seen { place: "/nowhere".into(), time: time(10_000), kept: None };
        assert_eq!(seen.pass(time(10_010)), (time(10_000), time(10_010)));
        assert_eq!(seen.pass(time(10_005)), (time(10_010), time(10_010)));
        let back = 10_010 - SET_BACK.as_secs() - 1;
        assert_eq!(seen.pass(time(back)), (time(back), time(back)));
    }
}
