//! What somebody looks for, and how well something fits.

use crate::fold::fold;

/// More words than this only make it slow.
const MOST_WORDS: usize = 12;
/// A shorter word with a mistake could mean anything.
const LONG_ENOUGH: usize = 4;

/// How well a word fits.
const SAME: u32 = 100;
const BEGINS_ALL: u32 = 90;
const BEGINS_WORD: u32 = 80;
/// In the middle, where a language has no spaces to begin after.
const INSIDE: u32 = 70;
const FIRST_LETTERS: u32 = 55;
const INSIDE_WORD: u32 = 45;
const MISTAKE: u32 = 30;
/// More for one that is all that somebody has typed, or its beginning.
const ALL_SAME: u32 = 60;
const ALL_BEGINS: u32 = 30;

/// A text of something, and how much it says about it: 100 is its name.
#[derive(Clone, Copy, Debug)]
pub struct Field<'a> {
    pub text: &'a str,
    pub weight: u32,
}

impl<'a> Field<'a> {
    pub fn new(text: &'a str, weight: u32) -> Self {
        Self { text, weight }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    all: String,
    words: Vec<Vec<char>>,
}

impl Query {
    pub fn new(text: &str) -> Self {
        let folded = fold(text);
        let words: Vec<Vec<char>> = words(&folded).take(MOST_WORDS).map(|word| word.chars().collect()).collect();
        Self { all: words_joined(&folded), words }
    }

    /// Nothing that could be found, such as only spaces.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// How well something with these texts fits, or nothing if a word is in none of them.
    pub fn rank(&self, fields: &[Field]) -> Option<u32> {
        if self.words.is_empty() {
            return None;
        }
        let texts: Vec<(Text, u32)> =
            fields.iter().filter(|it| !it.text.is_empty()).map(|it| (Text::new(it.text), it.weight)).collect();
        let mut sum = 0;
        for word in &self.words {
            let best = texts.iter().map(|(text, weight)| text.fits(word) * weight).max();
            sum += best.filter(|best| *best > 0)?;
        }
        let more = texts.iter().map(|(text, weight)| {
            let more = match text.all.strip_prefix(self.all.as_str()) {
                Some("") => ALL_SAME,
                Some(_) => ALL_BEGINS,
                None => 0,
            };
            more * weight
        });
        Some(sum / self.words.len() as u32 + more.max().unwrap_or(0))
    }
}

fn words(folded: &str) -> impl Iterator<Item = &str> {
    folded.split(|sign: char| !sign.is_alphanumeric()).filter(|word| !word.is_empty())
}

fn words_joined(folded: &str) -> String {
    words(folded).collect::<Vec<_>>().join(" ")
}

struct Text {
    all: String,
    words: Vec<Vec<char>>,
}

impl Text {
    fn new(text: &str) -> Self {
        let folded = fold(text);
        Self { all: words_joined(&folded), words: words(&folded).map(|word| word.chars().collect()).collect() }
    }

    /// 0 is not at all.
    fn fits(&self, wanted: &[char]) -> u32 {
        let of_words = self.words.iter().enumerate().map(|(place, word)| of_word(word, wanted, place == 0)).max();
        let of_words = of_words.unwrap_or(0);
        if of_words < FIRST_LETTERS && self.has_first_letters(wanted) { FIRST_LETTERS } else { of_words }
    }

    /// `vsc` for `Visual Studio Code`.
    fn has_first_letters(&self, wanted: &[char]) -> bool {
        let first = self.words.iter().filter_map(|word| word.first());
        wanted.len() > 1 && self.words.len() >= wanted.len() && first.zip(wanted).all(|(own, wanted)| own == wanted)
    }
}

fn of_word(word: &[char], wanted: &[char], is_first: bool) -> u32 {
    if word == wanted {
        return SAME;
    }
    if word.starts_with(wanted) {
        return if is_first { BEGINS_ALL } else { BEGINS_WORD };
    }
    let has_no_spaces = wanted.iter().any(|letter| is_without_spaces(*letter));
    if wanted.len() > 1 && word.windows(wanted.len()).any(|part| part == wanted) {
        return if has_no_spaces { INSIDE } else { INSIDE_WORD };
    }
    if wanted.len() < LONG_ENOUGH {
        return 0;
    }
    let places = if has_no_spaces { word.len() } else { 1 };
    if (0..places).any(|begin| begins_almost(&word[begin..], wanted)) { MISTAKE } else { 0 }
}

/// Whether a text begins with the word when one letter is wrong, missing, too many, or two have changed places.
fn begins_almost(text: &[char], wanted: &[char]) -> bool {
    let same = text.iter().zip(wanted).take_while(|(own, wanted)| own == wanted).count();
    let (text, wanted) = (&text[same..], &wanted[same..]);
    let after = |text: &[char], wanted: &[char]| text.starts_with(wanted);
    match (text, wanted) {
        (_, []) | ([], [_]) => true,
        ([], _) => false,
        ([own, text_rest @ ..], [typed, wanted_rest @ ..]) => {
            let is_swapped = matches!((text_rest, wanted_rest), ([a, ..], [b, ..]) if a == typed && b == own)
                && after(&text_rest[1..], &wanted_rest[1..]);
            after(text_rest, wanted_rest) || after(text_rest, wanted) || after(text, wanted_rest) || is_swapped
        }
    }
}

/// Thai, Lao, Khmer, Burmese, Chinese and Japanese.
fn is_without_spaces(letter: char) -> bool {
    matches!(letter,
        '\u{e00}'..='\u{eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}'
        | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{3ffff}')
}

#[cfg(test)]
mod tests {
    use super::{Field, Query};

    fn rank(typed: &str, name: &str) -> Option<u32> {
        Query::new(typed).rank(&[Field::new(name, 100)])
    }

    /// The names in the order in which they are found.
    fn order<'a>(typed: &str, names: &[&'a str]) -> Vec<&'a str> {
        let mut found: Vec<_> = names.iter().filter_map(|name| Some((rank(typed, name)?, *name))).collect();
        found.sort_by_key(|(rank, _)| std::cmp::Reverse(*rank));
        found.into_iter().map(|(_, name)| name).collect()
    }

    #[test]
    fn the_name_itself_comes_first_and_a_mistake_last() {
        let names = ["Profiles", "Text Files", "Filse", "Files", "Files Manager"];
        assert_eq!(order("files", &names), ["Files", "Files Manager", "Text Files", "Profiles", "Filse"]);
    }

    #[test]
    fn words_come_in_any_order_and_all_have_to_be_there() {
        assert!(rank("code visual", "Visual Studio Code").is_some());
        assert!(rank("code paint", "Visual Studio Code").is_none());
        assert!(rank("visual code", "Visual Studio Code") < rank("visual studio", "Visual Studio Code"));
        assert!(rank("vsc", "Visual Studio Code").is_some() && rank("vcs", "Visual Studio Code").is_none());
    }

    #[test]
    fn one_mistake_is_forgiven_and_two_are_not() {
        for typed in ["firefpx", "firefx", "fierfox", "firrefox", "direfox", "fireofx", "frefo", "firefoxx", "irefox"] {
            assert!(rank(typed, "Firefox").is_some(), "{typed}");
        }
        for typed in ["fpx", "forfix", "firexof", "xfoxfire", "frfx"] {
            assert!(rank(typed, "Firefox").is_none(), "{typed}");
        }
    }

    #[test]
    fn thai_and_arabic_are_found() {
        for typed in ["เครื่อง", "คิดเลข", "คิดเลก", "เครืองคิด", "เลข เครื่อง"]
        {
            assert!(rank(typed, "เครื่องคิดเลข").is_some(), "{typed}");
        }
        assert!(rank("กล้อง", "เครื่องคิดเลข").is_none());
        for typed in ["الاعدادات", "اعدادات", "إعدادات النظام", "الاعدادت"] {
            assert!(rank(typed, "إعدادات النظام الإعدادات").is_some(), "{typed}");
        }
        assert!(rank("cafe", "Café").is_some() && rank("Café", "cafe").is_some());
    }

    #[test]
    fn a_name_counts_more_than_what_is_said_about_it() {
        let query = Query::new("music");
        let of = |name, about| query.rank(&[Field::new(name, 100), Field::new(about, 50)]);
        assert!(of("Music", "") > of("Player", "music sound"));
        assert!(of("Player", "music sound").is_some());
        // The words may be in different texts.
        let query = Query::new("player sound");
        assert!(query.rank(&[Field::new("Player", 100), Field::new("music sound", 50)]).is_some());
    }

    #[test]
    fn nothing_and_nonsense_find_nothing() {
        for typed in ["", "   ", "+-*/", "\u{301}", "🙂"] {
            assert!(Query::new(typed).is_empty(), "{typed}");
            assert_eq!(rank(typed, "Files"), None);
        }
        assert_eq!(rank("files", ""), None);
        assert_eq!(rank("files", "🙂"), None);
        assert_eq!(rank(&"long ".repeat(5000), "Files"), None);
    }
}
