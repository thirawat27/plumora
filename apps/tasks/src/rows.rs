//! What the list shows: the programs or all processes, in the order that somebody wants.

use plumora_busy::{Look, Need, Of, Process, tenths};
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

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: Key,
    pub name: String,
    pub note: String,
    /// What its icon is called.
    pub icon: String,
    pub need: Need,
    /// Whether somebody may end it: not the desktop, and not what belongs to others.
    pub can_end: bool,
}

const DESKTOP: &str = to_say("The desktop");
const SYSTEM: &str = to_say("The system");
const COUNT: &str = to_say("{count} processes");

/// One for each program.
pub fn programs(look: &Look, called: &dyn Fn(&str) -> Option<Program>, words: &Words) -> Vec<Row> {
    let of = |work: &plumora_busy::Work| {
        let (key, name, icon) = match &work.of {
            Of::Program(id) => {
                let program = called(id);
                let icon = program.as_ref().map(|it| it.icon.clone()).filter(|icon| !icon.is_empty());
                let name = program.map_or_else(|| id.clone(), |program| program.name);
                (Key::Program(id.clone()), name, icon.unwrap_or_else(|| id.clone()))
            }
            Of::Other(name) => (Key::Other(name.clone()), name.clone(), name.clone()),
            Of::Desktop => (Key::Desktop, words.say(DESKTOP).to_string(), String::new()),
            Of::System => (Key::System, words.say(SYSTEM).to_string(), String::new()),
        };
        let can_end = !matches!(key, Key::Desktop | Key::System);
        let note = match work.all.len() {
            0 | 1 => String::new(),
            count => words.fill(COUNT, &[("count", &count.to_string())]),
        };
        Row { key, name, note, icon, need: work.need, can_end }
    };
    look.works.iter().map(of).collect()
}

/// One for each process of this person, and of others.
pub fn processes(look: &Look) -> Vec<Row> {
    let whose = |id: u32| look.works.iter().find(|work| work.all.contains(&id)).map(|work| &work.of);
    let of = |(process, need): &(Process, Need)| {
        let of = whose(process.id);
        let icon = match of {
            Some(Of::Program(id)) => id.clone(),
            // Drawings that every theme has.
            Some(Of::Desktop) => "video-display".into(),
            Some(Of::System) => "computer".into(),
            _ => process.name.clone(),
        };
        let words = process.words.join(" ");
        let note = if words.is_empty() { process.id.to_string() } else { format!("{} · {words}", process.id) };
        Row {
            key: Key::Process(process.id, process.began),
            name: process.name.clone(),
            note,
            icon,
            need: *need,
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

    use super::{Key, Order, Row, arrange};

    fn row(name: &str, processor: f32, memory: u64) -> Row {
        let need = Need { processor, memory, disk: (memory, 0) };
        let key = Key::Other(name.into());
        Row { key, name: name.into(), note: String::new(), icon: String::new(), need, can_end: true }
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
