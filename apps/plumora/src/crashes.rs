//! The programs that have ended by themselves.

use std::io::Write;

use plumora_link::{Act, Crash, CrashAct, Ended, State, Topic};
use plumora_settings::CRASHES;
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;
use crate::setting::load;

/// The newest first.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let all = all()?;
    for one in &all {
        let time = time(one);
        if json {
            let (signal, code) = match one.how {
                Ended::Signal(number) => (Some(number), None),
                Ended::Code(number) => (None, Some(number)),
            };
            let id = Some(&one.program).filter(|id| !id.is_empty());
            let line = json!({ "number": one.number, "name": one.name, "id": id, "file": one.file,
                "signal": signal, "code": code, "time": one.time, "times": one.times, "ran": one.long,
                "desktop": one.is_part, "record": one.record });
            writeln!(out, "{line}")?;
        } else {
            let times = if one.times > 1 { format!("  ({} times)", one.times) } else { String::new() };
            writeln!(out, "{:>3}  {time}  {}  {}{times}", one.number, one.name, one.how.technical())?;
        }
    }
    if all.is_empty() && !json && !load()?.get(&CRASHES) {
        return Err(Failure::Failed("nothing is kept: `plumora setting crashes.tell on` changes that".into()));
    }
    Ok(())
}

/// All that is known of one, as the settings copy it.
pub fn one(out: &mut impl Write, number: &str) -> Result<(), Failure> {
    let wanted = read(number)?;
    let all = all()?;
    let one = all.iter().find(|one| one.number == wanted).ok_or_else(|| none(number))?;
    write!(out, "{}", one.report(&time(one)))?;
    Ok(())
}

pub fn forget(number: &str) -> Result<(), Failure> {
    let wanted = read(number)?;
    daemon::act(Act::Crash(CrashAct::Forget(wanted)))
}

fn all() -> Result<Vec<Crash>, Failure> {
    let mut talk = daemon::talk()?;
    talk.follow(&[Topic::Crashes])?;
    loop {
        if let State::Crashes(all) = talk.state()? {
            return Ok(all);
        }
    }
}

fn read(number: &str) -> Result<u32, Failure> {
    number.parse().map_err(|_| none(number))
}

fn none(number: &str) -> Failure {
    Failure::Asked(format!("there is none with the number {number}: `plumora crashes` shows all of them"))
}

fn time(one: &Crash) -> String {
    let time = plumora_words::at(one.time);
    time.map(|time| time.strftime("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default()
}
