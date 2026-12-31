//! Timers.

use std::io::Write;
use std::time::{Duration, Instant, SystemTime};

use plumora_link::{Act, State, Talk, Timer, TimerAct, Topic};
use plumora_words::{Language, Words};
use serde_json::json;

use crate::failure::Failure;

/// The daemon tells what it has at once.
const PATIENCE: Duration = Duration::from_secs(5);

/// `name` is what the notice says beside that the time is up. Without one it is how long the timer was.
pub fn begin(long: &str, name: Option<&str>) -> Result<(), Failure> {
    let seconds = plumora_search::while_of(long);
    let seconds =
        seconds.ok_or_else(|| Failure::Asked(format!("`{long}` is no time for a timer: try `10 min` or `1:30`")))?;
    // This is not for the terminal, but for the desktop.
    let words = Words::of(Language::of_session());
    let title = words.say("Time is up").to_string();
    let begin = TimerAct::Begin { seconds, name: name.unwrap_or(long).into(), title };
    act(begin)
}

pub fn stop(number: &str) -> Result<(), Failure> {
    let number = number.parse().map_err(|_| Failure::Asked("a timer has a number: `plumora timers`".into()))?;
    act(TimerAct::Stop(number))
}

pub fn act(does: TimerAct) -> Result<(), Failure> {
    Ok(talk()?.act(Act::Timer(does))?)
}

/// The next one to be over first.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().cast_signed();
    for timer in all(&mut talk()?)? {
        let left = (timer.end - now).max(0);
        if json {
            let Timer { number, name, end } = timer;
            writeln!(out, "{}", json!({ "number": number, "name": name, "end": end, "left": left }))?;
        } else {
            writeln!(out, "{:>5}  {}  {}", timer.number, clock(left), timer.name)?;
        }
    }
    Ok(())
}

/// `1:05:00`
fn clock(seconds: i64) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

fn talk() -> Result<Talk, Failure> {
    let place = plumora_link::socket().map_err(Failure::Failed)?;
    Talk::begin(&place).map_err(|error| Failure::Failed(format!("no desktop answers: {error}")))
}

fn all(talk: &mut Talk) -> Result<Vec<Timer>, Failure> {
    talk.follow(&[Topic::Timers])?;
    let end = Instant::now() + PATIENCE;
    loop {
        match talk.state_until(end)? {
            Some(State::Timers(timers)) => return Ok(timers),
            Some(_) => {}
            None => return Err(Failure::Failed("the daemon does not say which timers run".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn what_is_left_is_written_as_on_a_clock() {
        assert_eq!((clock(65), clock(3725)), ("0:01:05".into(), "1:02:05".into()));
    }
}
