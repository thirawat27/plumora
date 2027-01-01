//! Says in time that the battery will not last until the next event of the day is over.

use std::sync::{Arc, Mutex, PoisonError};

use jiff::civil::DateTime;
use jiff::{SignedDuration, ToSpan};
use plumora_link::{Battery, Flow, Happening, State};
use plumora_notices::{Notices, Own};
use plumora_settings::{BEFORE_EVENTS, Settings};

use crate::reminders::Says;

const TAG: &str = "battery before event";
/// So long the battery has to say the same before it is believed. Just after the plug is out, nobody knows.
const STEADY: SignedDuration = SignedDuration::from_mins(5);
/// What was said before this is forgotten. After such a silence the computer has slept, and it begins anew.
const OLD: SignedDuration = SignedDuration::from_mins(10);
/// What begins later is too far away: most people have plugged it in by then.
const SOON: SignedDuration = SignedDuration::from_hours(4);
/// What lasts longer than this is no appointment for which the computer stays on.
const LONGEST: SignedDuration = SignedDuration::from_hours(12);

pub struct Lasts {
    notices: Arc<Notices>,
    says: Arc<Says>,
    watch: Mutex<Watch>,
}

impl Lasts {
    pub fn new(notices: Arc<Notices>, says: Arc<Says>) -> Self {
        Self { notices, says, watch: Mutex::default() }
    }

    pub fn follow(&self, settings: &Settings) {
        let is_on = settings.get(&BEFORE_EVENTS);
        let was_on = std::mem::replace(&mut self.watch().is_on, is_on);
        if was_on && !is_on {
            self.notices.take_back(TAG);
        }
    }

    pub fn hear(&self, state: &State) {
        let now = plumora_words::now().datetime();
        let news = {
            let mut watch = self.watch();
            match state {
                State::Power(power) => watch.battery(now, power.battery),
                State::Coming(coming) => watch.coming.clone_from(coming),
                _ => return,
            }
            watch.news(now)
        };
        match news {
            News::None => {}
            News::Over => self.notices.take_back(TAG),
            News::Empty(event) => self.ring(now, &event),
        }
    }

    fn watch(&self) -> std::sync::MutexGuard<'_, Watch> {
        self.watch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ring(&self, now: DateTime, event: &Happening) {
        let words = &self.says.words;
        let (from, until) = (event.is.from, event.is.until);
        // One that goes on already has no beginning to come.
        let time = words.time(if from > now { from } else { until }.time(), self.says.hours(), false);
        let name = if event.is.title.is_empty() { words.say("Without a title") } else { &event.is.title };
        let values = [("event", name), ("time", time.as_str())];
        let title = if from > now {
            words.fill("The battery will not last for “{event}” at {time}", &values)
        } else {
            words.fill("The battery will be empty before “{event}” ends at {time}", &values)
        };
        let text = words.say("Plug it in now.").to_string();
        self.notices.ring(Own { tag: TAG.into(), title, text, icon: "battery-low".into(), ..Own::default() });
    }
}

#[derive(Debug, PartialEq, Eq)]
enum News {
    None,
    Empty(Happening),
    /// It is plugged in.
    Over,
}

#[derive(Default)]
struct Watch {
    is_on: bool,
    coming: Vec<Happening>,
    /// When the battery said something, and when it will be empty by that.
    ends: Vec<(DateTime, DateTime)>,
    /// The events of which somebody has heard, and whether the last notice is still right.
    told: Vec<Happening>,
    is_shown: bool,
    drains: bool,
}

impl Watch {
    fn battery(&mut self, now: DateTime, battery: Option<Battery>) {
        // Nobody can plug in a computer that lives from a UPS: there is no power.
        let battery = battery.filter(|battery| battery.flow == Flow::Drains && !battery.is_ups);
        self.drains = battery.is_some();
        let Some(minutes) = battery.and_then(|battery| battery.minutes) else { return self.ends.clear() };
        let is_old = |(said, _): &(DateTime, DateTime)| now.duration_since(*said) > OLD || *said > now;
        if self.ends.last().is_some_and(is_old) {
            self.ends.clear();
        }
        self.ends.retain(|end| !is_old(end));
        if let Ok(end) = now.checked_add(i64::from(minutes).minutes()) {
            self.ends.push((now, end));
        }
    }

    fn news(&mut self, now: DateTime) -> News {
        if !self.drains && std::mem::take(&mut self.is_shown) {
            return News::Over;
        }
        if !self.is_on {
            return News::None;
        }
        let Some(event) = too_late(now, &self.ends, &self.coming) else { return News::None };
        if self.told.contains(event) {
            return News::None;
        }
        let event = event.clone();
        self.told.retain(|told| told.is.until > now);
        self.told.push(event.clone());
        self.is_shown = true;
        News::Empty(event)
    }
}

/// The next event of today that is not over when the battery is empty, by all that it has said in the last minutes.
fn too_late<'a>(now: DateTime, ends: &[(DateTime, DateTime)], coming: &'a [Happening]) -> Option<&'a Happening> {
    let (first, last) = (ends.first()?.0, ends.last()?.0);
    if now < last || now.duration_since(last) > OLD || last.duration_since(first) < STEADY {
        return None;
    }
    // The best of them counts, so that one busy minute frightens nobody.
    let empty = ends.iter().map(|(_, end)| *end).max()?;
    let counts = |event: &&Happening| {
        let is = &event.is;
        let is_near = is.from.date() <= now.date() && is.from.duration_since(now) <= SOON;
        let is_ahead = is.until > now || is.from > now;
        !is.is_whole && is_near && is_ahead && is.until.duration_since(is.from) <= LONGEST
    };
    let next = coming.iter().filter(counts).min_by_key(|event| event.is.from)?;
    (empty < next.is.until.max(next.is.from)).then_some(next)
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;
    use jiff::civil::{DateTime, date};
    use plumora_link::{Battery, Draft, EventId, Flow, Happening, Repeat};

    use super::{News, Watch, too_late};

    fn at(hour: i8, minute: i8) -> DateTime {
        date(2027, 1, 4).at(hour, minute, 0, 0)
    }

    fn event(title: &str, from: DateTime, until: DateTime) -> Happening {
        let is = Draft { title: title.into(), from, until, is_whole: false, repeats: Repeat::Never, reminder: None };
        Happening { event: EventId { uid: title.into(), ..EventId::default() }, place: String::new(), is }
    }

    fn drains(minutes: u32) -> Option<Battery> {
        Some(Battery { level: 40, flow: Flow::Drains, minutes: Some(minutes), is_ups: false })
    }

    /// What is said at 12:00, when the battery has said this in the minutes before.
    fn said(ends: &[(i8, DateTime)], coming: &[Happening]) -> Option<String> {
        let ends: Vec<_> = ends.iter().map(|(before, end)| (at(12, 0) - before.minutes(), *end)).collect();
        too_late(at(12, 0), &ends, coming).map(|event| event.is.title.clone())
    }

    #[test]
    fn an_event_is_named_if_the_battery_is_empty_before_it_is_over() {
        let meeting = [event("Meeting", at(14, 0), at(15, 0))];
        let empty = |end| said(&[(6, end), (0, end)], &meeting);
        assert_eq!(empty(at(13, 30)).as_deref(), Some("Meeting"));
        assert_eq!(empty(at(14, 30)).as_deref(), Some("Meeting"));
        assert_eq!(empty(at(15, 0)), None);
        // One that goes on already, and one that is only a moment.
        let now = [event("Talk", at(11, 0), at(13, 0)), meeting[0].clone()];
        assert_eq!(said(&[(6, at(12, 50)), (0, at(12, 50))], &now).as_deref(), Some("Talk"));
        let call = [event("Call", at(13, 0), at(13, 0))];
        assert_eq!(said(&[(6, at(12, 50)), (0, at(12, 50))], &call).as_deref(), Some("Call"));
        assert_eq!(said(&[(6, at(13, 0)), (0, at(13, 0))], &call), None);
    }

    #[test]
    fn a_time_that_is_not_sure_says_nothing() {
        let meeting = [event("Meeting", at(14, 0), at(15, 0))];
        assert_eq!(said(&[], &meeting), None);
        assert_eq!(said(&[(0, at(13, 0))], &meeting), None);
        assert_eq!(said(&[(4, at(13, 0)), (0, at(13, 0))], &meeting), None);
        // A busy minute, and words from before.
        assert_eq!(said(&[(6, at(16, 0)), (0, at(13, 0))], &meeting), None);
        assert_eq!(said(&[(18, at(13, 0)), (11, at(13, 0))], &meeting), None);
    }

    #[test]
    fn only_appointments_of_the_next_hours_count() {
        let empty = [(6, at(12, 30)), (0, at(12, 30))];
        let whole = Happening {
            is: Draft { is_whole: true, ..event("", at(0, 0), at(23, 0)).is },
            ..event("", at(0, 0), at(0, 0))
        };
        for other in [
            whole,
            event("Later", at(17, 0), at(18, 0)),
            event("Over", at(10, 0), at(12, 0)),
            event("Fair", at(9, 0), at(23, 0)),
            event("Tomorrow", at(9, 0) + 1.day(), at(10, 0) + 1.day()),
        ] {
            assert_eq!(said(&empty, std::slice::from_ref(&other)), None, "{other:?}");
        }
        assert_eq!(said(&empty, &[]), None);
    }

    #[test]
    fn each_event_is_told_once_until_the_next_one() {
        let (meeting, dinner) = (event("Meeting", at(14, 0), at(15, 0)), event("Dinner", at(15, 30), at(16, 0)));
        let coming = vec![meeting.clone(), dinner.clone()];
        let mut watch = Watch { is_on: true, coming, ..Watch::default() };
        let look = |watch: &mut Watch, now: DateTime, battery| {
            watch.battery(now, battery);
            watch.news(now)
        };
        assert_eq!(look(&mut watch, at(12, 0), drains(60)), News::None);
        assert_eq!(look(&mut watch, at(12, 3), drains(57)), News::None);
        assert_eq!(look(&mut watch, at(12, 6), drains(54)), News::Empty(meeting));
        assert_eq!(look(&mut watch, at(12, 8), drains(52)), News::None);
        let plugged = Some(Battery { flow: Flow::Fills, ..drains(30).unwrap() });
        assert_eq!(look(&mut watch, at(12, 9), plugged), News::Over);
        assert_eq!(look(&mut watch, at(12, 10), plugged), News::None);
        // The same one is not told again. The next one is when its time comes.
        for minute in [20, 26] {
            assert_eq!(look(&mut watch, at(12, minute), drains(30)), News::None);
        }
        watch.coming.remove(0);
        for (now, news) in [(at(15, 0), News::None), (at(15, 6), News::Empty(dinner))] {
            assert_eq!(look(&mut watch, now, drains(10)), news);
        }
    }

    #[test]
    fn nobody_hears_it_who_does_not_want_to_or_cannot_help_it() {
        let coming = vec![event("Meeting", at(14, 0), at(15, 0))];
        let ups = drains(54).map(|battery| Battery { is_ups: true, ..battery });
        let silent = drains(54).map(|battery| Battery { minutes: None, ..battery });
        for (is_on, battery) in [(false, drains(54)), (true, ups), (true, silent), (true, None)] {
            let mut watch = Watch { is_on, coming: coming.clone(), ..Watch::default() };
            for minute in [0, 3, 6, 9] {
                watch.battery(at(12, minute), battery);
                assert_eq!(watch.news(at(12, minute)), News::None);
            }
        }
    }
}
