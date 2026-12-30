//! Where the appointments are: files of the person, one of ours, and what came from the net.

use super::ics::{self, Event, MOST_BYTES, MOST_ENTRIES};
use super::server::{self, Outcome, Source};
use super::{Entry, fetch, hold_files};
use crate::folders;
use crate::shell::{keep_secret, kept};
use crate::system::zone::Zone;
use std::io::{Error, Read, Result};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use undora_shared::files::{text_of, write_whole};

/// How many files are read, and how many addresses are asked.
const MOST_FILES: usize = 2000;
const MOST_ADDRESSES: usize = 20;
/// How long a calendar from the net is good.
const HOUR: Duration = Duration::from_secs(3600);
/// How long the appointments of some days are looked for.
const LONGEST_LOOK: Duration = Duration::from_secs(3);
/// The file in which the appointments are that were made here.
const OWN: &str = "plumora.ics";

/// An appointment that somebody makes here, in the time that the clock shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Agenda {
    events: Arc<Vec<Event>>,
    /// The files with their ages, to see whether something is new.
    files: Vec<(PathBuf, SystemTime, u64)>,
    here: Zone,
}

/// Files of other programs are here too, as those of vdirsyncer are.
pub fn folder() -> Option<PathBuf> {
    Some(folders::data()?.join("calendars"))
}

pub fn cache() -> Option<PathBuf> {
    folders::in_home(".cache/plumora/calendars")
}

/// The file for an address. Its name does not tell the address.
fn cached(address: &str) -> Option<PathBuf> {
    Some(cache()?.join(format!("{}.ics", mark_of(address))))
}

/// A name for a file that does not tell the address.
pub fn mark_of(address: &str) -> String {
    let mark = address
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |all, byte| (all ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{mark:016x}")
}

pub fn addresses() -> Vec<String> {
    let text = kept("calendars").unwrap_or_default();
    text.lines().filter_map(fetch::address).take(MOST_ADDRESSES).collect()
}

/// Such an address often is the only key to the calendar, so nobody else can read the file.
fn keep_addresses(addresses: &[String]) -> Result<()> {
    keep_secret("calendars", &addresses.iter().map(|address| format!("{address}\n")).collect::<String>())
}

/// Makes an empty file that nobody else can read, if there is none.
fn make_private(file: &Path) -> Result<()> {
    if !file.exists() {
        std::fs::File::options().create_new(true).write(true).mode(0o600).open(file)?;
    }
    Ok(())
}

/// Adds a calendar from the net and brings it at once. Nothing is kept of one that does not answer.
pub fn add_address(text: &str) -> Result<()> {
    let address = fetch::address(text).ok_or_else(|| Error::other("this is no address"))?;
    let all = addresses();
    if all.contains(&address) {
        return Ok(());
    }
    if all.len() >= MOST_ADDRESSES {
        return Err(Error::other("there are too many"));
    }
    bring(&address)?;
    let _files = hold_files();
    // It took its time, and there can be others now.
    let mut all = addresses();
    all.push(address);
    keep_addresses(&all)
}

pub fn remove_address(address: &str) -> Result<()> {
    let _files = hold_files();
    let left: Vec<String> = addresses().into_iter().filter(|known| known != address).collect();
    keep_addresses(&left)?;
    forget(address)
}

/// Takes away what was brought from an address.
fn forget(address: &str) -> Result<()> {
    let Some(file) = cached(address) else { return Ok(()) };
    for file in [fetch::mark_of(&file), file] {
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn bring(address: &str) -> Result<()> {
    let folder = cache().ok_or_else(|| Error::other("there is no home"))?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
    fetch::fetch(address, &cached(address).ok_or_else(|| Error::other("there is no home"))?)
}

/// The addresses whose calendars are older than an hour.
fn old_ones() -> Vec<String> {
    addresses().into_iter().filter(|address| is_old(cached(address))).collect()
}

fn is_old(file: Option<PathBuf>) -> bool {
    let age = file.and_then(|file| file.metadata().ok()?.modified().ok()?.elapsed().ok());
    age.is_none_or(|age| age >= HOUR)
}

/// Brings what is old, but not while the way costs something. Tells whether it was tried.
pub fn renew() -> bool {
    let old = old_ones();
    let server = server::server().map_or(Vec::new(), |server| server.calendars);
    let is_server_old = server.iter().any(|one| is_old(server::file_of(&one.address)));
    if old.is_empty() && !is_server_old {
        return true;
    }
    if fetch::is_costly() {
        return false;
    }
    for address in old {
        if let Err(error) = bring(&address) {
            // Which one it was is nobody else's business.
            eprintln!("a calendar stays as it is: {error}");
        }
        let _files = hold_files();
        // The person has removed it meanwhile.
        if !addresses().contains(&address)
            && let Err(error) = forget(&address)
        {
            eprintln!("a calendar that was removed is still here: {error}");
        }
    }
    if is_server_old && let Err(error) = server::renew() {
        eprintln!("the calendars of the server stay as they are: {error}");
    }
    true
}

impl Agenda {
    /// Reads all files again if one of them is new.
    pub fn renewed(&self) -> Option<Self> {
        let mut files = Vec::new();
        if let Some(folder) = folder() {
            list(&folder, 0, &mut files);
        }
        files.extend(addresses().iter().filter_map(|address| known(cached(address)?)));
        let served = server::server().map_or(Vec::new(), |server| server.calendars);
        let served: Vec<_> =
            served.into_iter().filter_map(|one| Some((server::file_of(&one.address)?, one))).collect();
        files.extend(served.iter().filter_map(|(file, _)| known(file.clone())));
        files.sort();
        let here = Zone::here();
        if files == self.files && here == self.here {
            return None;
        }
        let own = folder().map(|folder| folder.join(OWN));
        let mut room = 4 * MOST_BYTES as u64;
        let mut events = Vec::new();
        for (file, _, size) in &files {
            // What does not fit any more is left out, and not the time of the person.
            let Some(rest) = room.checked_sub(*size) else {
                eprintln!("{} is left out: the calendars are too large", file.display());
                continue;
            };
            room = rest;
            let mut text = Vec::new();
            let read = std::fs::File::open(file)
                .and_then(|file| file.take(MOST_BYTES as u64).read_to_end(&mut text));
            if let Err(error) = read {
                eprintln!("{}: {error}", file.display());
                continue;
            }
            if let Some((_, calendar)) = served.iter().find(|(known, _)| known == file) {
                for item in server::items(&text) {
                    let mut found = ics::read(item.text.as_bytes());
                    let source = Source { calendar: calendar.address.clone(), href: item.href };
                    let (source, is_alone) = (Arc::new(source), found.len() == 1);
                    for event in &mut found {
                        event.source = Some(source.clone());
                        event.can_change = calendar.can_write && is_alone && !item.mark.is_empty();
                    }
                    events.append(&mut found);
                }
                continue;
            }
            let mut found = ics::read(&text);
            for event in &mut found {
                event.is_own = Some(file) == own.as_ref();
                event.can_change = event.is_own;
            }
            events.append(&mut found);
        }
        Some(Self { events: Arc::new(events), files, here })
    }

    /// What takes place between two moments on the clock here, in its order.
    pub fn entries(&self, from: i64, to: i64) -> Vec<Entry> {
        // A file full of rules that never have an end takes its time, and not that of the processor for ever.
        let begin = Instant::now();
        let in_time = self.events.iter().take_while(|_| begin.elapsed() < LONGEST_LOOK);
        let all = in_time.flat_map(|event| event.entries(from, to, &self.here));
        let mut all: Vec<Entry> = all.take(MOST_ENTRIES).collect();
        all.sort_by(|a, b| (!a.all_day, a.start, &a.title).cmp(&(!b.all_day, b.start, &b.title)));
        // The same calendar can be here twice.
        all.dedup_by(|a, b| (a.start, a.end, &a.title) == (b.start, b.end, &b.title));
        all
    }
}

fn known(file: PathBuf) -> Option<(PathBuf, SystemTime, u64)> {
    // A pipe would never end.
    let data = file.metadata().ok().filter(std::fs::Metadata::is_file)?;
    Some((file, data.modified().ok()?, data.len()))
}

/// The calendars in a folder, and in the folders in it.
fn list(folder: &Path, depth: usize, files: &mut Vec<(PathBuf, SystemTime, u64)>) {
    for entry in folder.read_dir().into_iter().flatten().flatten() {
        if files.len() >= MOST_FILES {
            return;
        }
        let path = entry.path();
        if path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("ics")) {
            files.extend(known(path));
        } else if depth < 2 && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            list(&path, depth + 1, files);
        }
    }
}

/// Writes an appointment into the file of this desktop, or to the server if the person wants that.
pub fn add(draft: &Draft) -> Result<()> {
    let uid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")?;
    let here = Zone::here();
    let time = |shown: i64| if draft.all_day { shown } else { here.time_of(shown) };
    let event = ics::write(
        &format!("{}@plumora", uid.trim()),
        &draft.title,
        time(draft.start),
        time(draft.end),
        draft.all_day,
    );
    if let Some(calendar) = server::server().and_then(|server| server.target) {
        return server::add_to(&calendar, uid.trim(), &with("", &event));
    }
    let _files = hold_files();
    let folder = folder().ok_or_else(|| Error::other("there is no home"))?;
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(OWN);
    make_private(&file)?;
    write_whole(&file, with(&text_of(&file)?, &event).as_bytes())
}

/// Gives one of them another title or time, wherever it stands. `anew` is for one on the server that somebody else
/// has changed too.
pub fn change(before: &Entry, draft: &Draft, anew: bool) -> Result<Outcome> {
    let here = Zone::here();
    if let Some(source) = &before.source {
        return server::change(source, before, draft, &here, anew);
    }
    let _files = hold_files();
    let file = folder().ok_or_else(|| Error::other("there is no home"))?.join(OWN);
    let uid = before.own.as_deref().filter(|_| before.can_change);
    let uid = uid.ok_or_else(|| Error::other("it cannot be changed here"))?;
    let text = ics::changed(&text_of(&file)?, Some(uid), before, draft, &here);
    let text = text.ok_or_else(|| Error::other("it is no longer there"))?;
    write_whole(&file, text.as_bytes())?;
    Ok(Outcome::Done)
}

/// Takes one of them out of that file again.
pub fn delete(uid: &str) -> Result<()> {
    let _files = hold_files();
    let file = folder().ok_or_else(|| Error::other("there is no home"))?.join(OWN);
    let text = text_of(&file)?;
    write_whole(&file, without(&text, uid).as_bytes())
}

fn with(text: &str, event: &str) -> String {
    const END: &str = "END:VCALENDAR";
    match text.rfind(END) {
        Some(end) => format!("{}{event}{}", &text[..end], &text[end..]),
        None => {
            format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Plumora//Plumora//EN\r\n{event}{END}\r\n")
        }
    }
}

/// The text without the appointments of this name. Everything else stays as somebody has written it.
fn without(text: &str, uid: &str) -> String {
    let (mut left, mut event) = (String::new(), None::<String>);
    let mut is_it = false;
    for line in text.split_inclusive('\n') {
        let word = line.trim_end();
        if event.is_none() && word.eq_ignore_ascii_case("BEGIN:VEVENT") {
            (event, is_it) = (Some(String::new()), false);
        }
        let Some(open) = &mut event else {
            left += line;
            continue;
        };
        open.push_str(line);
        is_it |= word
            .split_once(':')
            .is_some_and(|(name, value)| name.eq_ignore_ascii_case("UID") && value.trim() == uid);
        if word.eq_ignore_ascii_case("END:VEVENT") {
            let done = event.take().unwrap_or_default();
            if !is_it {
                left += &done;
            }
        }
    }
    left + &event.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_appointments_come_and_go() {
        let event = |uid: &str| ics::write(uid, "Tea", 0, 3600, false);
        let one = with("", &event("a"));
        let two = with(&one, &event("b"));
        assert_eq!(
            ics::read(two.as_bytes()).iter().map(|event| &event.uid[..]).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(without(&two, "b"), one);
        assert_eq!(without(&two, "c"), two);
        assert_eq!(ics::read(without(&two, "a").as_bytes()).len(), 1);
        // What others have written stays, also when it ends in the middle.
        let odd = "x\nBEGIN:VEVENT\nUID:a\n";
        assert_eq!(without(odd, "a"), odd);
    }

    #[test]
    fn files_are_read_when_something_is_new() {
        let folder = std::env::temp_dir().join(format!("undora-calendars-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("work/deep/deeper/too-deep.ics")).unwrap();
        std::fs::write(folder.join("a.ics"), with("", &ics::write("a", "Tea", 0, 60, false))).unwrap();
        std::fs::write(folder.join("work/b.ICS"), "nonsense").unwrap();
        std::fs::write(folder.join("notes.txt"), "").unwrap();
        let mut files = Vec::new();
        list(&folder, 0, &mut files);
        let mut names: Vec<_> = files.iter().map(|(path, ..)| path.file_name().unwrap().to_owned()).collect();
        names.sort();
        assert_eq!(names, ["a.ics", "b.ICS"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
