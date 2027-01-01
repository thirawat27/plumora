//! Timers in what is found: a new one, and those that run. A new alarm as well.

use jiff::civil::{Date, DateTime, time};
use plumora_look::link::{AlarmAct, Timer, TimerAct};
use plumora_look::settings::Alarm;
use plumora_look::words::{self, Hours, Words, to_say};
use plumora_look::{Desktop, Picture, hours, picture};
use plumora_search::{Wake, timer, wake};

use crate::entries::{Entry, Sign, What};

const TIMER: Picture = picture!("icons", "timer");
const ALARM: Picture = picture!("icons", "clock");

pub fn of(text: &str, running: &[Timer], desktop: &Desktop) -> Vec<Entry> {
    let words = &desktop.words;
    let now = words::now().datetime();
    if let Some(entry) = wake(text, now).and_then(|wake| alarm(wake, now, hours(&desktop.settings, words), words)) {
        return vec![entry];
    }
    let ends = |end| words::at(end).map(|end| words.time(end.time(), hours(&desktop.settings, words), false));
    find(text, running, words, |end| ends(end).unwrap_or_default())
}

fn alarm(wake: Wake, now: DateTime, hours: Hours, words: &Words) -> Option<Entry> {
    let Wake { hour, minute, date, name } = wake;
    let title = words.fill("Alarm at {time}", &[("time", &words.time(time(hour, minute, 0, 0), hours, false))]);
    let day = date.map(|date| day_of(date, now.date(), words));
    let about = match (&day, name.is_empty()) {
        (None, true) => words.say("Rings once, the next time that it is so late").into(),
        (None, false) => name.clone(),
        (Some(day), true) => day.clone(),
        (Some(day), false) => format!("{day} · {name}"),
    };
    let what = match date {
        Some(date) => What::Dated(Alarm {
            date: Some((date.year(), date.month(), date.day())),
            ..Alarm::at(hour, minute, &name)?
        }),
        None => What::Alarm(AlarmAct::Once { hour, minute, name }),
    };
    Some(Entry { what, sign: Sign::Picture(ALARM), title, about })
}

/// `Tomorrow · Sat 2 Jan 2027`, so that nobody has to guess.
pub fn day_of(date: Date, today: Date, words: &Words) -> String {
    let (near, short) = (words.near(date, today), words.short_date(date));
    if near == short { short } else { format!("{near} · {short}") }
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
    use jiff::civil::{DateTime, date};
    use plumora_look::link::{AlarmAct, Timer, TimerAct};
    use plumora_look::words::{Hours, Language, Words};
    use plumora_search::wake;

    use super::{alarm, find, long};
    use crate::entries::What;

    #[test]
    fn an_alarm_says_its_day() {
        const NOW: DateTime = date(2027, 1, 1).at(8, 0, 0, 0);
        let words = Words::of(Language::from_locale("C"));
        let of = |text| alarm(wake(text, NOW).unwrap(), NOW, Hours::TwentyFour, &words).unwrap();
        let entry = of("ปลุกพรุ่งนี้ 6 โมงครึ่ง");
        assert_eq!((entry.title.as_str(), entry.about.as_str()), ("Alarm at 06:30", "Tomorrow · Sat 2 Jan 2027"));
        let What::Dated(alarm) = entry.what else { panic!() };
        assert_eq!(alarm.write(), "06:30 2027-01-02");
        let entry = of("wake me at 7");
        assert_eq!(entry.what, What::Alarm(AlarmAct::Once { hour: 7, minute: 0, name: String::new() }));
        assert_eq!(of("alarm monday 7:30 Work").about, "Mon 4 Jan 2027 · Work");
    }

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
