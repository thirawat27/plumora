//! What the menu shows: programs, windows, pages of the settings, files and answers, all in the same form.

use std::path::PathBuf;

use plumora_look::files::{FOLDER, of_file};
use plumora_look::link::{Act, AlarmAct, Leave, TimerAct, WorkAct};
use plumora_look::programs::Program;
use plumora_look::settings::{Alarm, MENU_FAVORITES, PROGRAM_SETS, ProgramSet};
use plumora_look::surface::WindowId;
use plumora_look::words::{Words, to_say};
use plumora_look::{Desktop, Picture, picture};

use crate::disk::Disk;
use crate::files::folder_of;
use crate::gone::Gone;
use crate::kinds::{Part, kind_of};
use crate::pictures::SET;
use crate::sets::about;
use crate::used::Used;

/// So many of the programs that were started last are below the favorites.
const MOST_LAST: usize = 6;

/// What happens when it is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// By its id.
    Program(String),
    Window(WindowId),
    /// A page of the settings.
    Page(&'static str),
    Folder(PathBuf),
    File(PathBuf),
    /// Copies this text.
    Copy(String),
    /// Programs that are opened together, by the name of all of them.
    Set(String),
    Leave(Leave),
    /// Another set of work, or all of them.
    Work(WorkAct),
    /// A window that was closed.
    Reopen(Gone),
    /// A new timer, or the end of one.
    Timer(TimerAct),
    /// A new alarm.
    Alarm(AlarmAct),
    /// The same on a day that was said.
    Dated(Alarm),
    /// Something that the daemon does.
    Act(Box<Act>),
}

impl What {
    /// What comes after the menu, if it is not done at once.
    pub fn goes(&self) -> Option<Goes> {
        match self {
            Self::Leave(leave) => Some(Goes::Leave(Some(*leave))),
            Self::Work(does) => Some(Goes::Work(does.clone())),
            Self::Reopen(gone) => Some(Goes::Reopen(gone.clone())),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sign {
    /// The icon of the program with this id, or of a window that says so.
    Program(String),
    Window(String),
    Picture(Picture),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub what: What,
    pub sign: Sign,
    pub title: String,
    /// A few more words below it, or nothing.
    pub about: String,
}

/// Some entries, and what stands above them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    pub heading: Option<String>,
    pub entries: Vec<Entry>,
}

pub fn of_program(program: &Program) -> Entry {
    let id = program.id.clone();
    Entry {
        what: What::Program(id.clone()),
        sign: Sign::Program(id),
        title: program.name.clone(),
        about: program.generic.clone(),
    }
}

/// What comes after the menu.
pub enum Goes {
    /// Somebody wants to leave, and may already know how.
    Leave(Option<Leave>),
    Work(WorkAct),
    Reopen(Gone),
}

pub fn of_set(set: &ProgramSet, desktop: &Desktop) -> Entry {
    let what = match set.work {
        Some(_) => What::Work(WorkAct::Switch(set.name.clone())),
        None => What::Set(set.name.clone()),
    };
    Entry { what, sign: Sign::Picture(SET), title: set.name.clone(), about: about(set, desktop) }
}

/// Nothing for a program that is not installed any more.
pub fn of_gone(gone: &Gone, desktop: &Desktop) -> Option<Entry> {
    const AGAIN: Picture = picture!("icons", "window-restore");
    let program = desktop.programs.all().iter().find(|program| program.id == gone.program)?;
    let title = desktop.words.fill("Open again: {name}", &[("name", &program.name)]);
    let about = desktop.words.fill("Workspace {number}", &[("number", &gone.space.to_string())]);
    Some(Entry { what: What::Reopen(gone.clone()), sign: Sign::Picture(AGAIN), title, about })
}

/// The panel with all of them, by this name.
pub fn of_all_sets(title: &str, words: &Words) -> Entry {
    let (title, about) = (words.say(title).to_string(), words.say("Switch, or keep what is open now").to_string());
    Entry { what: What::Work(WorkAct::Choose), sign: Sign::Picture(SET), title, about }
}

pub fn of_file_at(path: PathBuf, is_folder: bool, home: Option<&PathBuf>) -> Entry {
    let title = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let (about, picture) = (folder_of(&path, home.map(PathBuf::as_path)), of_file(&path));
    let (what, picture) = match is_folder {
        true => (What::Folder(path), FOLDER),
        false => (What::File(path), picture),
    };
    Entry { what, sign: Sign::Picture(picture), title, about }
}

/// The ids of the favorites, as far as they are installed.
pub fn favorites(desktop: &Desktop) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for name in desktop.settings.get(&MENU_FAVORITES) {
        if let Some(program) = desktop.programs.called(&name).filter(|program| !all.contains(&program.id)) {
            all.push(program.id.clone());
        }
    }
    all
}

/// What a part of the menu has.
pub fn of_part(part: Part, desktop: &Desktop, used: &Used, disk: &Disk) -> Vec<Shelf> {
    let mut all = shelves(part, desktop, used, disk);
    if let Some(first) = all.first_mut().filter(|first| !first.entries.is_empty()) {
        first.heading = Some(desktop.words.say(part.title()).to_string());
    }
    all
}

fn shelves(part: Part, desktop: &Desktop, used: &Used, disk: &Disk) -> Vec<Shelf> {
    let shown = || desktop.programs.all().iter().filter(|program| program.is_shown);
    let called = |id: &str| desktop.programs.all().iter().find(|program| program.id == id);
    let shelf = |entries| vec![Shelf { heading: None, entries }];
    match part {
        Part::Favorites => {
            let ids = favorites(desktop);
            let entries = ids.iter().filter_map(|id| called(id)).map(of_program).collect();
            let last = used.last().filter(|id| !ids.iter().any(|known| known == id)).filter_map(called);
            let last: Vec<Entry> = last.filter(|program| program.is_shown).take(MOST_LAST).map(of_program).collect();
            let mut all = shelf(entries);
            if !last.is_empty() {
                all.push(Shelf { heading: Some(desktop.words.say("Last used").to_string()), entries: last });
            }
            all
        }
        Part::All => shelf(in_order(shown().map(of_program).collect())),
        Part::Kind(kind) => {
            shelf(in_order(shown().filter(|program| kind_of(program) == kind).map(of_program).collect()))
        }
        Part::Sets => {
            let sets = desktop.settings.get(&PROGRAM_SETS);
            let all = of_all_sets(to_say("Choose or keep…"), &desktop.words);
            shelf(sets.iter().map(|set| of_set(set, desktop)).chain([all]).collect())
        }
        Part::Places => shelf(disk.places.iter().map(|place| of_place(place, &desktop.words)).collect()),
        Part::Recent => {
            let home = disk.places.first().map(|place| &place.path);
            shelf(disk.recent.iter().map(|path| of_file_at(path.clone(), false, home)).collect())
        }
    }
}

fn of_place(place: &crate::disk::Place, words: &Words) -> Entry {
    let title = place.title.clone().unwrap_or_else(|| words.say("Home folder").to_string());
    let what = What::Folder(place.path.clone());
    Entry { what, sign: Sign::Picture(place.picture), title, about: String::new() }
}

/// By their names as people read them: without regard to large letters and accents.
fn in_order(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.sort_by_cached_key(|entry| (thai_order(&plumora_search::fold(&entry.title)), entry.title.clone()));
    entries
}

/// Thai writes some vowels before the letter after which they are spoken, and its dictionaries go by that letter.
fn thai_order(text: &str) -> String {
    let mut signs: Vec<char> = text.chars().collect();
    let mut place = 0;
    while place + 1 < signs.len() {
        if matches!(signs[place], 'เ'..='ไ') && matches!(signs[place + 1], 'ก'..='ฮ') {
            signs.swap(place, place + 1);
            place += 1;
        }
        place += 1;
    }
    signs.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Entry, Sign, What, in_order, of_file_at};
    use crate::pictures::ANSWER;

    #[test]
    fn names_are_in_the_order_of_a_dictionary() {
        let entry = |title: &str| Entry {
            what: What::Program(String::new()),
            sign: Sign::Picture(ANSWER),
            title: title.into(),
            about: String::new(),
        };
        let order = |titles: &[&str]| -> Vec<String> {
            in_order(titles.iter().map(|title| entry(title)).collect()).into_iter().map(|it| it.title).collect()
        };
        assert_eq!(order(&["zip", "Éclair", "apple", "Files", "Apple"]), ["Apple", "apple", "Éclair", "Files", "zip"]);
        assert_eq!(order(&["ไฟล์", "เกม", "ขยะ", "กล้อง"]), ["กล้อง", "เกม", "ขยะ", "ไฟล์"]);
    }

    #[test]
    fn a_file_says_where_it_is() {
        let home = PathBuf::from("/home/a");
        let entry = of_file_at("/home/a/Documents/b.pdf".into(), false, Some(&home));
        assert_eq!((entry.title.as_str(), entry.about.as_str()), ("b.pdf", "~/Documents"));
        assert_eq!(of_file_at("/".into(), true, Some(&home)).title, "");
    }
}
