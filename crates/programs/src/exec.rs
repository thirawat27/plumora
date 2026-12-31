//! The line that starts a program, after the rules of `Exec`.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// What a program is to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    /// Such as `https://example.org` or `file:///tmp/a`.
    Address(String),
}

/// What a line can ask for.
pub struct About<'a> {
    pub name: &'a str,
    pub icon: &'a str,
    pub file: &'a Path,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Wrong {
    /// The line makes no sense.
    Broken,
    /// The program opens nothing.
    OpensNothing,
    /// It opens only files of this computer, and this is none.
    NoFile(String),
}

#[derive(Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    Code(char),
}

#[derive(Debug, Default)]
struct Word {
    pieces: Vec<Piece>,
    /// Then it stays when nothing is in it.
    is_quoted: bool,
}

/// A line in its words.
#[derive(Debug)]
pub struct Line(Vec<Word>);

const FILES: [char; 4] = ['f', 'F', 'u', 'U'];

impl Line {
    /// `text` is the value without the signs that all values have.
    ///
    /// Only `"` holds words together after the specification, but many files are written as for a shell, and a file
    /// that keeps to the specification means the same in both.
    pub fn read(text: &str) -> Result<Self, Wrong> {
        let (mut words, mut word, mut quote) = (Vec::new(), None::<Word>, None);
        let mut signs = text.chars().peekable();
        while let Some(sign) = signs.next() {
            match (quote, sign) {
                (None, ' ' | '\t' | '\n' | '\r') => words.extend(word.take()),
                (None, '"' | '\'') => {
                    quote = Some(sign);
                    word.get_or_insert_default().is_quoted = true;
                }
                (Some(end), _) if sign == end => quote = None,
                (None, '\\') => word.get_or_insert_default().push(signs.next().ok_or(Wrong::Broken)?),
                (Some('"'), '\\') => {
                    let next = signs.next_if(|it| matches!(it, '"' | '`' | '$' | '\\'));
                    word.get_or_insert_default().push(next.unwrap_or('\\'));
                }
                (_, '%') => {
                    let word = word.get_or_insert_default();
                    match signs.next() {
                        Some('%') | None => word.push('%'),
                        Some(code) if FILES.contains(&code) || matches!(code, 'i' | 'c' | 'k') => {
                            word.pieces.push(Piece::Code(code));
                        }
                        // These meant something once.
                        Some('d' | 'D' | 'n' | 'N' | 'v' | 'm') => {}
                        Some(other) => {
                            word.push('%');
                            word.push(other);
                        }
                    }
                }
                _ => word.get_or_insert_default().push(sign),
            }
        }
        words.extend(word);
        if quote.is_some() || words.is_empty() { Err(Wrong::Broken) } else { Ok(Self(words)) }
    }

    /// Whether the program opens files or addresses.
    pub fn opens(&self) -> bool {
        self.0.iter().any(|word| word.pieces.iter().any(|it| matches!(it, Piece::Code(code) if word.opens(*code))))
    }

    /// The words to start, more than once if the program takes only one of the targets.
    pub fn commands(&self, targets: &[Target], about: &About) -> Result<Vec<Vec<OsString>>, Wrong> {
        if !targets.is_empty() && !self.opens() {
            return Err(Wrong::OpensNothing);
        }
        if targets.is_empty() || self.0.iter().any(|it| matches!(it.pieces[..], [Piece::Code('F' | 'U')])) {
            return Ok(vec![self.fill(targets, about)?]);
        }
        targets.chunks(1).map(|target| self.fill(target, about)).collect()
    }

    fn fill(&self, targets: &[Target], about: &About) -> Result<Vec<OsString>, Wrong> {
        let mut words = Vec::new();
        for word in &self.0 {
            match word.pieces[..] {
                [Piece::Code(code @ ('F' | 'U'))] => {
                    for target in targets {
                        words.push(target.word(code)?);
                    }
                }
                [Piece::Code('i')] if !about.icon.is_empty() => words.extend(["--icon".into(), about.icon.into()]),
                _ => {
                    let filled = word.fill(targets.first(), about)?;
                    let is_code = matches!(word.pieces[..], [Piece::Code(_)]);
                    if !filled.is_empty() || word.is_quoted && !is_code {
                        words.push(filled);
                    }
                }
            }
        }
        if words.first().is_none_or(|it| it.is_empty()) { Err(Wrong::Broken) } else { Ok(words) }
    }
}

impl Word {
    fn push(&mut self, sign: char) {
        match self.pieces.last_mut() {
            Some(Piece::Text(text)) => text.push(sign),
            _ => self.pieces.push(Piece::Text(sign.into())),
        }
    }

    /// Several words in quotes are for another program that reads them again, as in `sh -c "cat %f"`. The name of a
    /// file could be a command there, so it gets none.
    fn opens(&self, code: char) -> bool {
        let is_line =
            self.pieces.iter().any(|it| matches!(it, Piece::Text(text) if text.contains(char::is_whitespace)));
        FILES.contains(&code) && !is_line
    }

    fn fill(&self, target: Option<&Target>, about: &About) -> Result<OsString, Wrong> {
        let mut filled = OsString::new();
        for piece in &self.pieces {
            match (piece, target) {
                (Piece::Text(text), _) => filled.push(text),
                (Piece::Code('c'), _) => filled.push(about.name),
                (Piece::Code('k'), _) => filled.push(about.file),
                (Piece::Code(code), Some(target)) if self.opens(*code) => filled.push(target.word(*code)?),
                _ => {}
            }
        }
        Ok(filled)
    }
}

impl Target {
    fn word(&self, code: char) -> Result<OsString, Wrong> {
        match self {
            // Its name could look like an option, and the program starts in another folder.
            Self::File(path) => Ok(std::path::absolute(path).map_err(|_| Wrong::NoFile(String::new()))?.into()),
            Self::Address(address) if !is_address(address) => Err(Wrong::NoFile(address.clone())),
            Self::Address(address) if matches!(code, 'u' | 'U') => Ok(address.into()),
            Self::Address(address) => file_of(address).ok_or_else(|| Wrong::NoFile(address.clone())),
        }
    }
}

/// Whether it begins like `https:`. Anything else could be an option.
fn is_address(text: &str) -> bool {
    text.split_once(':').is_some_and(|(kind, _)| {
        kind.starts_with(|it: char| it.is_ascii_alphabetic())
            && kind.chars().all(|it| it.is_ascii_alphanumeric() || "+-.".contains(it))
    })
}

/// The file of `file:///tmp/a%20b`, if it is on this computer.
fn file_of(address: &str) -> Option<OsString> {
    let rest = address.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    let mut bytes = Vec::with_capacity(path.len());
    let mut left = path.as_bytes();
    while let [first, rest @ ..] = left {
        let sign = rest.get(..2).filter(|_| *first == b'%').and_then(|it| str::from_utf8(it).ok());
        match sign.and_then(|it| u8::from_str_radix(it, 16).ok()) {
            Some(sign) => {
                bytes.push(sign);
                left = &rest[2..];
            }
            None => {
                bytes.push(*first);
                left = rest;
            }
        }
    }
    (bytes.starts_with(b"/") && !bytes.contains(&0)).then(|| OsString::from_vec(bytes))
}

/// Which of the words is the program itself. `env A=b program` only gives it a variable.
pub fn program_in(words: &[OsString]) -> Option<&str> {
    let name = |word: &OsString| Path::new(word).file_name().and_then(OsStr::to_str).map(str::to_string);
    if name(words.first()?).as_deref() != Some("env") {
        return words.first()?.to_str();
    }
    let program = words.iter().skip(1).filter_map(|it| it.to_str()).find(|it| !it.contains('='))?;
    // Options can have values, and then nobody knows.
    (!program.starts_with('-')).then_some(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(line: &str, targets: &[Target]) -> Result<Vec<Vec<String>>, Wrong> {
        let about = About { name: "A Name", icon: "logo", file: Path::new("/x/a.desktop") };
        let commands = Line::read(&crate::entry::plain(line))?.commands(targets, &about)?;
        Ok(commands.into_iter().map(|it| it.into_iter().map(|it| it.into_string().unwrap()).collect()).collect())
    }

    fn words(line: &str) -> Vec<String> {
        all(line, &[]).unwrap().remove(0)
    }

    fn file(path: &str) -> Target {
        Target::File(path.into())
    }

    fn address(text: &str) -> Target {
        Target::Address(text.into())
    }

    #[test]
    fn quotes_hold_words_together() {
        assert_eq!(words("foot --title \"a b\"  %U"), ["foot", "--title", "a b"]);
        assert_eq!(words(r#"sh -c "echo \\"x\\" \\$A 100%%""#), ["sh", "-c", "echo \"x\" $A 100%"]);
        assert_eq!(words("a \"\" b''c 'd \"e'"), ["a", "", "bc", "d \"e"]);
        // As Wine writes it.
        assert_eq!(words(r"wine C:\\\\Start\\ Menu\\\\a.lnk"), ["wine", r"C:\Start Menu\a.lnk"]);
        assert_eq!(words("date +%Y 5%"), ["date", "+%Y", "5%"]);
    }

    #[test]
    fn lines_without_sense_are_wrong() {
        for line in ["", "  ", "%f", "a \"b", "a 'b", "\"\" a", "a \\"] {
            assert_eq!(all(line, &[]), Err(Wrong::Broken), "{line}");
        }
    }

    #[test]
    fn codes_are_filled() {
        assert_eq!(words("a %i --name=%c %k %d %m"), ["a", "--icon", "logo", "--name=A Name", "/x/a.desktop"]);
        let two = [file("/a b"), address("file:///c%20d%zz")];
        assert_eq!(all("a %F -", &two).unwrap(), [["a", "/a b", "/c d%zz", "-"]]);
        assert_eq!(all("a %U", &two).unwrap(), [["a", "/a b", "file:///c%20d%zz"]]);
        assert_eq!(all("a \"%f\"", &two).unwrap(), [["a", "/a b"], ["a", "/c d%zz"]]);
        assert_eq!(all("a --open=%u", &two[..1]).unwrap(), [["a", "--open=/a b"]]);
        assert_eq!(words("a --open=%u @@u %U @@"), ["a", "--open=", "@@u", "@@"]);
    }

    #[test]
    fn what_cannot_be_opened_is_said() {
        assert_eq!(all("a", &[file("/b")]), Err(Wrong::OpensNothing));
        for wrong in ["https://example.org", "file://other/a", "file:///a%00", "--option", "a b:c"] {
            assert_eq!(all("a %f", &[address(wrong)]), Err(Wrong::NoFile(wrong.into())));
        }
        assert_eq!(all("a %u", &[address("--help")]), Err(Wrong::NoFile("--help".into())));
        assert_eq!(all("a %u", &[address("mailto:a@b")]).unwrap(), [["a", "mailto:a@b"]]);
        assert!(all("a %f", &[file("-rf")]).unwrap()[0][1].ends_with("/-rf"));
    }

    #[test]
    fn the_name_of_a_file_is_never_a_command() {
        let line = "sh -c \"cat %f\"";
        assert!(!Line::read(line).unwrap().opens());
        assert_eq!(all(line, &[file("/$(reboot)")]), Err(Wrong::OpensNothing));
        // This way it is safe.
        assert_eq!(
            all("sh -c 'cat \"$1\"' _ %f", &[file("/$(x)")]).unwrap(),
            [["sh", "-c", "cat \"$1\"", "_", "/$(x)"]]
        );
    }

    #[test]
    fn the_program_is_found_behind_its_variables() {
        let program = |line: &str| {
            let words: Vec<OsString> = line.split(' ').map(OsString::from).collect();
            program_in(&words).map(str::to_string)
        };
        assert_eq!(program("/usr/bin/a b").as_deref(), Some("/usr/bin/a"));
        assert_eq!(program("/usr/bin/env A=b C= d e").as_deref(), Some("d"));
        assert_eq!([program("env"), program("env -u A b")], [None, None]);
    }
}
