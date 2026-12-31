//! What runs, and what each program needs.

use std::io::Write;
use std::thread;
use std::time::Duration;

use plumora_busy::{Of, Reader, Work, works};
use plumora_files::shown;
use plumora_programs::{Folders, installed};
use plumora_words::Language;
use serde_json::json;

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
