//! What the list shows: the programs or all processes, in the order that somebody wants.

use std::cmp::Ordering;
use std::time::Duration;

use plumora_busy::{Look, Need, Of, Process, State, tenths};
use plumora_look::link::{Begun, Spender, Spending, Spent};
use plumora_look::programs::Program;
use plumora_look::words::{Words, to_say};

use crate::columns::Column;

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
    /// Only of a process.
    pub more: Option<More>,
    /// Only in a tree.
    pub step: Option<Step>,
}

/// What a single process has beside its needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    pub id: u32,
    pub parent: u32,
    pub user: String,
    pub state: State,
    pub nice: i32,
    pub threads: u32,
    pub worked: Duration,
    pub command: String,
    /// Of all the memory, between 0 and 1.
    pub share: f32,
}

/// Where it stands in a tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// For each one above it, from the first on: whether another one comes below it on the same step.
    pub goes_on: Vec<bool>,
    /// How many are below it.
    pub below: usize,
    pub is_open: bool,
    /// It was not looked for, and is only there because something below it was.
    pub is_beside: bool,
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
        Row { key, name, note, sign, need: work.need, spent: None, can_end, more: None, step: None }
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
        Row { key, name, note, sign, need, spent: Some(time), can_end: false, more: None, step: None }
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

/// `3 d 4 h`, `1 h 5 min`, `12 min` or `3.4 s`.
pub fn long(time: Duration, words: &Words) -> String {
    let (seconds, minutes) = (time.as_secs_f32(), time.as_secs() / 60);
    match minutes {
        0 => words.fill("{seconds} s", &[("seconds", &format!("{seconds:.1}"))]),
        1..60 => words.fill("{minutes} min", &[("minutes", &minutes.to_string())]),
        1440.. => {
            let (days, hours) = ((minutes / 1440).to_string(), (minutes / 60 % 24).to_string());
            words.fill("{days} d {hours} h", &[("days", &days), ("hours", &hours)])
        }
        _ => {
            let (hours, minutes) = ((minutes / 60).to_string(), (minutes % 60).to_string());
            words.fill("{hours} h {minutes} min", &[("hours", &hours), ("minutes", &minutes)])
        }
    }
}

/// One for each process of this person, and of others. `user` says how somebody is called.
pub fn processes(look: &Look, called: &dyn Fn(&str) -> Option<Program>, user: &dyn Fn(u32) -> String) -> Vec<Row> {
    let all = look.reading.whole.memory.1.max(1) as f32;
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
        let more = More {
            id: process.id,
            parent: process.parent,
            user: user(process.user),
            state: process.state,
            nice: process.nice,
            threads: process.threads,
            worked: process.worked(),
            command: words,
            share: need.memory as f32 / all,
        };
        Row {
            key: Key::Process(process.id, process.began),
            name: process.name.clone(),
            note,
            sign,
            need: *need,
            spent: None,
            can_end: !matches!(of, None | Some(Of::Desktop | Of::System)),
            more: Some(more),
            step: None,
        }
    };
    look.reading.all.iter().map(of).collect()
}

/// Whether it was looked for.
pub fn is_wanted(row: &Row, wanted: &str) -> bool {
    let wanted = wanted.trim().to_lowercase();
    wanted.is_empty() || [&row.name, &row.note].iter().any(|it| it.to_lowercase().contains(&wanted))
}

/// The first are those that need the most, or by their names. Only what was looked for stays.
pub fn arrange(rows: &mut Vec<Row>, order: (Column, bool), wanted: &str) {
    rows.retain(|row| is_wanted(row, wanted));
    rows.sort_by(|one, other| compare(one, other, order));
}

/// Which one comes first, or the other way round.
pub fn compare(one: &Row, other: &Row, (by, is_turned): (Column, bool)) -> Ordering {
    let disk = |row: &Row| row.need.disk.0 + row.need.disk.1;
    let by_name = || one.name.to_lowercase().cmp(&other.name.to_lowercase()).then_with(|| one.key.cmp(&other.key));
    // Programs have nothing of this, and then the names decide.
    let more = |compare: &dyn Fn(&More, &More) -> Ordering| match (&one.more, &other.more) {
        (Some(one), Some(other)) => compare(one, other),
        _ => Ordering::Equal,
    };
    let first = match by {
        Column::Name => by_name(),
        // Less than what is shown does not count, or the list would never rest.
        Column::Processor => tenths(other.need.processor).cmp(&tenths(one.need.processor)),
        Column::Memory | Column::Share => other.need.memory.cmp(&one.need.memory),
        Column::Disk => disk(other).cmp(&disk(one)),
        Column::Read => other.need.disk.0.cmp(&one.need.disk.0),
        Column::Written => other.need.disk.1.cmp(&one.need.disk.1),
        Column::Id => more(&|one, other| one.id.cmp(&other.id)),
        Column::User => more(&|one, other| one.user.cmp(&other.user)),
        Column::State => more(&|one, other| one.state.cmp(&other.state)),
        Column::Rank => more(&|one, other| one.nice.cmp(&other.nice)),
        Column::Threads => more(&|one, other| other.threads.cmp(&one.threads)),
        Column::Time => more(&|one, other| other.worked.cmp(&one.worked)),
        Column::Command => more(&|one, other| one.command.cmp(&other.command)),
    };
    let first = if is_turned { first.reverse() } else { first };
    first.then_with(|| other.need.memory.cmp(&one.need.memory)).then_with(by_name)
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
    use std::time::Duration;

    use plumora_busy::Need;
    use plumora_look::words::{Language, Words};

    use super::{Key, More, Row, Sign, arrange, long};
    use crate::columns::Column;

    fn row(name: &str, processor: f32, memory: u64) -> Row {
        let need = Need { processor, memory, disk: (memory, 0) };
        let key = Key::Other(name.into());
        Row {
            key,
            name: name.into(),
            note: String::new(),
            sign: Sign::Desktop,
            need,
            spent: None,
            can_end: true,
            more: None,
            step: None,
        }
    }

    #[test]
    fn the_busiest_come_first() {
        let all = [row("b", 0.5, 1), row("A", 0.1, 9), row("c", 0.10001, 5)];
        let names = |order, is_turned, wanted: &str| {
            let mut rows = all.to_vec();
            arrange(&mut rows, (order, is_turned), wanted);
            rows.into_iter().map(|row| row.name).collect::<String>()
        };
        assert_eq!(names(Column::Processor, false, ""), "bAc");
        assert_eq!((names(Column::Memory, false, ""), names(Column::Memory, true, "")), ("Acb".into(), "bcA".into()));
        assert_eq!((names(Column::Name, false, ""), names(Column::Name, true, "")), ("Abc".into(), "cbA".into()));
        assert_eq!(names(Column::Disk, false, " a"), "A");
        // Programs have no number, and then those with the most memory come first.
        assert_eq!(names(Column::Id, false, ""), "Acb");
    }

    #[test]
    fn processes_are_sorted_by_what_they_have() {
        let of = |name: &str, id, nice, threads| {
            let more = More { id, nice, threads, command: format!("/bin/{name}"), ..More::default() };
            Row { more: Some(more), ..row(name, 0.0, 1) }
        };
        let all = [of("a", 30, 0, 2), of("b", 4, 10, 9), of("c", 7, -5, 1)];
        let names = |order| {
            let mut rows = all.to_vec();
            arrange(&mut rows, (order, false), "");
            rows.into_iter().map(|row| row.name).collect::<String>()
        };
        assert_eq!([names(Column::Id), names(Column::Rank), names(Column::Threads)], ["bca", "cab", "bac"]);
        assert_eq!(names(Column::Command), "abc");
    }

    #[test]
    fn long_times_are_short() {
        let words = Words::of(Language::from_locale("C"));
        let is = [(3.44, "3.4 s"), (725.0, "12 min"), (3900.0, "1 h 5 min"), (273_600.0, "3 d 4 h")];
        assert!(is.into_iter().all(|(seconds, text)| long(Duration::from_secs_f32(seconds), &words) == text));
    }
}
