//! Commands that the person types: which programs there are, what completes a word, and what was run before.

use crate::apps::is_there;
use crate::shell::{keep_secret, kept};
use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const FILE: &str = "commands";
/// How many of them are remembered.
const MOST: usize = 100;
/// How many ways there are to go on with a word. Nobody reads more.
const WAYS: usize = 200;

/// The names of all programs in the folders of `PATH`, sorted.
pub fn programs() -> Vec<String> {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    let mut names = BTreeSet::new();
    for file in
        std::env::split_paths(&folders).filter_map(|folder| folder.read_dir().ok()).flatten().flatten()
    {
        let Ok(name) = file.file_name().into_string() else { continue };
        let is_program = || {
            file.path().metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
        };
        if !names.contains(&name) && is_program() {
            names.insert(name);
        }
    }
    names.into_iter().collect()
}

/// What a line means that was typed.
#[derive(Debug, PartialEq)]
pub enum Line {
    /// A program and its words.
    Program(Vec<String>),
    /// A folder, a file or an address, for the program that opens it.
    Open(String),
    /// There is no program with this name.
    Missing(String),
    Nothing,
}

/// Looks for the program, which can take long where a folder is on another computer.
pub fn read(line: &str) -> Line {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut words = words(line, &home);
    let Some(first) = words.first().cloned() else { return Line::Nothing };
    let is_address = first.split_once("://").is_some_and(|(kind, rest)| {
        !rest.is_empty() && !kind.is_empty() && kind.bytes().all(|byte| byte.is_ascii_alphanumeric())
    });
    if words.len() == 1 && is_address {
        return Line::Open(words.remove(0));
    }
    // Somebody who types a path means it from the home folder, where programs start.
    let path = Path::new(&home).join(&first);
    if is_there(&first) {
        return Line::Program(words);
    }
    if first.contains('/') && is_there(&path.to_string_lossy()) {
        words[0] = path.to_string_lossy().into_owned();
        return Line::Program(words);
    }
    // A name with spaces needs no signs around it here.
    let whole = Path::new(&home).join(unfold(line.trim(), &home));
    match [whole, path].into_iter().find(|path| path.exists()) {
        Some(path) => Line::Open(path.to_string_lossy().into_owned()),
        None => Line::Missing(first),
    }
}

/// `~/a` as a path.
fn unfold(word: &str, home: &str) -> String {
    match word.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => word.to_string(),
    }
}

/// A word of a line, as people know them from a terminal: quotes and `\` hold them together.
#[derive(Default)]
struct Part {
    /// Where it starts in the line.
    start: usize,
    text: String,
    /// Whether there is something, even if it is only `""`.
    is_there: bool,
    /// Whether it starts with a quote: `"~"` is a name, and `~/"a b"` is still in the home folder.
    is_quoted: bool,
}

/// The last one is that where the line ends, also if nothing stands there yet.
fn parts(line: &str) -> Vec<Part> {
    let (mut parts, mut part, mut quote) = (Vec::new(), Part::default(), None);
    let mut letters = line.char_indices();
    while let Some((at, letter)) = letters.next() {
        match (letter, quote) {
            (space, None) if space.is_whitespace() => {
                let next = Part { start: at + space.len_utf8(), ..Part::default() };
                parts.push(std::mem::replace(&mut part, next));
                continue;
            }
            ('\'' | '"', None) => {
                part.is_quoted |= !part.is_there;
                quote = Some(letter);
            }
            (sign, Some(open)) if sign == open => quote = None,
            ('\\', None | Some('"')) => part.text.extend(letters.next().map(|(_, letter)| letter)),
            _ => part.text.push(letter),
        }
        part.is_there = true;
    }
    parts.push(part);
    parts
}

/// The words of a line, in which `~` is the home folder. Nothing else has a meaning, because no shell reads it.
fn words(line: &str, home: &str) -> Vec<String> {
    let word = |part: Part| if part.is_quoted { part.text } else { unfold(&part.text, home) };
    parts(line).into_iter().filter(|part| part.is_there).map(word).collect()
}

/// A name as one word of a line.
fn escaped(name: &str) -> String {
    let is_sign = |letter: char| letter.is_whitespace() || matches!(letter, '\\' | '\'' | '"');
    name.chars().flat_map(|letter| is_sign(letter).then_some('\\').into_iter().chain([letter])).collect()
}

/// How a line can go on: from where its last word is replaced, and by what. A folder ends in `/`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    pub start: usize,
    pub words: Vec<String>,
}

/// Reads the folder that is typed, which can take long.
pub fn ways(line: &str, programs: &[String]) -> Ways {
    ways_from(line, programs, &std::env::var("HOME").unwrap_or_default())
}

fn ways_from(line: &str, programs: &[String], home: &str) -> Ways {
    let Part { start, text: typed, .. } = parts(line).pop().unwrap_or_default();
    if typed.is_empty() {
        return Ways { start, words: Vec::new() };
    }
    let is_first = line[..start].trim().is_empty();
    if is_first && !typed.contains('/') && !typed.starts_with('~') {
        let from = programs.partition_point(|name| *name < typed);
        let words = programs[from..].iter().take_while(|name| name.starts_with(&typed)).take(WAYS);
        return Ways { start, words: words.map(|name| escaped(name)).collect() };
    }
    // The part that stays as it was typed, and the name that goes on.
    let (before, name) = typed.rfind('/').map_or(("", typed.as_str()), |at| typed.split_at(at + 1));
    if before.is_empty() && name.starts_with('~') {
        return Ways { start, words: vec!["~/".to_string()] };
    }
    let folder = Path::new(home).join(unfold(before, home));
    let mut found: Vec<(bool, String)> = Vec::new();
    for file in folder.read_dir().into_iter().flatten().flatten() {
        let Ok(known) = file.file_name().into_string() else { continue };
        // What is hidden comes only when it is asked for.
        if !known.starts_with(name) || known.starts_with('.') && !name.starts_with('.') {
            continue;
        }
        let is_folder = file.path().is_dir();
        if is_first && !is_folder && !is_there(&file.path().to_string_lossy()) {
            continue;
        }
        found.push((!is_folder, format!("{before}{known}{}", if is_folder { "/" } else { "" })));
        if found.len() == WAYS {
            break;
        }
    }
    found.sort();
    Ways { start, words: found.into_iter().map(|(_, word)| escaped(&word)).collect() }
}

/// So much all of them have in common from their start, without a `\` that has lost its sign.
pub fn common(words: &[String]) -> &str {
    let Some((first, others)) = words.split_first() else { return "" };
    let same = |a: &str, b: &str| {
        a.char_indices()
            .zip(b.chars())
            .find(|((_, a), b)| a != b)
            .map_or(a.len().min(b.len()), |((at, _), _)| at)
    };
    let common = &first[..others.iter().map(|other| same(first, other)).min().unwrap_or(first.len())];
    let signs = common.len() - common.trim_end_matches('\\').len();
    &common[..common.len() - signs % 2]
}

/// What was run before, the newest first.
pub fn history() -> Vec<String> {
    let text = kept(FILE).unwrap_or_default();
    text.lines().filter(|line| !line.trim().is_empty()).take(MOST).map(str::to_string).collect()
}

pub fn remember(history: &mut Vec<String>, line: &str) {
    let line: String = line.trim().chars().filter(|letter| !letter.is_control()).collect();
    if line.is_empty() {
        return;
    }
    history.retain(|known| *known != line);
    history.insert(0, line);
    history.truncate(MOST);
}

/// Only the person may read it: a password can be among the words.
pub fn keep_history(history: &[String]) {
    if let Err(error) = keep_secret(FILE, &history.iter().map(|line| format!("{line}\n")).collect::<String>())
    {
        eprintln!("the {FILE} was not kept: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_words_and_no_shell() {
        let words = |line: &str| words(line, "/home/a");
        assert_eq!(words("  mpv  'my film.mkv' a\\ b "), ["mpv", "my film.mkv", "a b"]);
        assert_eq!(words("a \"x \\\" y\" ''"), ["a", "x \" y", ""]);
        assert_eq!(words("ls ~/b ~ ~c '~'"), ["ls", "/home/a/b", "/home/a", "~c", "~"]);
        assert_eq!(words("a; rm $(b) | c > d"), ["a;", "rm", "$(b)", "|", "c", ">", "d"]);
        assert_eq!(words("a 'open"), ["a", "open"]);
        assert!(words(" \t ").is_empty());
    }

    #[test]
    fn a_line_is_a_program_or_something_to_open() {
        let list = |words: &[&str]| Line::Program(words.iter().map(|word| word.to_string()).collect());
        assert_eq!(read("sh -c 'exit 3'"), list(&["sh", "-c", "exit 3"]));
        assert_eq!(read("/bin/sh"), list(&["/bin/sh"]));
        assert_eq!(read("/usr/share"), Line::Open("/usr/share".to_string()));
        assert_eq!(read("https://undora.org"), Line::Open("https://undora.org".to_string()));
        assert_eq!(read("no-such-program --help"), Line::Missing("no-such-program".to_string()));
        assert_eq!(read("  "), Line::Nothing);
    }

    #[test]
    fn a_word_can_go_on() {
        let home = std::env::temp_dir().join(format!("undora-ways-{}", std::process::id()));
        std::fs::create_dir_all(home.join("My Music/new")).unwrap();
        for file in ["My Music/a.mp3", "My Music/b.mp3", ".hidden", "Mails"] {
            std::fs::write(home.join(file), "").unwrap();
        }
        let programs = ["mpv", "mv", "mvn", "nano"].map(str::to_string);
        let ways = |line: &str| ways_from(line, &programs, home.to_str().unwrap());
        let is = |line: &str, start: usize, words: &[&str]| {
            let words = words.iter().map(|word| word.to_string()).collect();
            assert_eq!(ways(line), Ways { start, words }, "{line}");
        };
        is("mv", 0, &["mv", "mvn"]);
        is("mv M", 3, &["My\\ Music/", "Mails"]);
        is("mv My\\ M", 3, &["My\\ Music/"]);
        is("mv ~/My\\ Music/", 3, &["~/My\\ Music/new/", "~/My\\ Music/a.mp3", "~/My\\ Music/b.mp3"]);
        is("mv .", 3, &[".hidden"]);
        is("mv ~", 3, &["~/"]);
        // A file that is no program cannot come first.
        is("~/M", 0, &["~/My\\ Music/"]);
        is("mv ", 3, &[]);
        is("", 0, &[]);
        is("mv /no/such/folder/", 3, &[]);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn many_ways_have_something_in_common() {
        let common = |words: &[&str]| {
            super::common(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>()).to_string()
        };
        assert_eq!(common(&["firefox", "firefly", "fire"]), "fire");
        assert_eq!(common(&["ภาพ", "ภาษา"]), "ภา");
        assert_eq!([common(&["a\\ b", "a\\'c"]), common(&["a\\\\b", "a\\\\c"])], ["a", "a\\\\"]);
        assert_eq!([common(&["one"]), common(&[]), common(&["a", "b"])], ["one", "", ""]);
    }

    #[test]
    fn the_same_line_is_remembered_once() {
        let mut history = vec!["a".to_string(), "b".to_string()];
        remember(&mut history, " b\n");
        remember(&mut history, "  ");
        assert_eq!(history, ["b", "a"]);
        (0..200).for_each(|index| remember(&mut history, &index.to_string()));
        assert_eq!((history.len(), history[0].as_str()), (MOST, "199"));
    }

    #[test]
    fn a_name_with_signs_stays_one_word() {
        let home = std::env::temp_dir().join(format!("undora-signs-{}", std::process::id()));
        std::fs::create_dir_all(home.join("a'b")).unwrap();
        for file in ["it's.mp3", "back\\slash", "say \"hi\"", "a'b/c d"] {
            std::fs::write(home.join(file), "").unwrap();
        }
        let own = home.to_str().unwrap();
        // What comes out has to mean the file that was found, and nothing else.
        for (line, start, file) in [
            ("mpv it", 4, "it's.mp3"),
            ("mpv it\\'s", 4, "it's.mp3"),
            ("mpv 'back", 4, "back\\slash"),
            ("mpv x\\\\ say", 8, "say \"hi\""),
            ("mpv \"say \\\"h", 4, "say \"hi\""),
            ("mpv a\\'b/c\\ ", 4, "a'b/c d"),
        ] {
            let found = ways_from(line, &[], own);
            assert_eq!((found.start, found.words.len()), (start, 1), "{line}: {found:?}");
            let whole = format!("{}{}", &line[..start], found.words[0]);
            assert_eq!(words(&whole, own).last().map(String::as_str), Some(file), "{line}: {whole}");
        }
        std::fs::remove_dir_all(&home).unwrap();
    }
}
