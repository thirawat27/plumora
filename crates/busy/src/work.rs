//! Which processes belong together: a browser has dozens of them, and people know only the browser.

use std::collections::{BTreeMap, HashMap, HashSet};

use plumora_programs::{Program, of_window};

use crate::process::Process;
use crate::reader::{Need, Reading};

/// They run the programs of others, or wait for them.
const RUNNERS: [&str; 16] = [
    "sh", "bash", "dash", "zsh", "fish", "python", "python3", "perl", "node", "java", "env", "bwrap", "flatpak",
    "snap", "gjs", "sudo",
];
/// The parts of the desktop.
const OWN: [&str; 3] = ["plumora", "luminus", "Xwayland"];
/// Those of them that people open and close like any other program.
const OPENED: [&str; 3] = ["plumora-files", "plumora-settings", "plumora-tasks"];
/// Those of them that begin only helpers of their own, such as what writes a video of the screen.
const HELPED: [&str; 1] = ["plumora-cast"];
/// They begin the programs of a person, and are none of these programs themselves.
const FIRST: [&str; 4] = ["systemd", "dbus-daemon", "dbus-broker", "init"];

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Of {
    /// With this id.
    Program(String),
    /// Something of this person that is no program with a name, by what it calls itself.
    Other(String),
    Desktop,
    /// Those of other users, mostly services.
    System,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub of: Of,
    /// Their numbers, the oldest first.
    pub all: Vec<u32>,
    pub need: Need,
}

/// Whether this only runs what somebody has written, in a terminal or behind everything.
pub fn is_runner(name: &str) -> bool {
    RUNNERS.contains(&name)
}

/// All of them, by what they are.
pub fn works(reading: &Reading, programs: &[Program], user: u32) -> Vec<Work> {
    let by_id: HashMap<u32, &Process> = reading.all.iter().map(|(process, _)| (process.id, process)).collect();
    // The names repeat, and there can be hundreds of programs.
    let mut known: HashMap<u32, Option<String>> = HashMap::new();
    for (process, _) in reading.all.iter().filter(|(process, _)| process.user == user) {
        known.insert(process.id, opened(process, programs).or_else(|| program_of(process, programs)));
    }
    let mut works: BTreeMap<Of, Work> = BTreeMap::new();
    for (process, need) in &reading.all {
        let of = whose(process, &by_id, &known, user);
        let work = works.entry(of.clone()).or_insert_with(|| Work { of, all: Vec::new(), need: Need::default() });
        work.all.push(process.id);
        work.need.processor += need.processor;
        work.need.memory += need.memory;
        work.need.disk = (work.need.disk.0 + need.disk.0, work.need.disk.1 + need.disk.1);
    }
    works.into_values().collect()
}

fn whose(process: &Process, by_id: &HashMap<u32, &Process>, known: &HashMap<u32, Option<String>>, user: u32) -> Of {
    if process.user != user {
        return Of::System;
    }
    if OPENED.contains(&base(&process.file))
        && let Some(Some(id)) = known.get(&process.id)
    {
        return Of::Program(id.clone());
    }
    // A key of the desktop can begin with a shell that waits for one of its parts.
    if is_one(process, &OWN) || names(process).iter().any(|name| is_own(name)) {
        return Of::Desktop;
    }
    let (mut at, mut seen) = (process, HashSet::new());
    loop {
        if let Some(Some(id)) = known.get(&at.id) {
            return Of::Program(id.clone());
        }
        // The numbers can have changed while they were read, and then it could go round.
        let above = by_id.get(&at.parent).filter(|above| above.user == user && seen.insert(above.id));
        match above {
            Some(above) if is_one(above, &HELPED) => return Of::Desktop,
            Some(above) if !is_one(above, &OWN) && !is_one(above, &FIRST) => at = above,
            _ => return Of::Other(name(at)),
        }
    }
}

pub fn begins_programs(process: &Process) -> bool {
    is_one(process, &FIRST)
}

fn is_one(process: &Process, names: &[&str]) -> bool {
    is_called(process.name.trim_start_matches(['(', '.']), names)
}

fn is_own(name: &str) -> bool {
    is_called(name, &OWN)
}

fn is_called(name: &str, names: &[&str]) -> bool {
    names.iter().any(|one| name == *one || name.strip_prefix(one).is_some_and(|rest| rest.starts_with('-')))
}

/// A window of the desktop itself, if it is one.
fn opened(process: &Process, programs: &[Program]) -> Option<String> {
    let name = OPENED.into_iter().find(|name| *name == base(&process.file))?;
    of_window(programs, name).map(|program| program.id.clone())
}

fn program_of(process: &Process, programs: &[Program]) -> Option<String> {
    if is_one(process, &OWN) || is_one(process, &FIRST) {
        return None;
    }
    let find = |name: &str| of_window(programs, name).map(|program| program.id.clone());
    if let Some(id) = process.boxed.as_deref().or_else(|| named(&process.group)).and_then(find) {
        return Some(id);
    }
    let names = names(process);
    names.iter().filter(|name| !RUNNERS.contains(name)).find_map(|name| find(name))
}

/// `app-org.a.B-7.scope`, `app-gnome-org.a.B-7.scope`, `app-org.a.B@7.service` or `snap.b.b-7.scope`.
fn named(group: &str) -> Option<&str> {
    let name = group.strip_suffix(".scope").or_else(|| group.strip_suffix(".service"))?;
    if let Some(name) = name.strip_prefix("snap.") {
        return name.split('.').next();
    }
    let name = name.strip_prefix("app-")?;
    let name = name.split_once('@').map_or(name, |(name, _)| name);
    let name =
        name.rsplit_once('-').filter(|(_, end)| end.bytes().all(|it| it.is_ascii_digit())).map_or(name, |it| it.0);
    // Whoever has started it may have put its own name before.
    Some(name.rsplit('-').next().filter(|last| last.contains('.')).unwrap_or(name))
}

/// What it could be called: the file that runs, and what a runner runs.
fn names(process: &Process) -> Vec<&str> {
    let word = |place: usize| process.words.get(place).map(|word| base(word)).unwrap_or_default();
    let mut names = vec![base(&process.file), word(0)];
    if names.iter().any(|name| RUNNERS.contains(name)) {
        let runs = process.words.iter().skip(1).find(|word| !word.starts_with('-'));
        names.extend(runs.and_then(|line| line.split(' ').next()).map(base));
    }
    names.retain(|name| !name.is_empty());
    names
}

/// `/usr/lib/a/a-bin` is `a`, and so is `.a-wrapped`.
fn base(path: &str) -> &str {
    let path = path.strip_suffix(" (deleted)").unwrap_or(path);
    let name = path.rsplit('/').next().unwrap_or(path).trim_start_matches('.');
    let ends = ["-wrapped", "-server", "-bin", ".bin", ".py", ".sh"];
    ends.iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name)
}

fn name(process: &Process) -> String {
    // The kernel cuts long names, and the file has all of it.
    let whole = names(process).into_iter().find(|name| name.starts_with(&process.name));
    whole.unwrap_or(&process.name).to_string()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use plumora_programs::{Folders, Program, installed};

    use super::{Of, base, named, works};
    use crate::process::Process;
    use crate::reader::{Need, Reading};

    fn programs() -> Vec<Program> {
        let data = std::env::temp_dir().join(format!("plumora-busy-{}", std::process::id()));
        let folder = data.join("applications");
        fs::create_dir_all(&folder).unwrap();
        let all = [
            ("org.a.Web", "web %u"),
            ("org.a.Term", "term"),
            ("org.a.Boxed", "flatpak run x"),
            ("plumora-files", "plumora files %F"),
        ];
        for (id, command) in all {
            let text = format!("[Desktop Entry]\nType=Application\nName={id}\nExec={command}\n");
            fs::write(folder.join(format!("{id}.desktop")), text).unwrap();
        }
        let programs = installed(&Folders::new(vec![data.clone()], None), &[]);
        fs::remove_dir_all(data).unwrap();
        assert_eq!(programs.len(), 4);
        programs
    }

    fn process(id: u32, parent: u32, name: &str) -> Process {
        Process { id, parent, user: 5, name: name.into(), file: format!("/usr/bin/{name}"), ..Process::default() }
    }

    #[test]
    fn processes_belong_to_their_programs() {
        let mut boxed = process(30, 1, "strange");
        boxed.boxed = Some("org.a.Boxed".into());
        let mut service = process(40, 1, "service");
        service.user = 0;
        let mut shell = process(12, 3, "sh");
        shell.words = ["sh", "-c", "plumora tasks"].map(String::from).to_vec();
        let all = [
            process(2, 1, "systemd"),
            process(3, 2, "plumora-menu"),
            shell,
            process(4, 3, "web"),
            process(5, 4, "Web Content"),
            process(6, 3, "term"),
            process(7, 6, "bash"),
            process(8, 7, "make"),
            // Started in the terminal, and still a program of its own.
            process(9, 7, "web"),
            process(10, 2, "player"),
            process(11, 10, "helper"),
            boxed,
            service,
            process(50, 3, "plumora-files"),
            // Nobody has installed what it is called.
            process(51, 3, "plumora-tasks"),
            process(52, 3, "plumora-cast"),
            process(53, 52, "gst-launch-1.0"),
        ];
        let need = Need { processor: 0.1, memory: 10, disk: (1, 2) };
        let reading = Reading { all: all.into_iter().map(|process| (process, need)).collect(), ..Reading::default() };
        let is: Vec<_> = works(&reading, &programs(), 5).into_iter().map(|work| (work.of, work.all)).collect();
        let program = |id: &str| Of::Program(id.into());
        let wanted = [
            (program("org.a.Boxed"), vec![30]),
            (program("org.a.Term"), vec![6, 7, 8]),
            (program("org.a.Web"), vec![4, 5, 9]),
            (program("plumora-files"), vec![50]),
            (Of::Other("player".into()), vec![10, 11]),
            (Of::Other("systemd".into()), vec![2]),
            (Of::Desktop, vec![3, 12, 51, 52, 53]),
            (Of::System, vec![40]),
        ];
        assert_eq!(is, wanted);
        let web = &works(&reading, &programs(), 5)[2];
        assert_eq!((web.need.memory, web.need.disk), (30, (3, 6)));
    }

    #[test]
    fn groups_and_files_say_what_it_is() {
        assert_eq!(named("app-org.a.B-7.scope"), Some("org.a.B"));
        assert_eq!(named("app-flatpak-org.a.B-7.scope"), Some("org.a.B"));
        assert_eq!(named("app-gnome-firefox-7.scope"), Some("gnome-firefox"));
        assert_eq!((named("snap.web.web-1.scope"), named("session-1.scope")), (Some("web"), None));
        assert_eq!((base("/a/.web-wrapped"), base("/a/web (deleted)"), base("term-server")), ("web", "web", "term"));
    }
}
