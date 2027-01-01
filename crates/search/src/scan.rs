//! Goes through a text sign by sign, as Thai has no spaces between its words.

use std::ops::Range;

use crate::fold::digit;

/// Longer ones before those that are a part of them.
const NUMBERS: [(&str, i8); 14] = [
    ("สิบเอ็ด", 11),
    ("สิบสอง", 12),
    ("สิบ", 10),
    ("หนึ่ง", 1),
    ("สอง", 2),
    ("สาม", 3),
    ("สี่", 4),
    ("ห้า", 5),
    ("หก", 6),
    ("เจ็ด", 7),
    ("แปด", 8),
    ("เก้า", 9),
    ("นึง", 1),
    ("เอ็ด", 1),
];

/// The signs in small letters and with the usual digits, each one at the place that it has in the text.
pub(crate) fn plain(text: &str) -> Vec<char> {
    let small = |sign: char| sign.to_lowercase().next().unwrap_or(sign);
    text.chars().map(|sign| digit(sign).unwrap_or_else(|| small(sign))).collect()
}

/// A place in a text. Whatever fits moves it on, and nothing else does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scan<'a> {
    signs: &'a [char],
    pub at: usize,
}

impl<'a> Scan<'a> {
    pub fn new(signs: &'a [char], at: usize) -> Self {
        Self { signs, at }
    }

    pub fn next(&self) -> Option<char> {
        self.signs.get(self.at).copied()
    }

    pub fn before(&self) -> Option<char> {
        self.signs.get(self.at.checked_sub(1)?).copied()
    }

    pub fn is_end(&self) -> bool {
        self.signs[self.at..].iter().all(|sign| sign.is_whitespace())
    }

    /// Whether no word and no number goes on here. Thai words may touch what is not Thai.
    pub fn is_edge(&self) -> bool {
        let (Some(before), Some(next)) = (self.before(), self.next()) else { return true };
        !(before.is_alphanumeric() && next.is_alphanumeric() && is_thai(before) == is_thai(next))
    }

    /// The same where only a space or a sign may come, also in Thai.
    pub fn is_apart(&self) -> bool {
        let of_word = |sign: char| sign.is_alphanumeric() || is_thai(sign);
        !(self.before().is_some_and(of_word) && self.next().is_some_and(of_word))
    }

    pub fn spaces(&mut self) {
        while self.next().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// These signs, whatever comes after them.
    pub fn take(&mut self, wanted: &str) -> bool {
        let mut at = self.at;
        for sign in wanted.chars() {
            if self.signs.get(at) != Some(&sign) {
                return false;
            }
            at += 1;
        }
        self.at = at;
        true
    }

    /// The same behind spaces, if there are any.
    pub fn then(&mut self, wanted: &str) -> bool {
        self.attempt(|scan| {
            scan.spaces();
            scan.take(wanted).then_some(())
        })
        .is_some()
    }

    /// A whole word of a language with spaces between its words.
    pub fn word(&mut self, wanted: &str) -> bool {
        self.attempt(|scan| (scan.is_edge() && scan.take(wanted) && scan.is_edge()).then_some(())).is_some()
    }

    /// One of them, as a whole word.
    pub fn one_of<T: Copy>(&mut self, all: &[(&str, T)]) -> Option<T> {
        all.iter().find(|(word, _)| self.word(word)).map(|(_, is)| *is)
    }

    /// It stays where it is if nothing comes of it.
    pub fn attempt<T>(&mut self, go: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let mut scan = *self;
        let found = go(&mut scan)?;
        *self = scan;
        Some(found)
    }

    /// Up to so many digits, and how many there are. A longer number is another one.
    pub fn digits(&mut self, most: usize) -> Option<(i16, usize)> {
        if self.before().is_some_and(|sign| sign.is_ascii_digit()) {
            return None;
        }
        let count = self.signs[self.at..].iter().take_while(|sign| sign.is_ascii_digit()).count();
        if count == 0 || count > most {
            return None;
        }
        let number: String = self.signs[self.at..self.at + count].iter().collect();
        self.at += count;
        Some((number.parse().ok()?, count))
    }

    /// Up to two digits, or a word of Thai for it.
    pub fn number(&mut self) -> Option<i8> {
        if let Some((number, _)) = self.digits(2) {
            return i8::try_from(number).ok();
        }
        NUMBERS.iter().find(|(word, _)| self.take(word)).map(|(_, is)| *is)
    }
}

pub(crate) fn is_thai(sign: char) -> bool {
    matches!(sign, '\u{e01}'..='\u{e4f}')
}

/// The first place at which something fits, and what it is.
pub(crate) fn find<T>(signs: &[char], fits: impl Fn(&mut Scan) -> Option<T>) -> Option<(Range<usize>, T)> {
    (0..signs.len()).find_map(|from| {
        let mut scan = Scan::new(signs, from);
        let found = fits(&mut scan)?;
        Some((from..scan.at, found))
    })
}

#[cfg(test)]
mod tests {
    use super::{Scan, find, plain};

    #[test]
    fn a_word_ends_where_another_begins() {
        let word = |text: &str, at, word: &str| Scan::new(&plain(text), at).word(word);
        assert!(word("At ten", 0, "at") && word("คุยat", 3, "at") && word("at 10", 3, "10"));
        assert!(!word("atlas", 0, "at") && !word("cat", 1, "at") && !word("at10", 2, "10"));
    }

    #[test]
    fn numbers_have_digits_or_names() {
        let number = |text: &str| Scan::new(&plain(text), 0).number();
        assert_eq!((number("๑๒ x"), number("สิบเอ็ดโมง"), number("สองทุ่ม")), (Some(12), Some(11), Some(2)));
        assert_eq!((number("123"), number("x")), (None, None));
        let signs = plain("ab 12");
        assert_eq!(find(&signs, |scan| scan.digits(2)), Some((3..5, (12, 2))));
    }
}
