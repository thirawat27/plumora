//! The files of the calendars: a folder for each calendar, and in it a file for each event. Other programs can write there
//! too, so what stands in a file is never taken for granted.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use plumora_base::{complain, write_whole};
use plumora_link::{Days, Draft, EventId, Happening};

use crate::change;
use crate::event::Series;
use crate::files::{Look, is_name, look_of, names, new_uid, own_folder, read_file};
use crate::text::{self, Part};

/// The calendar into which new events come if nobody says something else.
const OWN: &str = "personal";
/// Bigger files hold no event of a person, and more of them no life.
const BIGGEST: u64 = 1 << 20;
const MOST: usize = 20_000;
const MOST_CALENDARS: usize = 100;
/// What somebody opens can be all that another program had.
const BIGGEST_OPENED: u64 = 32 << 20;
const MOST_OPENED: usize = 5000;
/// More are never shown together, and not more of one event.
const SHOWN: usize = 2000;
const SHOWN_OF_ONE: usize = 200;
/// How far the next events are looked for.
const COMING_DAYS: i64 = 366;
const COMING: usize = 10;

struct Kept {
    look: Look,
    calendar: Part,
    all: Vec<Series>,
}

/// The calendar and the file.
type Place = (String, String);

/// How a file was before a change, and how it has been since.
struct Before {
    place: Place,
    was: Option<Vec<u8>>,
    is: Option<Vec<u8>>,
}

pub struct Store {
    folder: PathBuf,
    here: TimeZone,
    files: HashMap<Place, Kept>,
    /// Those that are no calendars, so that this is said once.
    broken: HashMap<Place, Look>,
    before: Vec<Before>,
    /// The calendar for new events.
    own: String,
}

impl Store {
    pub fn new(folder: PathBuf, here: TimeZone) -> Self {
        Self { folder, here, files: HashMap::new(), broken: HashMap::new(), before: Vec::new(), own: OWN.into() }
    }

    /// An empty name is for the usual one.
    pub fn set_own(&mut self, calendar: &str) {
        self.own = if calendar.is_empty() { OWN.into() } else { calendar.into() };
    }

    /// Somebody has gone to another zone, or changed it.
    pub fn set_here(&mut self, here: &TimeZone) -> bool {
        let is_new = self.here != *here;
        if is_new {
            self.here = here.clone();
            for kept in self.files.values_mut() {
                kept.all = Series::read(&kept.calendar, here);
            }
        }
        is_new
    }

    /// All folders that have to be watched.
    pub fn folders(&self) -> Vec<PathBuf> {
        let calendars = names(&self.folder).into_iter().map(|name| self.folder.join(name));
        let calendars = calendars.filter(|folder| folder.is_dir()).take(MOST_CALENDARS);
        std::iter::once(self.folder.clone()).chain(calendars).collect()
    }

    /// Reads what others have written since.
    pub fn look(&mut self) {
        let mut found = Vec::new();
        for calendar in names(&self.folder).into_iter().take(MOST_CALENDARS) {
            let files = names(&self.folder.join(&calendar)).into_iter().filter(|name| name.ends_with(".ics"));
            found.extend(files.map(|file| (calendar.clone(), file)));
        }
        if found.len() > MOST {
            complain!("plumora-daemon: there are more than {MOST} events in the calendars, and the rest is left out");
            found.truncate(MOST);
        }
        let known: std::collections::HashSet<&Place> = found.iter().collect();
        self.files.retain(|place, _| known.contains(place));
        self.broken.retain(|place, _| known.contains(place));
        for place in found {
            let Ok(look) = fs::metadata(self.path(&place)).map(|file| look_of(&file)) else {
                self.files.remove(&place);
                continue;
            };
            let is_known = self.files.get(&place).is_some_and(|kept| kept.look == look);
            if is_known || self.broken.get(&place) == Some(&look) {
                continue;
            }
            let read = read_file(&self.path(&place), BIGGEST).and_then(|bytes| text::read(&bytes));
            match read {
                Ok(calendar) => {
                    let all = Series::read(&calendar, &self.here);
                    self.broken.remove(&place);
                    self.files.insert(place, Kept { look, calendar, all });
                }
                Err(why) => {
                    // Its name can say what it is about, and stays out of the log.
                    complain!("plumora-daemon: a file in the calendar {} is left out: {why}", place.0);
                    self.files.remove(&place);
                    self.broken.insert(place, look);
                }
            }
        }
    }

    fn path(&self, (calendar, file): &Place) -> PathBuf {
        self.folder.join(calendar).join(file)
    }

    fn series(&self) -> impl Iterator<Item = (&Place, &Series)> {
        self.files.iter().flat_map(|(place, kept)| kept.all.iter().map(move |series| (place, series)))
    }

    pub fn days(&self, from: Date, until: Date) -> Days {
        let mut all = Vec::new();
        for (place, series) in self.series() {
            let (id, mut count) = (id_of(place, series), 0);
            series.between((from, until), &self.here, |turn| {
                count += 1;
                if count <= SHOWN_OF_ONE {
                    all.push(turn.told(&id, &self.here));
                }
            });
        }
        sort(&mut all);
        all.truncate(SHOWN);
        Days { from, until, all, trouble: String::new() }
    }

    /// What takes place now and next, and when that is not right any more.
    pub fn coming(&self, now: Timestamp) -> (Vec<Happening>, Option<Timestamp>) {
        let last = now.checked_add(jiff::SignedDuration::from_hours(COMING_DAYS * 24)).unwrap_or(Timestamp::MAX);
        let (mut all, mut changes) = (Vec::new(), None::<Timestamp>);
        for (place, series) in self.series() {
            let (id, mut count) = (id_of(place, series), 0);
            series.each(now, &self.here, |turn| {
                let is_near = turn.from < last && count < COMING;
                if is_near && (turn.until > now || turn.from >= now) {
                    count += 1;
                    let next = if turn.from > now { turn.from } else { turn.until };
                    changes = Some(changes.map_or(next, |changes| changes.min(next)));
                    all.push(turn.told(&id, &self.here));
                }
                is_near
            });
        }
        sort(&mut all);
        all.truncate(COMING);
        (all, changes)
    }

    /// Every event of which somebody has to be told after `seen` until `now`, once each, with those that are over by now
    /// in the second list. And when the next one is.
    pub fn reminders(&self, seen: Timestamp, now: Timestamp) -> (Vec<Happening>, Vec<Happening>, Option<Timestamp>) {
        let (mut fresh, mut missed, mut next) = (Vec::new(), Vec::new(), None::<Timestamp>);
        for (place, series) in self.series() {
            let id = id_of(place, series);
            let after = series.reminders((seen, now), &self.here, |time, turn| {
                let told = turn.told(&id, &self.here);
                // A reminder can also come after the end, and then it is not late.
                let is_over = turn.until < now && time < turn.until;
                let all: &mut Vec<Happening> = if is_over { &mut missed } else { &mut fresh };
                if all.len() < SHOWN && !all.contains(&told) {
                    all.push(told);
                }
            });
            next = next.into_iter().chain(after).min();
        }
        sort(&mut fresh);
        sort(&mut missed);
        (fresh, missed, next)
    }

    pub fn add(&mut self, draft: &Draft, now: Timestamp) -> Result<(), String> {
        change::check(draft)?;
        let uid = new_uid().map_err(|error| error.to_string())?;
        let made = change::made(&uid, draft, &self.here, now);
        self.before.clear();
        self.write((self.own.clone(), format!("{uid}.ics")), Some(&made))
    }

    pub fn change(
        &mut self,
        event: &EventId,
        was: jiff::civil::DateTime,
        to: &Draft,
        now: Timestamp,
    ) -> Result<(), String> {
        change::check(to)?;
        let (place, mut calendar) = self.find(event)?;
        change::change(&mut calendar, (&event.uid, was), to, &self.here, now)?;
        self.before.clear();
        self.write(place, Some(&calendar))
    }

    pub fn delete(
        &mut self,
        event: &EventId,
        only: Option<jiff::civil::DateTime>,
        now: Timestamp,
    ) -> Result<(), String> {
        let (place, mut calendar) = self.find(event)?;
        let is_left = match only {
            Some(when) => {
                change::leave_out(&mut calendar, (&event.uid, when), &self.here, now)?;
                true
            }
            None => change::remove(&mut calendar, &event.uid),
        };
        self.before.clear();
        self.write(place, is_left.then_some(&calendar))
    }

    /// Puts all events of a file into the calendar, and says how many. One that is there already takes the new form.
    pub fn open(&mut self, file: &Path) -> Result<usize, String> {
        self.take_in(&read_file(file, BIGGEST_OPENED)?)
    }

    fn take_in(&mut self, bytes: &[u8]) -> Result<usize, String> {
        let calendar = text::read(bytes)?;
        let mut trouble = None;
        let mut uid = || {
            new_uid().unwrap_or_else(|error| {
                trouble = Some(error.to_string());
                String::new()
            })
        };
        let all = change::split(&calendar, &mut uid);
        if let Some(error) = trouble {
            return Err(error);
        }
        let all: Vec<_> = all.into_iter().filter(|(_, part)| !Series::read(part, &self.here).is_empty()).collect();
        if all.is_empty() {
            return Err("there is no event in it".into());
        }
        if all.len() > MOST_OPENED || self.files.len() + all.len() > MOST {
            return Err(format!("there are more than {MOST_OPENED} events in it, or {MOST} in the calendar"));
        }
        let known: HashMap<String, Place> =
            self.series().map(|(place, series)| (series.uid.clone(), place.clone())).collect();
        self.before.clear();
        let count = all.len();
        for (uid, part) in all {
            let place = match known.get(&uid) {
                // Only if nothing else is in that file.
                Some(place) if self.files.get(place).is_some_and(|kept| kept.all.len() == 1) => place.clone(),
                _ => {
                    let is_free = !self.path(&(self.own.clone(), format!("{uid}.ics"))).exists();
                    let name = if is_free && is_name(&uid) { uid } else { new_uid().map_err(|it| it.to_string())? };
                    (self.own.clone(), format!("{name}.ics"))
                }
            };
            self.write(place, Some(&part))?;
        }
        Ok(count)
    }

    /// Takes the last change back.
    pub fn back(&mut self) -> Result<(), String> {
        let before = std::mem::take(&mut self.before);
        if before.is_empty() {
            return Err("there is nothing to take back".into());
        }
        let is_same = |one: &Before| read_file(&self.path(&one.place), BIGGEST).ok() == one.is;
        if !before.iter().all(is_same) {
            return Err("another program has changed the event since".into());
        }
        let done: io::Result<()> = before.iter().try_for_each(|one| match &one.was {
            Some(bytes) => write_whole(&self.path(&one.place), bytes),
            None => fs::remove_file(self.path(&one.place)),
        });
        self.look();
        done.map_err(|error| format!("the calendar cannot be written: {error}"))
    }

    /// Only what is there counts, whatever somebody says.
    fn find(&self, event: &EventId) -> Result<(Place, Part), String> {
        let place = (event.calendar.clone(), event.file.clone());
        let kept = self.files.get(&place).filter(|kept| kept.all.iter().any(|series| series.uid == event.uid));
        let kept = kept.ok_or("this event is not there any more")?;
        Ok((place, kept.calendar.clone()))
    }

    /// Without a calendar the file goes.
    fn write(&mut self, place: Place, calendar: Option<&Part>) -> Result<(), String> {
        let path = self.path(&place);
        let was = read_file(&path, BIGGEST).ok();
        let is = calendar.map(|calendar| {
            let mut bytes = Vec::new();
            calendar.write(&mut bytes);
            bytes
        });
        if is.as_ref().is_some_and(|bytes| bytes.len() as u64 > BIGGEST) {
            return Err("the event is too big".into());
        }
        let done = match &is {
            // What somebody does is nobody else's business.
            Some(bytes) => own_folder(&self.folder).and_then(|()| write_whole(&path, bytes)),
            None => fs::remove_file(&path),
        };
        done.map_err(|error| format!("the calendar cannot be written: {error}"))?;
        self.before.push(Before { place: place.clone(), was, is });
        match calendar.zip(fs::metadata(&path).ok()) {
            Some((calendar, file)) => {
                let all = Series::read(calendar, &self.here);
                self.files.insert(place, Kept { look: look_of(&file), calendar: calendar.clone(), all });
            }
            None => {
                self.files.remove(&place);
            }
        }
        Ok(())
    }
}

fn id_of((calendar, file): &Place, series: &Series) -> EventId {
    EventId { calendar: calendar.clone(), file: file.clone(), uid: series.uid.clone() }
}

/// What lasts whole days comes first.
fn sort(all: &mut [Happening]) {
    all.sort_by(|one, two| {
        let key = |it: &Happening| (it.is.from, !it.is.is_whole, it.is.until);
        key(one).cmp(&key(two)).then_with(|| one.is.title.cmp(&two.is.title))
    });
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
