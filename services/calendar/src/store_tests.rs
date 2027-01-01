//! What the store does with files, and with what others do to them.

use std::fs;
use std::path::PathBuf;

use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;
use plumora_link::{Draft, Repeat};

use super::{Kept, SHOWN, Store};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn store(name: &str) -> (Folder, Store) {
    let folder = std::env::temp_dir().join(format!("plumora-calendar-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    (Folder(folder.clone()), Store::new(folder, TimeZone::get("Asia/Bangkok").unwrap()))
}

fn draft(title: &str, repeats: Repeat) -> Draft {
    let from = date(2027, 1, 4).at(9, 0, 0, 0);
    let until = date(2027, 1, 4).at(10, 0, 0, 0);
    Draft { title: title.into(), from, until, is_whole: false, repeats, reminder: Some(10) }
}

fn time(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn titles(store: &Store) -> Vec<String> {
    let days = store.days(date(2027, 1, 4), date(2027, 1, 7));
    days.all.iter().map(|it| format!("{} {}", it.is.title, it.is.from.day())).collect()
}

#[test]
fn new_events_come_into_the_chosen_calendar() {
    let (_folder, mut store) = store("own");
    let now = time("2027-01-01T00:00:00Z");
    store.set_own("work");
    store.add(&draft("a", Repeat::Never), now).unwrap();
    store.set_own("");
    store.add(&draft("b", Repeat::Never), now).unwrap();
    let days = store.days(date(2027, 1, 4), date(2027, 1, 7));
    let mut all: Vec<_> = days.all.iter().map(|it| (it.is.title.as_str(), it.event.calendar.as_str())).collect();
    all.sort_unstable();
    assert_eq!(all, [("a", "work"), ("b", "personal")]);
}

#[test]
fn events_come_go_and_come_back() {
    let (_folder, mut store) = store("back");
    let now = time("2027-01-01T00:00:00Z");
    store.add(&draft("งาน", Repeat::Daily), now).unwrap();
    assert_eq!(titles(&store), ["งาน 4", "งาน 5", "งาน 6"]);
    let one = store.days(date(2027, 1, 5), date(2027, 1, 6)).all.remove(0);
    store.delete(&one.event, Some(one.is.from), now).unwrap();
    assert_eq!(titles(&store), ["งาน 4", "งาน 6"]);
    store.back().unwrap();
    assert_eq!(titles(&store), ["งาน 4", "งาน 5", "งาน 6"]);
    assert!(store.back().is_err());
    store.delete(&one.event, None, now).unwrap();
    assert!(titles(&store).is_empty());
    store.back().unwrap();
    assert_eq!(titles(&store).len(), 3);
    // Another one that has just started reads the same.
    let mut other = Store::new(store.folder.clone(), store.here.clone());
    other.look();
    assert_eq!(titles(&other), titles(&store));
    assert!(store.add(&draft(" ", Repeat::Never), now).is_err());
}

#[test]
fn nobody_gets_out_of_the_folder() {
    let (_folder, mut store) = store("out");
    let now = time("2027-01-01T00:00:00Z");
    store.add(&draft("a", Repeat::Never), now).unwrap();
    let mut id = store.days(date(2027, 1, 4), date(2027, 1, 5)).all.remove(0).event;
    id.calendar = "../out".into();
    assert!(store.delete(&id, None, now).is_err());
    let text = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:../../b\nDTSTART:20270104\nEND:VEVENT\nEND:VCALENDAR";
    assert_eq!(store.take_in(text.as_bytes()), Ok(1));
    assert_eq!(fs::read_dir(store.folder.join("personal")).unwrap().count(), 2);
    // The same once more is not a second one.
    assert_eq!(store.take_in(text.as_bytes()), Ok(1));
    assert_eq!(titles(&store), [" 4", "a 4"]);
    assert!(["hello", "BEGIN:VCALENDAR\nEND:VCALENDAR"].iter().all(|text| store.take_in(text.as_bytes()).is_err()));
    assert!(store.open("/nowhere".as_ref()).is_err() && store.open("/dev/zero".as_ref()).is_err());
}

#[test]
fn what_others_write_counts_and_what_is_broken_does_not() {
    let (_folder, mut store) = store("others");
    let folder = store.folder.join("work");
    fs::create_dir_all(folder.join("folder.ics")).unwrap();
    let event = |title: &str| {
        format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:x\nSUMMARY:{title}\nDTSTART:20270105\nEND:VEVENT\nEND:VCALENDAR")
    };
    fs::write(folder.join("a.ics"), event("one")).unwrap();
    fs::write(folder.join("b.ics"), "nothing").unwrap();
    fs::write(folder.join("c.ics"), vec![b'x'; 2 << 20]).unwrap();
    fs::write(folder.join(".d.ics"), event("hidden")).unwrap();
    store.look();
    assert_eq!((titles(&store), store.broken.len()), (vec!["one 5".to_string()], 3));
    fs::write(folder.join("a.ics"), event("other")).unwrap();
    store.look();
    assert_eq!(titles(&store), ["other 5"]);
    let id = store.days(date(2027, 1, 5), date(2027, 1, 6)).all.remove(0).event;
    store.delete(&id, None, time("2027-01-01T00:00:00Z")).unwrap();
    fs::write(folder.join("a.ics"), event("again")).unwrap();
    assert!(store.back().is_err());
    assert_eq!(fs::read_to_string(folder.join("a.ics")).unwrap(), event("again"));
}

#[test]
fn who_was_away_hears_the_rest_together() {
    let (_folder, mut store) = store("away");
    store.add(&draft("a", Repeat::Daily), time("2027-01-01T00:00:00Z")).unwrap();
    let (fresh, missed, next) = store.reminders(time("2027-01-04T01:00:00Z"), time("2027-01-04T01:49:00Z"));
    assert_eq!((fresh.len(), missed.len(), next), (0, 0, Some(time("2027-01-04T01:50:00Z"))));
    // Two days later, a moment before the third one begins.
    let (fresh, missed, next) = store.reminders(time("2027-01-04T01:49:00Z"), time("2027-01-06T01:55:00Z"));
    assert_eq!((fresh.len(), missed.len(), next), (1, 2, Some(time("2027-01-07T01:50:00Z"))));
    assert_eq!(fresh[0].is.from, date(2027, 1, 6).at(9, 0, 0, 0));
    let (coming, changes) = store.coming(time("2027-01-04T02:30:00Z"));
    assert_eq!((coming.len(), changes), (10, Some(time("2027-01-04T03:00:00Z"))));
    assert_eq!(coming[0].is.from, date(2027, 1, 4).at(9, 0, 0, 0));
}

#[test]
fn many_events_are_looked_through_at_once() {
    let (_folder, mut store) = store("many");
    let one = |number| {
        format!(
            "BEGIN:VEVENT\nUID:{number}\nDTSTART;TZID=Europe/Berlin:19900101T090000\nRRULE:FREQ=DAILY\n\
            BEGIN:VALARM\nTRIGGER:-PT5M\nEND:VALARM\nEND:VEVENT\n"
        )
    };
    let text: String = (0..1000).map(one).collect();
    let calendar = crate::text::read(format!("BEGIN:VCALENDAR\n{text}END:VCALENDAR").as_bytes()).unwrap();
    for (uid, part) in crate::change::split(&calendar, String::new) {
        let all = crate::event::Series::read(&part, &store.here);
        store.files.insert(("a".into(), uid), Kept { look: (0, None, 0), calendar: part, all });
    }
    let began = std::time::Instant::now();
    let now = time("2027-01-04T01:49:00Z");
    assert_eq!(store.days(date(2027, 1, 1), date(2027, 2, 12)).all.len(), SHOWN);
    assert_eq!(store.coming(now).0.len(), 10);
    assert!(store.reminders(now, now).2.is_some());
    assert!(began.elapsed() < std::time::Duration::from_secs(5), "{:?}", began.elapsed());
}
