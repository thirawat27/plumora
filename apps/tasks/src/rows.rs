//! What the list shows: the programs or all processes, in the order that somebody wants.

use std::time::Duration;

use plumora_busy::{Look, Need, Of, Process, tenths};
use plumora_look::link::{Begun, Spender, Spending, Spent};
use plumora_look::programs::Program;
use plumora_look::words::{Words, to_say};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    Name,
    #[default]
    Processor,
    Memory,
    Disk,
}

/// Which one it is, also in the next look.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    Program(String),
    Other(String),
    Desktop,
    System,
    /// Its number, and when it began.
    Process(u32, u64),
}

/// Which picture stands before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sign {
    Desktop,
    System,
    /// The icon that is called so.
    Named(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: Key,
    pub name: String,
    pub note: String,
    pub sign: Sign,
    pub need: Need,
    /// How long it has worked since the login. Then what it needs is not that of now, but all of it.
    pub spent: Option<Duration>,
    /// Whether somebody may end it: not the desktop, and not what belongs to others.
    pub can_end: bool,
}

const DESKTOP: &str = to_say("The desktop");
const SYSTEM: &str = to_say("The system");
const COUNT: &str = to_say("{count} processes");

/// What the icon of a program is called.
fn icon(id: &str, program: Option<&Program>) -> String {
    program.map(|it| it.icon.clone()).filter(|icon| !icon.is_empty()).unwrap_or_else(|| id.into())
}

/// One for each program.
pub fn programs(look: &Look, called: &dyn Fn(&str) -> Option<Program>, words: &Words) -> Vec<Row> {
    let of = |work: &plumora_busy::Work| {
        let (key, name, sign) = match &work.of {
            Of::Program(id) => {
                let program = called(id);
                let sign = Sign::Named(icon(id, program.as_ref()));
                (Key::Program(id.clone()), program.map_or_else(|| id.clone(), |program| program.name), sign)
            }
            Of::Other(name) => (Key::Other(name.clone()), name.clone(), Sign::Named(name.clone())),
            Of::Desktop => (Key::Desktop, words.say(DESKTOP).to_string(), Sign::Desktop),
            Of::System => (Key::System, words.say(SYSTEM).to_string(), Sign::System),
        };
        let can_end = !matches!(key, Key::Desktop | Key::System);
        let note = match work.all.len() {
            0 | 1 => String::new(),
            count => words.fill(COUNT, &[("count", &count.to_string())]),
        };
        Row { key, name, note, sign, need: work.need, spent: None, can_end }
    };
    look.works.iter().map(of).collect()
}

/// What each program has needed since the login, and how long it took if it began with it.
pub fn sums(spent: &Spent, called: &dyn Fn(&str) -> Option<Program>, words: &Words) -> Vec<Row> {
    let of = |one: &Spending| {
        let (key, name, sign) = match &one.of {
            Spender::Program(id) => {
                let program = called(id);
                let sign = Sign::Named(icon(id, program.as_ref()));
                (Key::Program(id.clone()), program.map_or_else(|| id.clone(), |program| program.name), sign)
            }
            Spender::Other(name) => (Key::Other(name.clone()), name.clone(), Sign::Named(name.clone())),
            Spender::Desktop => (Key::Desktop, words.say(DESKTOP).to_string(), Sign::Desktop),
            Spender::System => (Key::System, words.say(SYSTEM).to_string(), Sign::System),
        };
        let begun = match &one.of {
            Spender::Program(id) => spent.begun.iter().find(|begun| begun.program == *id),
            _ => None,
        };
        let note = begun.map(|begun| started(begun, words)).unwrap_or_default();
        let time = Duration::from_millis(one.processor);
        let need = Need { processor: time.as_secs_f32(), memory: one.memory, disk: (one.read, one.written) };
        Row { key, name, note, sign, need, spent: Some(time), can_end: false }
    };
    spent.all.iter().map(of).collect()
}

fn started(begun: &Begun, words: &Words) -> String {
    match begun.window {
        Some(window) => {
            let time = long(Duration::from_millis(window), words);
            words.fill("Began with the login, and its window was there after {time}", &[("time", &time)])
        }
        None => words.say("Began with the login").into(),
    }
}

/// `1 h 5 min`, `12 min` or `3.4 s`.
pub fn long(time: Duration, words: &Words) -> String {
    let (seconds, minutes) = (time.as_secs_f32(), time.as_secs() / 60);
    match minutes {
        0 => words.fill("{seconds} s", &[("seconds", &format!("{seconds:.1}"))]),
        1..60 => words.fill("{minutes} min", &[("minutes", &minutes.to_string())]),
        _ => {
            let (hours, minutes) = ((minutes / 60).to_string(), (minutes % 60).to_string());
            words.fill("{hours} h {minutes} min", &[("hours", &hours), ("minutes", &minutes)])
        }
    }
}

/// One for each process of this person, and of others.
pub fn processes(look: &Look, called: &dyn Fn(&str) -> Option<Program>) -> Vec<Row> {
    let whose = |id: u32| look.works.iter().find(|work| work.all.contains(&id)).map(|work| &work.of);
    let of = |(process, need): &(Process, Need)| {
        let of = whose(process.id);
        let sign = match of {
            Some(Of::Program(id)) => Sign::Named(icon(id, called(id).as_ref())),
            Some(Of::Desktop) => Sign::Desktop,
            Some(Of::System) => Sign::System,
            _ => Sign::Named(process.name.clone()),
        };
        let words = process.words.join(" ");
        let note = if words.is_empty() { process.id.to_string() } else { format!("{} · {words}", process.id) };
        Row {
            key: Key::Process(process.id, process.began),
            name: process.name.clone(),
            note,
            sign,
            need: *need,
            spent: None,
            can_end: !matches!(of, None | Some(Of::Desktop | Of::System)),
        }
    };
    look.reading.all.iter().map(of).collect()
}

/// The first are those that need the most, or by their names. Only what was looked for stays.
pub fn arrange(rows: &mut Vec<Row>, order: Order, is_turned: bool, wanted: &str) {
    let wanted = wanted.trim().to_lowercase();
    rows.retain(|row| wanted.is_empty() || [&row.name, &row.note].iter().any(|it| it.to_lowercase().contains(&wanted)));
    let disk = |row: &Row| row.need.disk.0 + row.need.disk.1;
    rows.sort_by(|one, other| {
        let by_name = || one.name.to_lowercase().cmp(&other.name.to_lowercase()).then_with(|| one.key.cmp(&other.key));
        let first = match order {
            Order::Name => by_name(),
            // Less than what is shown does not count, or the list would never rest.
            Order::Processor => tenths(other.need.processor).cmp(&tenths(one.need.processor)),
            Order::Memory => other.need.memory.cmp(&one.need.memory),
            Order::Disk => disk(other).cmp(&disk(one)),
        };
        let first = if is_turned { first.reverse() } else { first };
        first.then_with(|| other.need.memory.cmp(&one.need.memory)).then_with(by_name)
    });
}

/// How the processes of a row are found in a look.
pub fn processes_of<'a>(look: &'a Look, key: &Key) -> Vec<&'a Process> {
    let is_of = |of: &Of| match (of, key) {
        (Of::Program(one), Key::Program(other)) | (Of::Other(one), Key::Other(other)) => one == other,
        _ => false,
    };
    let numbers = look.works.iter().find(|work| is_of(&work.of)).map(|work| work.all.as_slice()).unwrap_or_default();
    let is_it = |process: &&Process| match key {
        Key::Process(id, began) => process.id == *id && process.began == *began,
        _ => numbers.contains(&process.id),
    };
    look.reading.all.iter().map(|(process, _)| process).filter(is_it).collect()
}

#[cfg(test)]
mod tests {
    use plumora_busy::Need;

    use super::{Key, Order, Row, Sign, arrange};

    fn row(name: &str, processor: f32, memory: u64) -> Row {
        let need = Need { processor, memory, disk: (memory, 0) };
        let key = Key::Other(name.into());
        Row { key, name: name.into(), note: String::new(), sign: Sign::Desktop, need, spent: None, can_end: true }
    }

    #[test]
    fn the_busiest_come_first() {
        let all = [row("b", 0.5, 1), row("A", 0.1, 9), row("c", 0.10001, 5)];
        let names = |order, is_turned, wanted: &str| {
            let mut rows = all.to_vec();
            arrange(&mut rows, order, is_turned, wanted);
            rows.into_iter().map(|row| row.name).collect::<String>()
        };
        assert_eq!(names(Order::Processor, false, ""), "bAc");
        assert_eq!((names(Order::Memory, false, ""), names(Order::Memory, true, "")), ("Acb".into(), "bcA".into()));
        assert_eq!((names(Order::Name, false, ""), names(Order::Name, true, "")), ("Abc".into(), "cbA".into()));
        assert_eq!(names(Order::Disk, false, " a"), "A");
    }
}
