//! Reads translations in the form of gettext, for which there are many programs: the English text, and below it that of
//! the language. `tools/dev` reads them with this file, too, so its check finds the same texts as the desktop.

use std::mem::take;

#[derive(Default)]
pub struct Translation {
    /// Tells texts apart that are the same only in English, such as May and May in short. Mostly empty.
    pub context: String,
    pub english: String,
    pub own: String,
}

#[derive(Default)]
struct Entry {
    text: Translation,
    is_broken: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Context,
    English,
    Own,
    /// What is not known here, such as the forms for many of a thing.
    Other,
}

/// The translations that can be used, in their order. All others are left out: those that are missing, that a program
/// has guessed, that are cut off, and that do not have the same places for values.
pub fn read(file: &str) -> Vec<Translation> {
    let mut entries: Vec<Entry> = Vec::new();
    let (mut part, mut is_guess) = (Part::Other, false);
    for line in file.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(note) = line.strip_prefix('#') {
            is_guess |= note.starts_with(',') && note.contains("fuzzy");
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let (word, quoted) = line.split_at(line.find('"').unwrap_or(line.len()));
        let word = word.trim_end();
        if word == "msgctxt" || word == "msgid" && part != Part::Context {
            entries.push(Entry { is_broken: take(&mut is_guess), ..Entry::default() });
        }
        part = match word {
            "" => part,
            "msgctxt" => Part::Context,
            "msgid" => Part::English,
            "msgstr" => Part::Own,
            _ => Part::Other,
        };
        let Some(Entry { text, is_broken }) = entries.last_mut() else { continue };
        match (part, plain(quoted)) {
            (Part::Context, Some(more)) => text.context += &more,
            (Part::English, Some(more)) => text.english += &more,
            (Part::Own, Some(more)) => text.own += &more,
            _ => *is_broken = true,
        }
    }
    entries.into_iter().filter(|it| !it.is_broken && fits(&it.text)).map(|it| it.text).collect()
}

/// What stands between the quotation marks. Nothing if one of them is missing.
fn plain(quoted: &str) -> Option<String> {
    let mut signs = quoted.strip_prefix('"')?.chars();
    let mut plain = String::new();
    loop {
        match signs.next()? {
            '"' => return signs.as_str().is_empty().then_some(plain),
            '\\' => plain.push(match signs.next()? {
                'n' => '\n',
                't' => '\t',
                other => other,
            }),
            sign => plain.push(sign),
        }
    }
}

/// The first text of a file has no English: it says who made the file.
fn fits(text: &Translation) -> bool {
    let is_there = !text.english.is_empty() && !text.own.is_empty();
    // This sign stands where a file is not in UTF-8.
    is_there && !text.own.contains('\u{fffd}') && places(&text.english) == places(&text.own)
}

/// The names of all places for values, sorted.
fn places(mut text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    while let Some((_, name, rest)) = next_place(text) {
        names.push(name);
        text = rest;
    }
    names.sort_unstable();
    names
}

/// The first place for a value, such as `{time}`: what stands before it, its name, and the rest.
pub fn next_place(text: &str) -> Option<(&str, &str, &str)> {
    let is_name = |name: &str| !name.is_empty() && name.chars().all(|sign| sign.is_ascii_lowercase() || sign == '_');
    text.match_indices('{').find_map(|(at, _)| {
        let (name, rest) = text[at + 1..].split_once('}')?;
        is_name(name).then_some((&text[..at], name, rest))
    })
}
