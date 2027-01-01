//! The events of the calendar.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use plumora_link::{Act, CalendarAct, Happening, Repeat, State, Talk, Topic};
use plumora_words::{Language, Words};
use serde_json::json;

use crate::daemon::talk;
use crate::failure::Failure;

/// The daemon tells what it has at once.
const PATIENCE: Duration = Duration::from_secs(5);

/// The next ones, in their order.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let words = Words::of(Language::from_locale("en"));
    let today = plumora_words::now().date();
    for Happening { event, place, is } in all(&mut talk()?)? {
        if json {
            let line = json!({
                "title": is.title, "place": place, "from": is.from, "until": is.until, "whole": is.is_whole,
                "repeats": is.repeats, "reminder": is.reminder, "calendar": event.calendar, "file": event.file,
            });
            writeln!(out, "{line}")?;
        } else {
            let time = words.span(is.from, is.until, is.is_whole, plumora_words::Hours::TwentyFour);
            let again = if is.repeats == Repeat::Never { "" } else { "  (repeats)" };
            writeln!(out, "{}  {time}  {}{again}", words.near(is.from.date(), today), is.title)?;
        }
    }
    Ok(())
}

/// Puts the events of a file into the calendar.
pub fn open(file: &str) -> Result<(), Failure> {
    // The daemon runs in another folder.
    let place = std::path::absolute(Path::new(file)).map_err(|error| Failure::Failed(format!("{file}: {error}")))?;
    let place = place.to_str().ok_or_else(|| Failure::Failed("the name of this file is no text".into()))?;
    Ok(talk()?.act(Act::Calendar(CalendarAct::Open(place.into())))?)
}

fn all(talk: &mut Talk) -> Result<Vec<Happening>, Failure> {
    talk.follow(&[Topic::Coming])?;
    let end = Instant::now() + PATIENCE;
    loop {
        match talk.state_until(end)? {
            Some(State::Coming(all)) => return Ok(all),
            Some(_) => {}
            None => return Err(Failure::Failed("the daemon does not say what is in the calendar".into())),
        }
    }
}
