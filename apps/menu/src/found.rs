//! Everything that a text finds, in one list with the best first.

use std::path::PathBuf;

use plumora_look::Desktop;
use plumora_look::link::Ways;
use plumora_look::programs::Program;
use plumora_look::settings::PROGRAM_SETS;
use plumora_look::surface::Window;
use plumora_look::words::{Words, to_say};
use plumora_search::{Field, Query, answer};

use crate::entries::{Entry, Sign, What, of_all_sets, of_file_at, of_gone, of_program, of_set};
use crate::files::File;
use crate::gone::Gone;
use crate::leave::choices;
use crate::leave_view::KINDS;
use crate::pages::{PAGES, THINGS, called};
use crate::pictures::ANSWER;
use crate::sets::WORK;
use crate::used::Used;

/// More of one kind would hide the others.
const MOST_PROGRAMS: usize = 12;
const MOST_WINDOWS: usize = 6;
const MOST_PAGES: usize = 5;
const MOST_SETS: usize = 5;
/// What people may write for the panel with all sets.
const WORDS: &str = to_say("switch activity save session workspace");
/// The same for the windows that were closed.
const CLOSED: &str = to_say("reopen closed window again undo restore");
/// For each time that somebody has started a program, up to ten times.
const USED: u32 = 80;

/// With each entry, how well it fits.
type Ranked = Vec<(u32, Entry)>;

pub fn find(text: &str, desktop: &Desktop, used: &Used, files: &[File], home: Option<&PathBuf>) -> Vec<Entry> {
    let query = Query::new(text);
    let mut all = programs(&query, desktop.programs.all(), used);
    all.extend(windows(&query, &desktop.windows));
    all.extend(sets(&query, desktop));
    all.extend(pages(&query, &desktop.words));
    all.extend(files.iter().map(|file| (file.rank, of_file_at(file.path.clone(), file.is_folder, home))));
    // Of two that fit equally well, a program comes before a window, and a file last.
    all.sort_by_key(|(rank, _)| u32::MAX - rank);
    let answer = answer(text).map(|answer| {
        let title = answer.unit.map_or_else(|| answer.number.clone(), |unit| format!("{} {unit}", answer.number));
        let about = desktop.words.say("Copy").to_string();
        Entry { what: What::Copy(answer.number), sign: Sign::Picture(ANSWER), title, about }
    });
    answer.into_iter().chain(all.into_iter().map(|(_, entry)| entry)).collect()
}

/// The windows that were closed, the last one first. They come after all others, as something that is there is mostly
/// what somebody looks for.
pub fn reopens(text: &str, closed: &[Gone], desktop: &Desktop) -> Vec<Entry> {
    let query = Query::new(text);
    let fits = [Field::new(desktop.words.say(CLOSED), 60), Field::new(CLOSED, 55)];
    if query.rank(&fits).is_none() { Vec::new() } else { closed.iter().filter_map(|it| of_gone(it, desktop)).collect() }
}

/// The ways to leave come last: nobody is to press Enter for one of them by mistake.
pub fn ways_out(text: &str, words: &Words, ways: &Ways) -> Vec<Entry> {
    let query = Query::new(text);
    let known = choices(ways);
    let found = KINDS.iter().filter(|kind| known.contains(&kind.leave)).filter_map(|kind| {
        let fields = [
            Field::new(words.say(kind.name), 80),
            Field::new(kind.name, 75),
            Field::new(words.say(kind.words), 60),
            Field::new(kind.words, 55),
        ];
        let (title, about) = (words.say(kind.name).to_string(), String::new());
        Some((
            query.rank(&fields)?,
            Entry { what: What::Leave(kind.leave), sign: Sign::Picture(kind.picture), title, about },
        ))
    });
    best(found.collect(), KINDS.len()).into_iter().map(|(_, entry)| entry).collect()
}

fn best(mut found: Ranked, most: usize) -> Ranked {
    found.sort_by_key(|(rank, _)| u32::MAX - rank);
    found.truncate(most);
    found
}

fn programs(query: &Query, all: &[Program], used: &Used) -> Ranked {
    let rank = |program: &Program| {
        let keywords = program.keywords.join(" ");
        let fields = [
            Field::new(&program.name, 100),
            Field::new(&program.plain_name, 95),
            Field::new(&program.generic, 70),
            Field::new(&keywords, 60),
            Field::new(&program.id, 50),
        ];
        Some(query.rank(&fields)? + USED * used.count(&program.id).min(10))
    };
    let shown = all.iter().filter(|program| program.is_shown);
    best(shown.filter_map(|program| Some((rank(program)?, of_program(program)))).collect(), MOST_PROGRAMS)
}

fn windows(query: &Query, all: &[Window]) -> Ranked {
    let found = all.iter().filter_map(|window| {
        let rank = query.rank(&[Field::new(&window.title, 85), Field::new(&window.program, 60)])?;
        let sign = Sign::Window(window.program.clone());
        Some((rank, Entry { what: What::Window(window.id), sign, title: window.title.clone(), about: String::new() }))
    });
    best(found.filter(|(_, entry)| !entry.title.is_empty()).collect(), MOST_WINDOWS)
}

/// The sets, by their names, and the panel with all of them.
fn sets(query: &Query, desktop: &Desktop) -> Ranked {
    let words = &desktop.words;
    let found = desktop.settings.get(&PROGRAM_SETS).into_iter().filter_map(|set| {
        let fields = [
            Field::new(&set.name, 98),
            Field::new(words.say(to_say("Sets of programs")), 60),
            Field::new("Sets of programs", 55),
        ];
        Some((query.rank(&fields)?, of_set(&set, desktop)))
    });
    let all = [
        Field::new(words.say(WORK), 79),
        Field::new(WORK, 74),
        Field::new(words.say(WORDS), 50),
        Field::new(WORDS, 45),
    ];
    let all = query.rank(&all).map(|rank| (rank, of_all_sets(WORK, words)));
    best(found.chain(all).collect(), MOST_SETS)
}

/// The pages of the settings and what is on them, in the language of the person and in English.
fn pages(query: &Query, words: &Words) -> Ranked {
    let settings = words.say("Settings");
    let entry = |page: &crate::pages::Page, title: &str, about: String| Entry {
        what: What::Page(page.name),
        sign: Sign::Picture(page.icon),
        title: words.say(title).to_string(),
        about,
    };
    // One title is enough where a page is about one thing.
    let whole = PAGES.iter().filter(|page| !THINGS.iter().any(|thing| thing.title == page.title)).filter_map(|page| {
        let fields = [Field::new(words.say(page.title), 80), Field::new(page.title, 75), Field::new(settings, 40)];
        // The word `settings` alone would find all of them.
        if query.rank(&fields[2..]).is_some() {
            return None;
        }
        Some((query.rank(&fields)?, entry(page, page.title, settings.to_string())))
    });
    let things = THINGS.iter().filter_map(|thing| {
        let page = called(thing.page)?;
        let fields = [
            Field::new(words.say(thing.title), 78),
            Field::new(thing.title, 72),
            Field::new(words.say(thing.words), 55),
            Field::new(thing.words, 50),
            // As in the file with the settings.
            Field::new(thing.setting, 45),
        ];
        let about = format!("{settings} · {}", words.say(page.title));
        Some((query.rank(&fields)?, entry(page, thing.title, about)))
    });
    best(whole.chain(things).collect(), MOST_PAGES)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use plumora_look::link::{Leave, WayOut, Ways};
    use plumora_look::programs::Program;
    use plumora_look::surface::{Window, WindowId};
    use plumora_look::words::{Language, Words};
    use plumora_search::Query;

    use super::{pages, programs, ways_out, windows};
    use crate::entries::What;
    use crate::used::Used;

    fn titles(found: super::Ranked) -> Vec<String> {
        found.into_iter().map(|(_, entry)| entry.title).collect()
    }

    #[test]
    fn programs_are_found_by_all_that_is_said_of_them() {
        let folder = std::env::temp_dir().join(format!("plumora-menu-found-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let all: Vec<Program> = [
            ("a", "Name=Files\nName[th]=ไฟล์\nGenericName=File Manager"),
            ("b", "Name=Firefox\nKeywords=Internet;WWW;"),
            ("c", "Name=Profiler"),
            ("d", "Name=Hidden Files\nNoDisplay=true"),
        ]
        .into_iter()
        .map(|(id, lines)| {
            let file: PathBuf = folder.join(format!("{id}.desktop"));
            fs::write(&file, format!("[Desktop Entry]\nType=Application\nExec=true\n{lines}\n")).unwrap();
            Program::read(&file, &["th"]).unwrap()
        })
        .collect();
        fs::remove_dir_all(&folder).unwrap();
        let find = |text: &str, used: &Used| titles(programs(&Query::new(text), &all, used));
        let mut used = Used::default();
        assert_eq!(find("fil", &used), ["ไฟล์", "Profiler"]);
        assert_eq!((find("ไฟล", &used), find("manager", &used)), (vec!["ไฟล์".into()], vec!["ไฟล์".into()]));
        assert_eq!(find("www", &used), ["Firefox"]);
        assert_eq!(find("fi", &used), ["Firefox", "ไฟล์", "Profiler"]);
        // What somebody uses every day comes first.
        (0..10).for_each(|_| used.add("a"));
        assert_eq!(find("fi", &used)[0], "ไฟล์");
    }

    #[test]
    fn the_ways_out_are_found_as_people_call_them() {
        let thai = Words::of(Language::from_locale("th_TH.UTF-8"));
        let all = [Leave::Sleep, Leave::Restart, Leave::Off].map(|leave| WayOut { leave, asks: false }).to_vec();
        let ways = Ways { all, ..Ways::default() };
        let first = |text: &str| ways_out(text, &thai, &ways).into_iter().next().map(|entry| entry.what);
        for (text, leave) in
            [("ปิดเครื่อง", Leave::Off), ("shut", Leave::Off), ("reboot", Leave::Restart), ("logo", Leave::LogOut)]
        {
            assert_eq!(first(text), Some(What::Leave(leave)), "{text}");
        }
        assert_eq!(first("hibernate"), None);
    }

    #[test]
    fn windows_are_found_by_their_titles() {
        let window = |id, title: &str| Window {
            id: WindowId(id),
            title: title.into(),
            program: "org.mail".into(),
            ..Window::default()
        };
        let all = [window(1, "Inbox - Mail"), window(2, ""), window(3, "Sent")];
        assert_eq!(titles(windows(&Query::new("inbox"), &all)), ["Inbox - Mail"]);
        assert_eq!(titles(windows(&Query::new("mail"), &all)), ["Inbox - Mail", "Sent"]);
    }

    #[test]
    fn settings_are_found_in_both_languages() {
        let thai = Words::of(Language::from_locale("th_TH.UTF-8"));
        let first = |text: &str| titles(pages(&Query::new(text), &thai)).into_iter().next();
        for text in ["dark", "โหมดมืด", "มืด"] {
            assert_eq!(first(text).as_deref(), Some(thai.say("Dark mode")), "{text}");
        }
        assert_eq!(first("wallpapr").as_deref(), Some(thai.say("Wallpaper")));
        for (texts, title) in [
            (["slow", "เครื่องช้า", "ช้า"], "The computer is slow"),
            (["no internet", "เน็ตไม่ได้", "ไม่มีเน็ต"], "There is no internet"),
            (["no sound", "ไม่มีเสียง", "ไม่ได้ยิน"], "There is no sound"),
            (["battery drains", "แบตหมดเร็ว", "แบตเตอรี่หมดเร็ว"], "The battery empties fast"),
        ] {
            for text in texts {
                assert_eq!(first(text).as_deref(), Some(thai.say(title)), "{text}");
            }
        }
        assert_eq!(first("เครือข่าย").as_deref(), Some(thai.say("Network")));
        assert_eq!(first("เมาส์").as_deref(), Some(thai.say("Mouse and touchpad")));
        assert_eq!(titles(pages(&Query::new("autostart"), &thai)), [thai.say("Programs at the login")]);
        let login = titles(pages(&Query::new(thai.say("Programs at the login")), &thai));
        assert_eq!(login, [thai.say("Programs at the login")]);
        assert!(pages(&Query::new("settings"), &Words::of(Language::from_locale("C"))).is_empty());
    }
}
