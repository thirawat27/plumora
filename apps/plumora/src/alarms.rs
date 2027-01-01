//! Alarms. They are settings, and the daemon rings them.

use std::io::Write;

use plumora_link::{Act, AlarmAct};
use plumora_settings::{ALARMS, Alarm, Alarms, Kind, TUNES, WEEK, keep_alarm};
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;
use crate::setting::{change, load};

/// Without a day it rings once.
pub fn add(time: &str, words: &[&str]) -> Result<(), Failure> {
    let wrong =
        || Failure::Asked(format!("`{time}` is no time for an alarm: try `7:30`, and then days such as `mon tue`"));
    let (hour, minute) = time
        .split_once(':')
        .and_then(|(hour, minute)| Some((hour.parse().ok()?, minute.parse().ok()?)))
        .ok_or_else(wrong)?;
    let days = words.iter().take_while(|word| WEEK.contains(word)).count();
    let name = words[days..].join(" ");
    let mut alarm = Alarm::at(hour, minute, &name).ok_or_else(wrong)?;
    if days == 0 {
        // The daemon knows whether that is still today.
        return daemon::act(Act::Alarm(AlarmAct::Once { hour, minute, name }));
    }
    for (day, is) in WEEK.iter().zip(&mut alarm.days) {
        *is = words[..days].contains(day);
    }
    let mut all = load()?.get(&ALARMS);
    if !keep_alarm(&mut all, alarm) {
        return Err(Failure::Failed("there are too many alarms".into()));
    }
    write(&all)
}

pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for (place, alarm) in load()?.get(&ALARMS).iter().enumerate() {
        if json {
            let days: Vec<_> = WEEK.iter().zip(alarm.days).filter(|(_, is)| *is).map(|(day, _)| day).collect();
            let date = alarm.date.map(|(year, month, day)| format!("{year:04}-{month:02}-{day:02}"));
            let sound = TUNES.iter().find(|(_, tune)| *tune == alarm.tune).map(|(name, _)| name);
            let time = format!("{:02}:{:02}", alarm.hour, alarm.minute);
            let line = json!({
                "number": place + 1, "time": time, "days": days, "date": date, "sound": sound, "name": alarm.name,
                "on": !alarm.is_off,
            });
            writeln!(out, "{line}")?;
        } else {
            writeln!(out, "{:>3}  {}", place + 1, alarm.write())?;
        }
    }
    Ok(())
}

pub fn forget(number: &str) -> Result<(), Failure> {
    let mut all = load()?.get(&ALARMS);
    let place =
        number.parse::<usize>().ok().and_then(|number| number.checked_sub(1)).filter(|place| *place < all.len());
    let place = place.ok_or_else(|| Failure::Asked(format!("no alarm has the number {number}: `plumora alarms`")))?;
    all.remove(place);
    write(&all)
}

fn write(all: &Vec<Alarm>) -> Result<(), Failure> {
    change(ALARMS.name, &Alarms.write(all).to_string())
}
