//! A sentence that says what is to be done, such as `meeting tomorrow at 10` or `dark mode on`. What was typed is done at once, so the line
//! says all of it before.

use jiff::civil::DateTime;
use plumora_look::link::{Act, CalendarAct, Draft};
use plumora_look::words::{self, Hours, Words};
use plumora_look::{Desktop, Picture, hours, picture};
use plumora_search::{Plan, order, plan};

use crate::entries::{Entry, Sign, What};
use crate::known::Known;
use crate::switches;
use crate::timers::day_of;

const EVENT: Picture = picture!("icons", "calendar");

pub fn of(text: &str, known: &Known, desktop: &Desktop) -> Vec<Entry> {
    let (words, now) = (&desktop.words, words::now().datetime());
    if let Some(order) = order(text) {
        return vec![switches::entry(order, known, &desktop.settings, words)];
    }
    plan(text, now).map(|plan| event(plan, now, hours(&desktop.settings, words), words)).into_iter().collect()
}

/// `New event: Tea`, and when that is.
fn event(plan: Plan, now: DateTime, hours: Hours, words: &Words) -> Entry {
    let draft = Draft::at(plan.title, plan.from);
    let title = words.fill("New event: {title}", &[("title", &draft.title)]);
    let day = day_of(draft.from.date(), now.date(), words);
    let time = words.span(draft.from, draft.until, false, hours);
    let about = words.fill("{day}, {time}", &[("day", &day), ("time", &time)]);
    Entry {
        what: What::Act(Box::new(Act::Calendar(CalendarAct::Add(draft)))),
        sign: Sign::Picture(EVENT),
        title,
        about,
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::{DateTime, date};
    use plumora_look::link::{Act, CalendarAct};
    use plumora_look::words::{Hours, Language, Words};
    use plumora_search::plan;

    use super::event;
    use crate::entries::What;

    const NOW: DateTime = date(2027, 1, 1).at(8, 0, 0, 0);

    #[test]
    fn an_event_says_all_that_will_be_made() {
        let words = Words::of(Language::from_locale("C"));
        let entry = event(plan("lunch friday 12:30", NOW).unwrap(), NOW, Hours::Twelve, &words);
        assert_eq!(entry.title, "New event: lunch");
        assert_eq!(entry.about, "Today · Fri 1 Jan 2027, 12:30 PM – 1:30 PM");
        let What::Act(act) = entry.what else { panic!() };
        let Act::Calendar(CalendarAct::Add(draft)) = *act else { panic!() };
        let whole = (draft.title.as_str(), draft.from, draft.until, draft.reminder);
        assert_eq!(whole, ("lunch", NOW.date().at(12, 30, 0, 0), NOW.date().at(13, 30, 0, 0), Some(10)));
    }
}
