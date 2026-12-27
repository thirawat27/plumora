//! The messages that came while the screen was locked. The desktop answers to the word `missed`, with a time behind it, with
//! a line for each that came later: its number, the name of the file of its program, what people call that, and where its
//! logo is. Only a program that may show more there has a title and a text behind these. The lock shows what it gets, so
//! the desktop decides, by the rules for messages.

use crate::apps;
use crate::notices;
use crate::shell::clean;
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

/// What the desktop answers.
pub fn all(since: u64) -> String {
    write(&notices::missed(since))
}

fn write(messages: &[notices::Missed]) -> String {
    let mut all = String::new();
    for message in messages.iter().take(MOST) {
        let sender = &message.sender;
        let logo = sender.logo.as_ref().and_then(|logo| logo.to_str());
        let logo = logo.filter(|logo| !logo.contains(char::is_control)).unwrap_or_default();
        let (title, text) = message.words.as_ref().map_or(("", ""), |(title, text)| (title, text));
        let [key, name, title, text] = [&sender.key, &sender.name, title, text].map(clean);
        let line = format!("{}\t{key}\t{name}\t{logo}\t{title}\t{text}\n", message.id);
        // More does not fit into one answer.
        if all.len() + line.len() > crate::LONGEST {
            break;
        }
        all += &line;
    }
    all
}

/// Asks the desktop. Nothing at all is no answer, which is not the same as no messages.
pub fn ask(since: u64) -> Option<Vec<Missed>> {
    let text = crate::question(&["missed", &since.to_string()]).ok()?;
    let mut all = read(&text);
    for missed in &mut all {
        let logo = missed.picture.take().and_then(|logo| apps::as_png(&logo));
        missed.picture = logo.filter(|logo| logo.metadata().is_ok_and(|it| it.is_file()));
    }
    Some(all)
}

fn read(text: &str) -> Vec<Missed> {
    let line = |line: &str| {
        let mut parts = line.split('\t');
        let number = parts.next()?.parse().ok()?;
        let mut next = || parts.next().unwrap_or_default();
        let [program, name, logo, title, text] = std::array::from_fn(|_| next());
        let picture = Some(PathBuf::from(logo)).filter(|logo| logo.is_absolute());
        let [program, name, title, text] = [program, name, title, text].map(clean);
        let name = if name.is_empty() { program.clone() } else { name };
        (!name.is_empty()).then_some(Missed { number, program, name, title, text, picture })
    };
    text.lines().filter_map(line).take(MOST).collect()
}

/// All by their programs: how many, and the newest one. The program with the newest message goes first, as they come.
pub fn by_program(all: &[Missed]) -> Vec<(usize, Missed)> {
    let mut programs: Vec<(usize, Missed)> = Vec::new();
    for missed in all {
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

    fn message(id: u32, name: &str, words: Option<(&str, &str)>) -> notices::Missed {
        let sender =
            notices::Sender { key: name.to_string(), name: name.to_string(), logo: Some("/a b.svg".into()) };
        let words = words.map(|(title, text)| (title.to_string(), text.to_string()));
        notices::Missed { id, sender, words }
    }

    #[test]
    fn the_text_is_told_only_where_it_may_be() {
        let messages = [message(3, "Mail", None), message(2, "Chat\t", Some(("Hello", "a\tb\nc")))];
        let text = write(&messages);
        assert_eq!(text, "3\tMail\tMail\t/a b.svg\t\t\n2\tChat\tChat\t/a b.svg\tHello\ta b c\n");
        let all = read(&text);
        assert_eq!((all[0].number, all[0].name.as_str(), all[0].title.as_str()), (3, "Mail", ""));
        assert_eq!((all[1].title.as_str(), all[1].text.as_str()), ("Hello", "a b c"));
        assert_eq!(all[1].picture, Some(PathBuf::from("/a b.svg")));
        // However much they say, the answer comes.
        let long = "ก".repeat(5000);
        let text = write(&vec![message(1, &long, Some((&long, &long))); 200]);
        assert!(text.len() <= crate::LONGEST && read(&text).len() > 10);
    }

    #[test]
    fn a_strange_answer_is_no_message() {
        for text in
            ["", "\n\n", "x\ty\tz", "-1\ta\tb", "1", "1\t\t\t\tTitle\tText", "99999999999999999999\ta\ta"]
        {
            assert_eq!(read(text), [], "{text:?}");
        }
        assert_eq!(read(&"1\ta\ta\t\t\n".repeat(1000)).len(), MOST);
        let long = read(&format!("1\ta\t{}\n", "ก".repeat(5000)));
        assert_eq!(long[0].name.chars().count(), 120);
    }

    #[test]
    fn each_program_says_its_newest_message() {
        let text = "9\tb\tB\t\t\t\n8\ta\tA\t\tNewer\t\n7\ta\tA\t\tNew\t\n";
        let missed = by_program(&read(text));
        let short: Vec<_> =
            missed.iter().map(|(count, it)| (*count, it.name.as_str(), it.title.as_str())).collect();
        assert_eq!(short, [(1, "B", ""), (2, "A", "Newer")]);
        assert!(by_program(&read("")).is_empty());
    }
}
