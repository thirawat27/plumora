//! What the notices about the events of the calendar say.

use std::sync::{Arc, Mutex, PoisonError};

use plumora_link::Happening;
use plumora_notices::{Notices, Own};
use plumora_settings::{HOURS, Hours as Chosen, Settings};
use plumora_words::{Hours, Language, Words};

/// More lines are not read.
const LINES: usize = 8;

/// The words and the hours of whoever has logged in.
pub struct Says {
    pub words: Words,
    hours: Mutex<Hours>,
}

impl Says {
    pub fn new() -> Self {
        let words = Words::of(Language::of_session());
        let hours = Mutex::new(words.language().hours());
        Self { words, hours }
    }

    pub fn follow(&self, settings: &Settings) {
        let hours = match settings.get(&HOURS) {
            Chosen::Usual => self.words.language().hours(),
            Chosen::Twelve => Hours::Twelve,
            Chosen::TwentyFour => Hours::TwentyFour,
        };
        *self.hours.lock().unwrap_or_else(PoisonError::into_inner) = hours;
    }

    pub fn hours(&self) -> Hours {
        *self.hours.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn when(&self, event: &Happening) -> String {
        let (is, words) = (&event.is, &self.words);
        let day = words.near(is.from.date(), plumora_words::now().date());
        let time = words.span(is.from, is.until, is.is_whole, self.hours());
        words.fill("{day}, {time}", &[("day", &day), ("time", &time)])
    }
}

/// One notice for each event that comes, and one for all that are over.
pub fn remind(notices: &Notices, says: &Arc<Says>, fresh: &[Happening], missed: &[Happening]) {
    let show = |tag: String, title: String, text: String| {
        notices.ring(Own { tag, title, text, icon: "calendar".into(), ..Own::default() });
    };
    for event in fresh {
        let place = if event.place.is_empty() { String::new() } else { format!("\n{}", event.place) };
        // The same event has only one, also when it reminds twice.
        let tag = format!("event {}/{}/{}", event.event.calendar, event.event.file, event.event.uid);
        show(tag, event.is.title.clone(), says.when(event) + &place);
    }
    if !missed.is_empty() {
        let line = |event: &Happening| format!("{}: {}", event.is.title, says.when(event));
        let mut lines: Vec<String> = missed.iter().rev().take(LINES).map(line).collect();
        if missed.len() > LINES {
            let more = (missed.len() - LINES).to_string();
            lines.push(says.words.fill("And {number} more", &[("number", &more)]));
        }
        let title = says.words.say("While you were away").to_string();
        show("missed events".into(), title, lines.join("\n"));
    }
}
