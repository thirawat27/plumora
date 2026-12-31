//! Looking for a word on all pages.

use plumora_look::words::Words;

use crate::pages::PAGES;

/// Nobody reads more.
const MOST: usize = 12;

/// The pages and the rows that have all of the words, in English or in the language of the person. Each is the number of
/// a page, and the row on it.
pub fn find(wanted: &str, words: &Words) -> Vec<(usize, Option<&'static str>)> {
    let wanted = wanted.to_lowercase();
    let wanted: Vec<&str> = wanted.split_whitespace().collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let has = |text: &str| {
        let (own, english) = (words.say(text).to_lowercase(), text.to_lowercase());
        wanted.iter().all(|word| own.contains(word) || english.contains(word))
    };
    let pages = PAGES.iter().enumerate().filter(|(_, page)| has(page.title)).map(|(number, _)| (number, None));
    let rows =
        PAGES.iter().enumerate().flat_map(|(number, page)| page.finds.iter().map(move |row| (number, Some(*row))));
    pages.chain(rows.filter(|(_, row)| row.is_some_and(has))).take(MOST).collect()
}

#[cfg(test)]
mod tests {
    use plumora_look::words::{Language, Words};

    use super::find;
    use crate::pages::called;

    #[test]
    fn pages_and_rows_are_found_in_both_languages() {
        let words = Words::of(Language::from_locale("th_TH.UTF-8"));
        let bar = called("bar").unwrap();
        assert_eq!(find("BAR", &words)[0], (bar, None));
        assert!(find("seconds", &words).contains(&(called("time").unwrap(), Some("Seconds"))));
        assert_eq!(find("วินาที", &words), find("seconds", &words));
        assert!(find("seconds nothing", &words).is_empty());
        assert!(find("  ", &words).is_empty());
    }
}
