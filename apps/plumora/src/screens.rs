//! The screens: what each of them shows now, and how somebody wants it. The page of the settings writes the same lines.

mod places;

use std::io::{self, IsTerminal, Write};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use plumora_link::Act;
use plumora_settings::{Kind, SCREENS};
use plumora_surface::{Mode, Monitor, fastest, lines, monitors, whole};
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;
use crate::setting;

/// How long somebody has to say that they still see something.
const TRIAL: u32 = 15;
/// For each quarter.
const TURNS: [&str; 4] = ["usual", "left", "upside-down", "right"];

fn all() -> Result<Vec<Monitor>, Failure> {
    let all = monitors().map_err(|error| Failure::Failed(format!("the screens cannot be seen: {error}")))?;
    if all.is_empty() { Err(Failure::Failed("there is no screen".into())) } else { Ok(all) }
}

pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for monitor in all()? {
        if json { writeln!(out, "{}", as_json(&monitor))? } else { writeln!(out, "{}", told(&monitor))? }
    }
    Ok(())
}

/// This one, with all that it can show.
pub fn one(out: &mut impl Write, name: &str, json: bool) -> Result<(), Failure> {
    let all = all()?;
    let monitor = &all[place_of(&all, name)?];
    if json {
        return Ok(writeln!(out, "{}", as_json(monitor))?);
    }
    writeln!(out, "{}", told(monitor))?;
    for mode in &monitor.modes {
        writeln!(out, "  {}{}", size(*mode), if mode.is_best { "  best" } else { "" })?;
    }
    Ok(())
}

pub fn change(out: &mut impl Write, name: &str, how: &[&str]) -> Result<(), Failure> {
    let all = all()?;
    let new = changed(&all, name, how)?;
    if new == all {
        return Ok(());
    }
    let word = SCREENS.kind.write(&lines(setting::load()?.get(&SCREENS), &new)).to_string();
    if !io::stdin().is_terminal() {
        return setting::change(SCREENS.name, &word);
    }
    daemon::act(Act::Try { name: SCREENS.name.into(), word, seconds: TRIAL })?;
    writeln!(out, "Can you see everything? Press Enter to keep it. Otherwise it goes back in {TRIAL} seconds.")?;
    if is_answered() {
        return daemon::act(Act::Keep);
    }
    Err(Failure::Failed("nobody has kept it, so it goes back".into()))
}

/// Whether Enter comes in time. One that comes too late is not read by anybody.
fn is_answered() -> bool {
    let (said, heard) = mpsc::channel();
    thread::spawn(move || {
        let count = io::stdin().read_line(&mut String::new());
        let _ = said.send(count.is_ok_and(|count| count > 0));
    });
    heard.recv_timeout(Duration::from_secs(u64::from(TRIAL) - 1)).unwrap_or(false)
}

fn place_of(all: &[Monitor], name: &str) -> Result<usize, Failure> {
    all.iter().position(|monitor| monitor.name.eq_ignore_ascii_case(name)).ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|monitor| monitor.name.as_str()).collect();
        Failure::Asked(format!("there is no screen {name}, but {}", names.join(", ")))
    })
}

/// How all of them shall be.
fn changed(all: &[Monitor], name: &str, how: &[&str]) -> Result<Vec<Monitor>, Failure> {
    let place = place_of(all, name)?;
    let asked = |why: String| Err(Failure::Asked(why));
    let monitor = &all[place];
    let mut wanted = monitor.clone();
    match how {
        ["on"] => wanted.is_on = true,
        ["off"] => {
            if monitor.is_on && all.iter().filter(|monitor| monitor.is_on).count() < 2 {
                return asked(format!("{} is the only screen that is on, and stays so", monitor.name));
            }
            wanted.is_on = false;
        }
        _ if !monitor.is_on => return asked(format!("{0} is off: `plumora screens {0} on`", monitor.name)),
        ["size", size] => wanted.mode = Some(mode(monitor, size)?),
        ["scale", scale] => {
            let Some(scale) = scale.parse().ok().filter(|scale| (1.0..=4.0).contains(scale)) else {
                return asked("the scale is a number from 1 to 4, such as 1.5".into());
            };
            wanted.scale = scale;
        }
        ["turn", way] => match TURNS.iter().position(|turn| turn == way) {
            Some(turns) => wanted.turns = turns as u8,
            None => return asked("a screen turns left, right, upside-down or usual".into()),
        },
        ["place", side, other] => {
            let other = place_of(all, other)?;
            let Some(side) = places::Side::of(side) else {
                return asked("a screen has its place left-of, right-of, above or below another one".into());
            };
            if other == place || !all[other].is_on {
                return asked("the other one has to be another screen that is on".into());
            }
            return Ok(places::beside(all, place, side, other));
        }
        _ => {
            return asked(
                "a screen can be on, off, size 1920x1080@60, scale 1.5, turn left or place right-of another one".into(),
            );
        }
    }
    Ok(places::with(all, place, wanted))
}

/// `1920x1080`, `1920x1080@60` or `best`.
fn mode(monitor: &Monitor, word: &str) -> Result<usize, Failure> {
    let number = |text: &str| text.parse::<u32>().ok();
    let (size, rate) = word.split_once('@').map_or((word, None), |(size, rate)| (size, Some(rate)));
    let found = if word == "best" {
        monitor.modes.iter().position(|mode| mode.is_best)
    } else {
        let size = size.split_once('x').and_then(|(wide, high)| Some((number(wide)?, number(high)?)));
        size.and_then(|size| match rate {
            None => fastest(&monitor.modes, size),
            Some(rate) => {
                let rate = number(rate)?;
                monitor.modes.iter().position(|mode| mode.size == size && whole(mode.rate) == rate)
            }
        })
    };
    found.ok_or_else(|| {
        let name = &monitor.name;
        Failure::Asked(format!("{name} has no size {word}: `plumora screens {name}` shows all of them"))
    })
}

fn size(mode: Mode) -> String {
    let (wide, high) = mode.size;
    // A screen that exists only in a program has no rate.
    if mode.rate > 0 { format!("{wide}x{high}@{}", whole(mode.rate)) } else { format!("{wide}x{high}") }
}

/// `DP-1  on  2560x1440@144  scale 1.5  turn usual  place 0,0  Dell U2723`
fn told(monitor: &Monitor) -> String {
    let Monitor { name, about, .. } = monitor;
    let mut parts = vec![name.clone()];
    if monitor.is_on {
        parts.push("on".into());
        parts.extend(monitor.mode.map(|mode| size(monitor.modes[mode])));
        parts.push(format!("scale {}", monitor.scale));
        parts.push(format!("turn {}", TURNS[usize::from(monitor.turns % 4)]));
        parts.push(format!("place {},{}", monitor.place.0, monitor.place.1));
    } else {
        parts.push("off".into());
    }
    parts.extend(Some(about.clone()).filter(|about| !about.is_empty()));
    parts.join("  ")
}

fn as_json(monitor: &Monitor) -> serde_json::Value {
    let now = monitor.mode.filter(|_| monitor.is_on).map(|mode| monitor.modes[mode]);
    let sizes: Vec<String> = monitor.modes.iter().map(|mode| size(*mode)).collect();
    json!({
        "name": monitor.name,
        "about": monitor.about,
        "on": monitor.is_on,
        "size": now.map(|mode| [mode.size.0, mode.size.1]),
        "rate": now.map(|mode| f64::from(mode.rate) / 1000.0),
        "scale": monitor.scale,
        "turn": TURNS[usize::from(monitor.turns % 4)],
        "place": [monitor.place.0, monitor.place.1],
        "sizes": sizes,
    })
}

#[cfg(test)]
#[path = "screens/tests.rs"]
mod tests;
