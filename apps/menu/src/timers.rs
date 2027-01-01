//! Timers in what is found: a new one, and those that run. A new alarm as well.

use plumora_look::link::{AlarmAct, Timer, TimerAct};
use plumora_look::words::{self, Words, to_say};
use plumora_look::{Desktop, Picture, hours, picture};
use plumora_search::{alarm, timer};

use crate::entries::{Entry, Sign, What};

const TIMER: Picture = picture!("icons", "timer");
const ALARM: Picture = picture!("icons", "clock");

pub fn of(text: &str, running: &[Timer], desktop: &Desktop) -> Vec<Entry> {
    let words = &desktop.words;
    if let Some((hour, minute, name)) = alarm(text) {
        let time = jiff::civil::time(hour, minute, 0, 0);
        let title =
            words.fill("Alarm at {time}", &[("time", &words.time(time, hours(&desktop.settings, words), false))]);
        let about = if name.is_empty() {
            words.say("Rings once, the next time that it is so late").into()
        } else {
            name.clone()
        };
        let what = What::Alarm(AlarmAct::Once { hour, minute, name });
        return vec![Entry { what, sign: Sign::Picture(ALARM), title, about }];
    }
    let ends = |end| words::at(end).map(|end| words.time(end.time(), hours(&desktop.settings, words), false));
    find(text, running, words, |end| ends(end).unwrap_or_default())
}

/// `ends` says what time that is, for people.
pub fn find(text: &str, running: &[Timer], words: &Words, ends: impl Fn(i64) -> String) -> Vec<Entry> {
    let Some(asked) = timer(text) else { return Vec::new() };
    let entry = |does, title, about| Entry { what: What::Timer(does), sign: Sign::Picture(TIMER), title, about };
    if let Some(seconds) = asked {
        let long = long(seconds, words);
        let title = words.fill("Timer: {long}", &[("long", &long)]);
        let begin = TimerAct::Begin { seconds, name: long, title: words.say(to_say("Time is up")).to_string() };
        return vec![entry(begin, title, words.say(to_say("Begins now")).to_string())];
    }
    let stop = |timer: &Timer| {
        let title = words.fill("Timer: {long}", &[("long", &timer.name)]);
        let about = words.fill("Ends at {time}. Choose it to stop it", &[("time", &ends(timer.end))]);
        entry(TimerAct::Stop(timer.number), title, about)
    };
    running.iter().map(stop).collect()
}

/// `1 h 30 min`, without what is nothing.
fn long(seconds: u32, words: &Words) -> String {
    let parts = [
        (seconds / 3600, "{hours}", to_say("{hours} h")),
        (seconds / 60 % 60, "{minutes}", to_say("{minutes} min")),
        (seconds % 60, "{seconds}", to_say("{seconds} s")),
    ];
    let said = parts
        .iter()
        .filter(|(many, ..)| *many > 0)
        .map(|(many, name, text)| words.fill(text, &[(name.trim_matches(['{', '}']), &many.to_string())]));
    said.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use plumora_look::link::{Timer, TimerAct};
    use plumora_look::words::{Language, Words};

    use super::{find, long};
    use crate::entries::What;

    #[test]
    fn a_new_one_and_those_that_run() {
        let words = Words::of(Language::from_locale("C"));
        let running = [Timer { number: 7, name: "10 min".into(), end: 5000 }];
        let find = |text| find(text, &running, &words, |end| format!("<{end}>"));
        let [entry] = &find("timer 90 s")[..] else { panic!() };
        assert_eq!(entry.title, "Timer: 1 min 30 s");
        assert!(matches!(&entry.what, What::Timer(TimerAct::Begin { seconds: 90, .. })));
        let [entry] = &find("timer")[..] else { panic!() };
        assert_eq!((&entry.what, entry.about.contains("<5000>")), (&What::Timer(TimerAct::Stop(7)), true));
        assert!(find("files").is_empty());
        assert_eq!((long(3600, &words), long(4500, &words)), ("1 h".into(), "1 h 15 min".into()));
    }
}
