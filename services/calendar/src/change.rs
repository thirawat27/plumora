//! Changes to the events of a file. All that a change is not about stays as others have written it.

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use plumora_link::{Draft, Repeat};

use crate::event::{Event, Trigger};
use crate::rule::Rule;
use crate::text::{Item, Line, Part, escaped};
use crate::times::{Moment, Zones, describe};

const MAKER: &str = "-//Plumora//Calendar//EN";

fn calendar() -> Part {
    let mut calendar = Part::new("VCALENDAR");
    calendar.set(Line::new("VERSION", &[], "2.0"));
    calendar.set(Line::new("PRODID", &[], MAKER));
    calendar
}

/// Whether it can be written, and somebody would know it again.
pub fn check(draft: &Draft) -> Result<(), String> {
    if draft.until < draft.from {
        return Err("an event does not end before it begins".into());
    }
    if draft.title.trim().is_empty() || draft.title.chars().count() > 300 {
        return Err("an event has a title with at most 300 letters".into());
    }
    Ok(())
}

/// A file with a new event.
pub fn made(uid: &str, draft: &Draft, here: &TimeZone, now: Timestamp) -> Part {
    let mut event = Part::new("VEVENT");
    event.set(Line::new("UID", &[], uid));
    stamp(&mut event, now);
    let start = moment(draft.from, draft.is_whole, here);
    put_times(&mut event, &start, &start.told_here(draft.until, here));
    event.set(Line::new("SUMMARY", &[], &escaped(&draft.title)));
    if let Some(rule) = Rule::written(draft.repeats) {
        event.set(Line::new("RRULE", &[], rule));
    }
    if let Some(minutes) = draft.reminder {
        event.items.push(alarm(minutes, &draft.title));
    }
    let mut calendar = calendar();
    add_zone(&mut calendar, &start);
    calendar.items.push(Item::Part(event));
    calendar
}

fn moment(time: DateTime, is_whole: bool, here: &TimeZone) -> Moment {
    match here.iana_name() {
        _ if is_whole => Moment::Day(time.date()),
        Some("UTC" | "Etc/UTC") => Moment::Utc(Timestamp::UNIX_EPOCH).at(time),
        Some(name) => Moment::Zoned(time, name.into(), here.clone()),
        None => Moment::Floating(time),
    }
}

fn put_times(event: &mut Part, from: &Moment, until: &Moment) {
    event.set(from.line("DTSTART"));
    event.remove("DURATION");
    event.set(until.line("DTEND"));
}

fn add_zone(calendar: &mut Part, moment: &Moment) {
    let Moment::Zoned(time, name, zone) = moment else { return };
    let is_it = |part: &Part| part.line("TZID").is_some_and(|line| line.value == *name);
    if !calendar.parts("VTIMEZONE").any(is_it) {
        let is_part = |item: &Item| matches!(item, Item::Part(_));
        let place = calendar.items.iter().position(is_part).unwrap_or(calendar.items.len());
        calendar.items.insert(place, Item::Part(describe(name, zone, time.date())));
    }
}

/// Others see by this that it is newer than what they have.
fn stamp(event: &mut Part, now: Timestamp) {
    let now = Moment::Utc(now);
    if event.line("DTSTAMP").is_some() {
        event.set(now.line("LAST-MODIFIED"));
        let last = event.line("SEQUENCE").and_then(|line| line.value.trim().parse::<u32>().ok()).unwrap_or(0);
        event.set(Line::new("SEQUENCE", &[], &last.saturating_add(1).to_string()));
    }
    event.set(now.line("DTSTAMP"));
}

fn alarm(minutes: i32, title: &str) -> Item {
    let mut alarm = Part::new("VALARM");
    alarm.set(Line::new("ACTION", &[], "DISPLAY"));
    alarm.set(Line::new("DESCRIPTION", &[], &escaped(title)));
    let sign = if minutes > 0 { "-" } else { "" };
    alarm.set(Line::new("TRIGGER", &[], &format!("{sign}PT{}M", minutes.unsigned_abs())));
    Item::Part(alarm)
}

fn is_of(part: &Part, uid: &str) -> bool {
    part.name == "VEVENT" && part.line("UID").map_or("", |line| line.value.trim()) == uid
}

/// All `VEVENT` of an event.
fn parts_of<'a>(calendar: &'a mut Part, uid: &'a str) -> impl Iterator<Item = &'a mut Part> {
    calendar.items.iter_mut().filter_map(move |item| match item {
        Item::Part(part) if is_of(part, uid) => Some(part),
        _ => None,
    })
}

fn is_alone(part: &Part) -> bool {
    part.line("RECURRENCE-ID").is_some()
}

/// `was` is when the turn began, by the clock here, that somebody has changed.
pub fn change(
    calendar: &mut Part,
    (uid, was): (&str, DateTime),
    to: &Draft,
    here: &TimeZone,
    now: Timestamp,
) -> Result<(), String> {
    let zones = Zones::read(calendar, here);
    let begins = |event: &Event| clock(&event.start, here);
    // One that was changed alone before is changed alone again.
    let is_it = |part: &Part| is_alone(part) && Event::read(part, &zones).is_some_and(|event| begins(&event) == was);
    let is_one = parts_of(calendar, uid).any(|part| is_it(part));
    let part = parts_of(calendar, uid).find(|part| if is_one { is_it(part) } else { !is_alone(part) });
    let part = part.ok_or("this event is not there any more")?;
    let event = Event::read(part, &zones).ok_or("this event has no time that can be read")?;
    let first = event.turn_from(was, here).ok_or("this event does not take place then")?;
    let repeats = if is_one { event.repeats } else { to.repeats };
    let is_whole = event.start.is_day();
    if repeats == Repeat::Other
        && (event.repeats != Repeat::Other || is_whole != to.is_whole || was.date() != to.from.date())
    {
        return Err("this event repeats in a way that only its file can say, so its day stays".into());
    }
    let is_moved = first.from != to.from || first.until != to.until || is_whole != to.is_whole;
    let ends_repeating = repeats == Repeat::Never && event.repeats != Repeat::Never;
    let mut start = event.start.clone();
    if is_moved || ends_repeating {
        // It keeps its zone, or gets that of here if it had none.
        let new = if is_whole == to.is_whole {
            event.start.told_here(to.from, here)
        } else {
            moment(to.from, to.is_whole, here)
        };
        let long = to.until.duration_since(to.from).max(SignedDuration::ZERO);
        let old = event.start.told_here(was, here).civil();
        let by = new.civil().duration_since(old);
        let civil = if ends_repeating { new.civil() } else { moved(event.start.civil(), by) };
        start = new.at(civil);
        put_times(part, &start, &start.at(moved(start.civil(), long)));
        if repeats != Repeat::Never && !by.is_zero() {
            move_days(part, &zones, &start, by);
        }
    }
    if repeats != event.repeats || repeats != Repeat::Other && was.date() != to.from.date() {
        match Rule::written(repeats) {
            Some(rule) => part.set(Line::new("RRULE", &[], rule)),
            None => ["RRULE", "RDATE", "EXDATE", "EXRULE"].into_iter().for_each(|name| part.remove(name)),
        }
    }
    if first.title != to.title {
        part.set(Line::new("SUMMARY", &[], &escaped(&to.title)));
    }
    if first.reminder != to.reminder {
        set_reminder(part, &zones, to);
    }
    stamp(part, now);
    if !is_one {
        if ends_repeating {
            calendar.items.retain(|item| !matches!(item, Item::Part(part) if is_of(part, uid) && is_alone(part)));
        } else if is_moved {
            let by = start.civil().duration_since(event.start.civil());
            for part in parts_of(calendar, uid).filter(|part| is_alone(part)) {
                let Some(known) = part.line("RECURRENCE-ID").and_then(|line| Moment::read(line, &zones)) else {
                    continue;
                };
                let known = in_way_of(&event.start, &known, here);
                part.set(start.at(moved(known, by)).line("RECURRENCE-ID"));
            }
        }
    }
    add_zone(calendar, &start);
    Ok(())
}

/// What the clock here shows then.
fn clock(moment: &Moment, here: &TimeZone) -> DateTime {
    match moment {
        Moment::Day(_) | Moment::Floating(_) => moment.civil(),
        _ => moment.instant(here).map_or(moment.civil(), |time| time.to_zoned_datetime(here.clone()).datetime()),
    }
}

fn moved(time: DateTime, by: SignedDuration) -> DateTime {
    time.checked_add(by).unwrap_or(time)
}

/// The same time by the clock of `like`.
fn in_way_of(like: &Moment, moment: &Moment, here: &TimeZone) -> DateTime {
    match (moment, moment.instant(here)) {
        (Moment::Day(day), _) => day.to_datetime(like.civil().time()),
        (_, Some(time)) => like.told_here(time.to_zoned_datetime(here.clone()).datetime(), here).civil(),
        _ => moment.civil(),
    }
}

/// The days that are left out or come in addition move with the event, and so does its end.
fn move_days(event: &mut Part, zones: &Zones, start: &Moment, by: SignedDuration) {
    for item in &mut event.items {
        let Item::Line(line) = item else { continue };
        match line.name.as_str() {
            "EXDATE" | "RDATE" => {
                let read = |value| Moment::read_value(value, line.param("TZID"), zones);
                let Some(days) = line.value.split(',').map(read).collect::<Option<Vec<_>>>() else { continue };
                let days = days.iter().map(|day| {
                    let like = if day.is_day() || start.is_day() { start } else { day };
                    like.at(moved(day.civil(), by))
                });
                let lines: Vec<Line> = days.map(|day| day.line(&line.name)).collect();
                *line = Line::joined(&lines);
            }
            "RRULE" => {
                let part = |part: &str| {
                    let until = part.strip_prefix("UNTIL=").and_then(|value| Moment::read_value(value, None, zones));
                    match until.filter(|until| !until.is_day()) {
                        Some(until) => format!("UNTIL={}", until.at(moved(until.civil(), by)).line("UNTIL").value),
                        None => part.to_string(),
                    }
                };
                *line = Line::new("RRULE", &[], &line.value.split(';').map(part).collect::<Vec<_>>().join(";"));
            }
            _ => {}
        }
    }
}

fn set_reminder(event: &mut Part, zones: &Zones, to: &Draft) {
    let trigger = |item: &Item| match item {
        Item::Part(part) if part.name == "VALARM" => Trigger::read(part, zones),
        _ => None,
    };
    match to.reminder {
        // Whoever wants none wants none of them, except the mails.
        None => event.items.retain(|item| trigger(item).is_none()),
        Some(minutes) => {
            let place = event.items.iter().position(|item| matches!(trigger(item), Some(Trigger::Start(_))));
            let new = alarm(minutes, &to.title);
            match place {
                Some(place) => event.items[place] = new,
                None => event.items.push(new),
            }
        }
    }
}

/// It does not take place then, by the clock here.
pub fn leave_out(
    calendar: &mut Part,
    (uid, when): (&str, DateTime),
    here: &TimeZone,
    now: Timestamp,
) -> Result<(), String> {
    let zones = Zones::read(calendar, here);
    // The time that it had before it was changed alone counts.
    let mut original = None;
    calendar.items.retain(|item| {
        let Item::Part(part) = item else { return true };
        if !is_of(part, uid) || !is_alone(part) || original.is_some() {
            return true;
        }
        if Event::read(part, &zones).is_some_and(|event| clock(&event.start, here) == when) {
            original = part.line("RECURRENCE-ID").and_then(|line| Moment::read(line, &zones));
        }
        original.is_none()
    });
    let main = parts_of(calendar, uid).find(|part| !is_alone(part));
    let Some(main) = main else {
        return original.map(|_| ()).ok_or_else(|| "this event is not there any more".into());
    };
    let start = main.line("DTSTART").and_then(|line| Moment::read(line, &zones));
    let start = start.ok_or("this event has no time that can be read")?;
    let civil = match &original {
        Some(original) => in_way_of(&start, original, here),
        None => start.told_here(when, here).civil(),
    };
    let place = main.items.iter().rposition(|item| matches!(item, Item::Line(_))).map_or(0, |place| place + 1);
    main.items.insert(place, Item::Line(start.at(civil).line("EXDATE")));
    stamp(main, now);
    Ok(())
}

/// Whether any event is left.
pub fn remove(calendar: &mut Part, uid: &str) -> bool {
    calendar.items.retain(|item| !matches!(item, Item::Part(part) if is_of(part, uid)));
    ["VEVENT", "VTODO", "VJOURNAL"].into_iter().any(|name| calendar.parts(name).next().is_some())
}

/// One calendar for each event, with the zones that it names. Those without a name get one.
pub fn split(calendar: &Part, mut new_uid: impl FnMut() -> String) -> Vec<(String, Part)> {
    let mut all: Vec<(String, Vec<Part>)> = Vec::new();
    let mut places = std::collections::HashMap::new();
    for part in calendar.parts("VEVENT") {
        let mut part = part.clone();
        let mut uid = part.line("UID").map(|line| line.value.trim().to_string()).unwrap_or_default();
        if uid.is_empty() {
            uid = new_uid();
            part.set(Line::new("UID", &[], &uid));
        }
        let place = *places.entry(uid.clone()).or_insert(all.len());
        if place == all.len() {
            all.push((uid, Vec::new()));
        }
        all[place].1.push(part);
    }
    let around = |events: Vec<Part>| {
        let mut one = calendar.emptied();
        let names = events.iter().flat_map(Part::all_lines).filter_map(|line| line.param("TZID"));
        let names: std::collections::HashSet<&str> = names.collect();
        for item in &calendar.items {
            let is_kept = match item {
                // What a program sends to another has a method, and what is kept has none.
                Item::Line(line) => line.name != "METHOD",
                Item::Part(part) => {
                    let name = part.line("TZID").map_or("", |line| &line.value);
                    part.name == "VTIMEZONE" && names.contains(name)
                }
            };
            if is_kept {
                one.items.push(item.clone());
            }
        }
        drop(names);
        one.items.extend(events.into_iter().map(Item::Part));
        one
    };
    all.into_iter().map(|(uid, events)| (uid, around(events))).collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, DateTime, date};
    use jiff::tz::TimeZone;
    use jiff::{Timestamp, ToSpan};
    use plumora_link::{Draft, EventId, Repeat};

    use super::{change, leave_out, made, remove, split};
    use crate::event::Series;
    use crate::text::{Part, read};

    fn here() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    fn now() -> Timestamp {
        "2027-01-01T00:00:00Z".parse().unwrap()
    }

    fn draft(title: &str, from: DateTime, hours: i64, repeats: Repeat) -> Draft {
        let until = from + hours.hours();
        Draft { title: title.into(), from, until, is_whole: false, repeats, reminder: Some(15) }
    }

    fn text(calendar: &Part) -> String {
        let mut bytes = Vec::new();
        calendar.write(&mut bytes);
        String::from_utf8(bytes).unwrap()
    }

    /// As others would read it.
    fn told(calendar: &Part, from: Date, until: Date) -> Vec<Draft> {
        let again = read(text(calendar).as_bytes()).unwrap();
        let mut told = Vec::new();
        for series in Series::read(&again, &here()) {
            series.between((from, until), &here(), |turn| told.push(turn.told(&EventId::default(), &here()).is));
        }
        told.sort_by_key(|is| is.from);
        told
    }

    fn march(calendar: &Part) -> Vec<String> {
        let all = told(calendar, date(2027, 3, 1), date(2027, 4, 1));
        all.iter().map(|is| format!("{}{}", is.title, is.from.strftime("%d-%H"))).collect()
    }

    #[test]
    fn what_is_made_is_read_as_it_was_meant() {
        let time = date(2027, 3, 26).at(9, 0, 0, 0);
        let mut meeting = draft("Budget, the big; one", time, 2, Repeat::Weekly);
        let calendar = made("a", &meeting, &here(), now());
        assert_eq!(told(&calendar, date(2027, 3, 26), date(2027, 3, 27)), [meeting.clone()]);
        assert!(text(&calendar).contains("BEGIN:VTIMEZONE"), "{}", text(&calendar));
        // After the clocks went forward it is still at nine.
        let next = told(&calendar, date(2027, 4, 2), date(2027, 4, 3));
        assert_eq!(next[0].from, date(2027, 4, 2).at(9, 0, 0, 0));
        (meeting.is_whole, meeting.reminder) = (true, Some(-540));
        (meeting.from, meeting.until) = (date(2027, 3, 26).into(), date(2027, 3, 28).into());
        let calendar = made("a", &meeting, &here(), now());
        assert_eq!(told(&calendar, date(2027, 3, 26), date(2027, 3, 27)), [meeting]);
    }

    #[test]
    fn a_change_moves_all_and_what_was_left_out() {
        let time = |day, hour| date(2027, 3, day).at(hour, 0, 0, 0);
        let mut calendar = made("a", &draft("x", time(1, 9), 1, Repeat::Weekly), &here(), now());
        leave_out(&mut calendar, ("a", time(8, 9)), &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["x01-09", "x15-09", "x22-09", "x29-09"]);
        // Somebody looks at the third one, and moves it a day and two hours.
        change(&mut calendar, ("a", time(15, 9)), &draft("y", time(16, 11), 3, Repeat::Weekly), &here(), now())
            .unwrap();
        assert_eq!(march(&calendar), ["y02-11", "y16-11", "y23-11", "y30-11"]);
        let is = &told(&calendar, date(2027, 3, 16), date(2027, 3, 17))[0];
        assert_eq!((is.until, is.reminder), (time(16, 14), Some(15)));
        assert!(text(&calendar).contains("SEQUENCE:2"));
        // Whole days, and back to times.
        let mut whole = draft("y", date(2027, 3, 16).into(), 24, Repeat::Weekly);
        whole.is_whole = true;
        change(&mut calendar, ("a", time(16, 11)), &whole, &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["y02-00", "y16-00", "y23-00", "y30-00"]);
        change(&mut calendar, ("a", time(16, 0)), &draft("y", time(16, 8), 1, Repeat::Weekly), &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["y02-08", "y16-08", "y23-08", "y30-08"]);
        change(&mut calendar, ("a", time(16, 8)), &draft("y", time(17, 8), 1, Repeat::Never), &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["y17-08"]);
        assert!(!text(&calendar).contains("EXDATE"));
    }

    const OTHERS: &str = "BEGIN:VCALENDAR\r\nMETHOD:PUBLISH\r\nX-WR-CALNAME:Mine\r\nBEGIN:VEVENT\r\nUID:a\r\n\
        DTSTART;TZID=Asia/Bangkok:20270301T150000\r\nDTEND;TZID=Asia/Bangkok:20270301T160000\r\n\
        SUMMARY;LANGUAGE=en:Team\r\nRRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20270329T080000Z\r\n\
        X-ODD;A=1:keep me\r\nATTENDEE:mailto:a@b\r\nBEGIN:VALARM\r\nACTION:EMAIL\r\nTRIGGER:-P1D\r\n\
        END:VALARM\r\nBEGIN:VALARM\r\nACTION:AUDIO\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20270315T080000Z\r\nDTSTART:20270316T080000Z\r\n\
        DURATION:PT1H\r\nSUMMARY:Moved\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20270305\r\n\
        SUMMARY:Bare\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn what_others_wrote_stays() {
        let mut calendar = read(OTHERS.as_bytes()).unwrap();
        assert_eq!(march(&calendar), ["Team01-09", "Bare05-00", "Moved16-09", "Team29-10"]);
        let time = |day, hour| date(2027, 3, day).at(hour, 0, 0, 0);
        let mut to = told(&calendar, date(2027, 3, 1), date(2027, 3, 2)).remove(0);
        assert_eq!((to.repeats, to.reminder), (Repeat::Other, Some(5)));
        // An hour later, and without a reminder.
        (to.from, to.until, to.reminder) = (time(1, 10), time(1, 11), None);
        change(&mut calendar, ("a", time(1, 9)), &to, &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["Team01-10", "Bare05-00", "Moved16-09", "Team29-11"]);
        let after = text(&calendar);
        for kept in ["X-ODD;A=1:keep me", "mailto:a@b", "ACTION:EMAIL", "SUMMARY;LANGUAGE=en:Team", "INTERVAL=2"] {
            assert!(after.contains(kept), "{kept}\n{after}");
        }
        assert!(!after.contains("AUDIO") && after.contains("DTSTART;TZID=Asia/Bangkok:20270301T160000"));
        // Its day is in a rule that we do not write.
        to.from = time(2, 10);
        assert!(change(&mut calendar, ("a", time(1, 10)), &to, &here(), now()).is_err());
        // The one that was changed alone is changed alone again, and can be left out.
        let mut to = told(&calendar, date(2027, 3, 16), date(2027, 3, 17)).remove(0);
        to.title = "Late".into();
        change(&mut calendar, ("a", time(16, 9)), &to, &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["Team01-10", "Bare05-00", "Late16-09", "Team29-11"]);
        leave_out(&mut calendar, ("a", time(16, 9)), &here(), now()).unwrap();
        assert_eq!(march(&calendar), ["Team01-10", "Bare05-00", "Team29-11"]);
        assert!(change(&mut calendar, ("b", time(16, 9)), &to, &here(), now()).is_err());
    }

    #[test]
    fn a_file_with_many_becomes_one_for_each() {
        let calendar = read(OTHERS.as_bytes()).unwrap();
        let all = split(&calendar, || "new".into());
        assert_eq!(all.iter().map(|(uid, _)| uid.as_str()).collect::<Vec<_>>(), ["a", "new"]);
        assert_eq!(march(&all[0].1), ["Team01-09", "Moved16-09", "Team29-10"]);
        assert!(!text(&all[0].1).contains("METHOD") && text(&all[0].1).contains("X-WR-CALNAME"));
        assert!(text(&all[1].1).contains("UID:new"));
        let mut left = calendar;
        assert!(remove(&mut left, "a"));
        assert!(!remove(&mut left, ""));
    }
}
