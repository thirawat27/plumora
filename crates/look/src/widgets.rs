//! What the widgets of Alovira say by themselves, in the language of the desktop.

use std::cell::RefCell;

use alovira::Words as Said;
use plumora_words::{Language, Words, to_say};

thread_local! {
    /// The theme wants words that stay, so each language that was used stays. There are seldom two.
    static KNOWN: RefCell<Vec<(Language, &'static Said)>> = const { RefCell::new(Vec::new()) };
}

pub fn said(words: &Words) -> &'static Said {
    KNOWN.with_borrow_mut(|known| {
        if let Some((_, said)) = known.iter().find(|(language, _)| language == words.language()) {
            return *said;
        }
        let said: &'static Said = Box::leak(Box::new(in_language(words)));
        known.push((words.language().clone(), said));
        said
    })
}

/// Only what the desktop shows of them. All else stays English.
fn in_language(words: &Words) -> Said {
    let say = |english| -> &'static str { String::from(words.say(english)).leak() };
    let mut said = Said::ENGLISH;
    said.search = say(to_say("Search"));
    said.nothing_found = say(to_say("Nothing found"));
    said.nothing_here = say(to_say("Nothing here"));
    said.close = say(to_say("Close"));
    said.clear_text = say(to_say("Clear text"));
    said.remove = say(to_say("Remove"));
    said.decrease = say(to_say("Decrease"));
    said.increase = say(to_say("Increase"));
    said.progress = say(to_say("Progress"));
    said.copy = say(to_say("Copy"));
    said.copied = say(to_say("Copied"));
    said.cut = say(to_say("Cut"));
    said.paste = say(to_say("Paste"));
    said.select_all = say(to_say("Select all"));
    said
}

#[cfg(test)]
mod tests {
    use plumora_words::{Language, Words};

    use super::said;

    #[test]
    fn widgets_speak_the_language_of_the_desktop() {
        let of = |locale| Words::of(Language::from_locale(locale));
        let (thai, arabic, english) = (of("th_TH.UTF-8"), of("ar_EG.UTF-8"), of("C"));
        assert_eq!((said(&thai).search, said(&thai).paste), ("ค้นหา", "วาง"));
        assert_ne!(said(&arabic).select_all, "Select all");
        assert_eq!(said(&english).select_all, "Select all");
        assert!(std::ptr::eq(said(&thai), said(&thai)));
    }
}
