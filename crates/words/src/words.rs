//! The texts of one language.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::language::Language;
use crate::po;

/// These are always there. All others are files, or every program would bring all languages along.
const BUILT_IN: [(&str, &str); 2] =
    [("ar", include_str!("../../../assets/words/ar.po")), ("th", include_str!("../../../assets/words/th.po"))];

/// Files such as `th.po` in these folders come before what is built in, and the first folder before the second. Before
/// them comes the one that belongs to the program, wherever it was put.
const FOLDERS: [&str; 2] = ["/usr/local/share/plumora/words", "/usr/share/plumora/words"];

pub struct Words {
    language: Language,
    /// By the English text, with its context in front of it if it has one.
    own: HashMap<String, String>,
}

/// Marks a text that is said elsewhere, so that the check for missing translations finds it.
pub const fn to_say(english: &'static str) -> &'static str {
    english
}

impl Words {
    /// Reads the files of the language. One that is broken counts as far as it can be read.
    pub fn of(language: Language) -> Self {
        let own = plumora_base::prefix().join("share/plumora/words");
        let mut folders = FOLDERS.map(Path::new).to_vec();
        if !folders.contains(&own.as_path()) {
            folders.insert(0, &own);
        }
        Self::with(language, &folders)
    }

    pub(crate) fn with(language: Language, folders: &[&Path]) -> Self {
        let names = language.files();
        let mut own = HashMap::new();
        let mut add = |file: &str| {
            for text in po::read(file) {
                let known = if text.context.is_empty() { text.english } else { key(&text.context, &text.english) };
                own.entry(known).or_insert(text.own);
            }
        };
        for path in folders.iter().flat_map(|folder| names.iter().map(|name| folder.join(format!("{name}.po")))) {
            // Anything else, such as a pipe, could keep the program waiting.
            if path.is_file()
                && let Ok(file) = fs::read(&path)
            {
                add(&String::from_utf8_lossy(&file));
            }
        }
        for name in &names {
            BUILT_IN.iter().filter(|(built_in, _)| built_in == name).for_each(|(_, file)| add(file));
        }
        Self { language, own }
    }

    pub fn language(&self) -> &Language {
        &self.language
    }

    /// Whether screens are laid out from the right. Without translations they are in English.
    pub fn is_from_right(&self) -> bool {
        self.language.is_from_right() && !self.own.is_empty()
    }

    /// The text in this language, or as it is.
    pub fn say<'a>(&'a self, english: &'a str) -> &'a str {
        self.own.get(english).map_or(english, String::as_str)
    }

    /// A text with values: `fill("Until {time}.", &[("time", "9:00")])`. They have names, because another language may
    /// need another order. A name without a value stays as it is. Between texts from the right a value keeps its own
    /// direction, or a size would be torn apart: its number on one side and `GB` on the other.
    pub fn fill(&self, english: &str, values: &[(&str, &str)]) -> String {
        let (mut text, mut rest) = (String::new(), self.say(english));
        let marks =
            |value| if self.is_from_right() && is_from_left(value) { ["\u{2068}", "\u{2069}"] } else { [""; 2] };
        while let Some((before, name, after)) = po::next_place(rest) {
            text += before;
            match values.iter().find(|(known, _)| *known == name) {
                Some((_, value)) => {
                    let [begin, end] = marks(value);
                    text.extend([begin, value, end]);
                }
                None => text += &rest[before.len()..rest.len() - after.len()],
            }
            rest = after;
        }
        text + rest
    }

    /// For a text that is the same as another one only in English.
    pub(crate) fn say_as<'a>(&'a self, context: &str, english: &'a str) -> &'a str {
        self.own.get(&key(context, english)).map_or(english, String::as_str)
    }
}

/// Whether there is a letter in it that is written from the left. Numbers alone find their place by themselves.
fn is_from_left(value: &str) -> bool {
    let from_right = |sign| matches!(sign, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}');
    value.chars().any(|sign| sign.is_alphabetic() && !from_right(sign))
}

/// The same sign stands between them in the files of gettext.
fn key(context: &str, english: &str) -> String {
    format!("{context}\u{4}{english}")
}
