//! What runs, and what each program needs.

use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};

use plumora_busy::{Flow, Of, Place, Reader, Sensors, Work, works};
use plumora_files::shown;
use plumora_link::{Act, Spender, Spent, State, Topic};
use plumora_programs::{Folders, installed};
use plumora_words::Language;
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;

/// What happens in this time says how busy they are.
const LOOK: Duration = Duration::from_secs(1);

/// The busiest first.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let names = Language::of_session().names();
    let programs = installed(&Folders::of_session(), &names.iter().map(String::as_str).collect::<Vec<_>>());
    let mut reader = Reader::default();
    reader.read();
    thread::sleep(LOOK);
    let mut all = works(&reader.read(), &programs, plumora_base::User::own_number());
    all.sort_by(|one, other| {
        let by_memory = || other.need.memory.cmp(&one.need.memory);
        other.need.processor.total_cmp(&one.need.processor).then_with(by_memory)
    });
    for work in all {
        let name = match &work.of {
            Of::Program(id) => programs.iter().find(|program| program.id == *id).map_or(id, |program| &program.name),
            Of::Other(name) => name,
            Of::Desktop => "the desktop",
            Of::System => "the system",
        };
        line(out, &work, name, json)?;
    }
    Ok(())
}

/// What the programs have needed since the login, those first that have worked the most.
pub fn sums(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let names = Language::of_session().names();
    let programs = installed(&Folders::of_session(), &names.iter().map(String::as_str).collect::<Vec<_>>());
    for one in spent()?.all {
        let id = if let Spender::Program(id) = &one.of { Some(id) } else { None };
        let name = match &one.of {
            Spender::Program(id) => programs.iter().find(|it| it.id == *id).map_or(id, |program| &program.name),
            Spender::Other(name) => name,
            Spender::Desktop => "the desktop",
            Spender::System => "the system",
        };
        let seconds = one.processor as f64 / 1000.0;
        if json {
            let line = json!({ "name": name, "id": id, "processor": seconds, "memory": one.memory,
                "read": one.read, "written": one.written });
            writeln!(out, "{line}")?;
        } else {
            let (memory, disk) = (shown(one.memory), shown(one.read + one.written));
            writeln!(out, "{seconds:>9.1} s  {memory:>8}  {disk:>8}  {name}")?;
        }
    }
    Ok(())
}

/// How long the programs of the login took until they were there.
pub fn login(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for one in spent()?.begun {
        let (window, processor) = (one.window.map(|window| window as f64 / 1000.0), one.processor as f64 / 1000.0);
        if json {
            let line = json!({ "name": one.name, "id": one.program, "window": window, "processor": processor });
            writeln!(out, "{line}")?;
        } else {
            let window = window.map_or_else(|| "no window".into(), |window| format!("{window:.1} s"));
            writeln!(out, "{window:>9}  {processor:>6.1} s  {}", one.name)?;
        }
    }
    Ok(())
}

/// What the computer tells of its warmth, its fans and its watts. Nothing where it tells nothing.
pub fn sensors(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let mut sensors = Sensors::default();
    sensors.read();
    // The processor only counts, and the difference says how much it is.
    thread::sleep(LOOK);
    let sensed = sensors.read();
    let mut line = |of: &str, name: &str, value: f32, unit: &str| {
        if json {
            let line = json!({ "of": of, "name": name, "value": (value * 10.0).round() / 10.0, "unit": unit });
            return writeln!(out, "{line}");
        }
        let value = if unit == "W" { format!("{value:.1}") } else { format!("{value:.0}") };
        let text = format!("{value:>6} {unit:<4}  {of}  {name}");
        writeln!(out, "{}", text.trim_end())
    };
    for heat in &sensed.heats {
        line(called(heat.place), &heat.name, heat.degrees, "°C")?;
    }
    for fan in &sensed.fans {
        line(called(fan.place), &fan.name, fan.turns as f32, "rpm")?;
    }
    for watts in &sensed.watts {
        let of = match watts.flow {
            Flow::Of(place) => called(place),
            Flow::FromBattery => "out of the battery",
            Flow::IntoBattery => "into the battery",
        };
        line(of, &watts.name, watts.watts, "W")?;
    }
    if sensed.is_closed && !json {
        writeln!(out, "how much the processor needs is told only to administrators")?;
    }
    Ok(())
}

const fn called(place: Place) -> &'static str {
    match place {
        Place::Processor => "processor",
        Place::Graphics => "graphics",
        Place::Disk => "disk",
        Place::Wireless => "wi-fi",
        Place::Battery => "battery",
        Place::Board => "mainboard",
        Place::Other => "other",
    }
}

/// The daemon looks once more before it answers.
fn spent() -> Result<Spent, Failure> {
    let mut talk = daemon::talk()?;
    talk.act(Act::Spend)?;
    talk.follow(&[Topic::Spent])?;
    let (end, mut last) = (Instant::now() + Duration::from_millis(400), Spent::default());
    // What it knows already may come first.
    let mut known = 0;
    while let Some(state) = talk.state_until(end)? {
        if let State::Spent(spent) = state {
            (last, known) = (spent, known + 1);
            if known == 2 {
                break;
            }
        }
    }
    Ok(last)
}

fn line(out: &mut impl Write, work: &Work, name: &str, json: bool) -> std::io::Result<()> {
    let part = work.need.processor * 100.0;
    if json {
        let id = if let Of::Program(id) = &work.of { Some(id) } else { None };
        let (read, written) = work.need.disk;
        let line = json!({ "name": name, "id": id, "processor": (part * 10.0).round() / 10.0,
            "memory": work.need.memory, "read": read, "written": written, "processes": work.all });
        return writeln!(out, "{line}");
    }
    writeln!(out, "{part:>5.1}%  {:>8}  {name}", shown(work.need.memory))
}
