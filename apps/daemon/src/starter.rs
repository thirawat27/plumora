//! Starts programs for those who do not stay long enough to hear what becomes of them, such as the command. Those of the
//! login are measured.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_busy::{Ledger, Of, Reader};
use plumora_link::Begun;
use plumora_programs::{Defaults, Folders, Program, Role, Start, installed, of_window, startup};
use plumora_surface::Opened;
use plumora_words::Language;

use crate::spent::Spends;

/// How long they are watched while they begin, and how often.
const LONG: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_secs(3);
/// A window that comes later is one that somebody has asked for.
const WINDOW: Duration = Duration::from_secs(60);

/// By its id, or by a word for what it does.
pub fn start(name: &str) -> Result<(), String> {
    let (folders, languages) = (Folders::of_session(), Language::of_session().names());
    let all = installed(&folders, &languages.iter().map(String::as_str).collect::<Vec<_>>());
    let known = all.iter().find(|program| program.id == name);
    let defaults = Defaults::read(&folders);
    let program = known.or_else(|| defaults.of(Role::called(name)?, &all));
    let program = program.ok_or_else(|| format!("no program is called {name}"))?;
    program.start(&Start::default()).map_err(|error| error.to_string())
}

/// All that belongs to the login. One that does not start does not hold up the others.
pub fn begin(spends: &Spends) {
    static IS_MEASURED: AtomicBool = AtomicBool::new(false);
    let spends = spends.clone();
    thread::spawn(move || {
        let languages = Language::of_session().names();
        let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
        let all = startup(&Folders::of_session(), &languages);
        let all: Vec<Program> = all.into_iter().filter(|one| one.is_on).map(|one| one.program).collect();
        // Somebody can start them once more. Then most are there already, and that says nothing.
        let opened = (!all.is_empty() && !IS_MEASURED.swap(true, Ordering::Relaxed)).then(Opened::new);
        let first = Instant::now();
        let mut begun = Vec::with_capacity(all.len());
        for program in all {
            let time = Instant::now();
            match program.start_seen(&Start::default()) {
                Ok(processes) => begun.push((program, processes, time)),
                Err(error) => complain!("plumora-daemon: {error}"),
            }
        }
        match opened {
            None => {}
            Some(Ok(opened)) => measure(opened, begun, first, &spends),
            Some(Err(error)) => complain!("plumora-daemon: the programs of the login are not measured: {error}"),
        }
    });
}

fn measure(mut opened: Opened, begun: Vec<(Program, Vec<u32>, Instant)>, first: Instant, spends: &Spends) {
    let user = plumora_base::User::own_number();
    let (mut ledger, mut reader) = (Ledger::new(first.elapsed()), Reader::default());
    let (mut programs, mut times) = (Vec::new(), Vec::new());
    for (program, processes, time) in begun {
        processes.iter().for_each(|process| ledger.know(*process, &program.id));
        programs.push(program);
        times.push(time);
    }
    let mut windows: Vec<Option<Duration>> = vec![None; programs.len()];
    let (mut next, mut is_told) = (first + EVERY, false);
    while first.elapsed() < WINDOW && (!is_told || windows.iter().any(Option::is_none)) {
        let until = if is_told { first + WINDOW } else { next };
        let names = match opened.wait(until) {
            Ok(names) => names,
            Err(error) => return complain!("plumora-daemon: the programs of the login are not measured: {error}"),
        };
        let has_come = !names.is_empty();
        for name in names {
            let place = of_window(&programs, &name).and_then(|it| programs.iter().position(|one| one.id == it.id));
            if let Some(place) = place {
                windows[place].get_or_insert_with(|| times[place].elapsed());
            }
        }
        if !is_told && Instant::now() >= next {
            ledger.add(&reader.read(), &programs, user);
            next += EVERY;
            is_told = first.elapsed() >= LONG;
        } else if !(is_told && has_come) {
            continue;
        }
        if is_told {
            spends.begun(result(&programs, &windows, &ledger), LONG.as_secs() as u32);
        }
    }
}

fn result(programs: &[Program], windows: &[Option<Duration>], ledger: &Ledger) -> Vec<Begun> {
    let spent = ledger.all();
    let of = |(program, window): (&Program, &Option<Duration>)| {
        let id = Of::Program(program.id.clone());
        let processor = spent.iter().find(|spent| spent.of == id).map(|spent| spent.processor).unwrap_or_default();
        let millis = |time: Duration| time.as_millis() as u64;
        let (program, name) = (program.id.clone(), program.name.clone());
        Begun { program, name, window: window.map(millis), processor: millis(processor) }
    };
    programs.iter().zip(windows).map(of).collect()
}
