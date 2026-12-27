//! The messages that came while the screen was locked. The desktop answers to the word `missed` with a line for each:
//! its number, the name of the file of its program, and what people call that. Only a program that may show more
//! there has a title and a text behind these. The lock shows what it gets, so the desktop decides.

use crate::apps;
use crate::notice;
use crate::shell::media::clean;
use serde_json::Value;
use std::path::PathBuf;

/// So many are told, the newest ones.
const MOST: usize = 50;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missed {
    pub number: u64,
    pub program: String,
    pub name: String,
    pub title: String,
    pub text: String,
    /// The logo of the program.
    pub picture: Option<PathBuf>,
}

/// Whether the text of a program may be read by everybody who comes by. The settings of the messages can
/// say it for each one, by the name that is in `program_of`.
pub fn may_show(_program: &str) -> bool {
    false
}

/// Under which name a program is known here.
fn program_of(message: &Value) -> &str {
    let entry = notice::text(message, "desktop-entry");
    if entry.is_empty() { notice::text(message, "app-name") } else { entry }
}

/// What the desktop answers. It waits for mako, so nobody who draws may ask.
pub fn all() -> String {
    let mut messages = notice::list("ListNotifications");
    messages.extend(notice::list("ListHistory"));
    write(&messages, may_show)
}

fn write(messages: &[Value], may_show: impl Fn(&str) -> bool) -> String {
    let line = |message: &Value| {
        let number = message["id"]["data"].as_u64()?;
        let program = clean(program_of(message));
        let name = clean(notice::text(message, "app-name"));
        let more =
            |key: &str| if may_show(&program) { clean(notice::text(message, key)) } else { String::new() };
        Some(format!("{number}\t{program}\t{name}\t{}\t{}\n", more("summary"), more("body")))
    };
    messages.iter().filter_map(line).take(MOST).collect()
}

/// Asks the desktop. Nothing at all is no answer, which is not the same as no messages.
pub fn ask() -> Option<Vec<Missed>> {
    let text = crate::question("missed").ok()?;
    let mut all = read(&text);
    for missed in &mut all {
        let logo = [&missed.program, &missed.name].into_iter().find_map(|name| apps::logo(name));
        let logo = logo.and_then(|logo| apps::as_png(&logo));
        missed.picture = logo.filter(|logo| logo.metadata().is_ok_and(|it| it.is_file()));
    }
    Some(all)
}

fn read(text: &str) -> Vec<Missed> {
    let line = |line: &str| {
        let mut parts = line.split('\t').map(clean);
        let number = parts.next()?.parse().ok()?;
        let mut next = || parts.next().unwrap_or_default();
        let (program, name, title, text) = (next(), next(), next(), next());
        let name = if name.is_empty() { program.clone() } else { name };
        (!name.is_empty()).then_some(Missed { number, program, name, title, text, picture: None })
    };
    text.lines().filter_map(line).take(MOST).collect()
}

/// Those that came after the one with this number, by their programs: how many, and the newest one. The program with the
/// newest message goes first.
pub fn by_program(all: &[Missed], last: u64) -> Vec<(usize, Missed)> {
    let mut new: Vec<&Missed> = all.iter().filter(|missed| missed.number > last).collect();
    new.sort_by_key(|missed| std::cmp::Reverse(missed.number));
    new.dedup_by_key(|missed| missed.number);
    let mut programs: Vec<(usize, Missed)> = Vec::new();
    for missed in new {
        match programs.iter_mut().find(|(_, known)| known.name == missed.name) {
            Some((count, _)) => *count += 1,
            None => programs.push((1, missed.clone())),
        }
    }
    programs
}

/// Whether the desktop may answer at this place: only the person can listen in the folder of the session.
pub fn is_place(place: &std::path::Path) -> bool {
    let name = place.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    crate::socket().is_some_and(|own| place.parent() == own.parent()) && name.starts_with(crate::ANSWER)
}

/// The folder with the pictures of the person, if they have not chosen another one.
pub fn usual_folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let named = crate::system::ask(&["xdg-user-dir", "PICTURES"]).map(|path| PathBuf::from(path.trim()));
    // Without such a folder the answer is the home of the person.
    let named = named.filter(|path| path.is_absolute() && *path != home);
    Some(named.unwrap_or_else(|| home.join("Pictures")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(number: u64, name: &str, title: &str) -> Value {
        let text = |text: &str| serde_json::json!({ "type": "s", "data": text });
        serde_json::json!({
            "id": { "type": "u", "data": number },
            "app-name": text(name),
            "summary": text(title),
            "body": text("a\tb\nc"),
        })
    }

    #[test]
    fn the_text_is_told_only_where_it_may_be() {
        let messages = [message(3, "Mail", "Secret"), message(2, "Chat\t", "Hello")];
        let text = write(&messages, |program| program == "Chat");
        assert_eq!(text, "3\tMail\tMail\t\t\n2\tChat\tChat\tHello\ta b c\n");
        assert!(!write(&messages, may_show).contains("Hello"));
        let all = read(&text);
        assert_eq!((all[0].number, all[0].name.as_str(), all[0].title.as_str()), (3, "Mail", ""));
        assert_eq!((all[1].title.as_str(), all[1].text.as_str()), ("Hello", "a b c"));
    }

    #[test]
    fn a_strange_answer_is_no_message() {
        for text in
            ["", "\n\n", "x\ty\tz", "-1\ta\tb", "1", "1\t\t\tTitle\tText", "99999999999999999999\ta\ta"]
        {
            assert_eq!(read(text), [], "{text:?}");
        }
        assert_eq!(read(&"1\ta\ta\t\t\n".repeat(1000)).len(), MOST);
        let long = read(&format!("1\ta\t{}\n", "ก".repeat(5000)));
        assert_eq!(long[0].name.chars().count(), 120);
    }

    #[test]
    fn only_what_came_later_was_missed() {
        let text = "9\tb\tB\t\t\n4\ta\tA\t\t\n7\ta\tA\tNew\t\n7\ta\tA\tNew\t\n8\ta\tA\tNewer\t\n";
        let missed = by_program(&read(text), 4);
        let short: Vec<_> =
            missed.iter().map(|(count, it)| (*count, it.name.as_str(), it.title.as_str())).collect();
        assert_eq!(short, [(1, "B", ""), (2, "A", "Newer")]);
        assert!(by_program(&read(text), 9).is_empty());
    }
}
