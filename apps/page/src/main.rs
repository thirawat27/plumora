//! `plumora-page`: a window with which a script asks, and what was answered on its output.

mod wanted;
mod window;

use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::process::ExitCode;

use plumora_base::{Bell, bell, complain};

use wanted::{Kind, Wanted};
use window::{Event, Page};

/// More lines are not read, and no longer ones.
const LINES: usize = 2000;
const LONGEST: u64 = 4000;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let wanted = match Wanted::read(&words) {
        Ok(wanted) => wanted,
        Err(why) => {
            complain!("plumora: {why}");
            return ExitCode::from(2);
        }
    };
    match show(wanted) {
        Ok(Some(answers)) => {
            let mut out = std::io::stdout().lock();
            let written = answers.iter().try_for_each(|answer| writeln!(out, "{answer}"));
            if written.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Ok(None) => ExitCode::FAILURE,
        Err(why) => {
            complain!("plumora: {why}");
            ExitCode::FAILURE
        }
    }
}

/// What was answered, or nothing if somebody did not want to.
fn show(mut wanted: Wanted) -> Result<Option<Vec<String>>, String> {
    if let Kind::Choose { choices, .. } = &mut wanted.kind
        && choices.is_empty()
    {
        *choices = lines().take(LINES).filter(|line| !line.trim().is_empty()).collect();
        if choices.is_empty() {
            return Err("there is nothing to choose from".into());
        }
    }
    let (sender, heard) = bell().map_err(|error| error.to_string())?;
    if matches!(wanted.kind, Kind::Wait) {
        if std::io::stdin().is_terminal() {
            return Err(
                "`wait` reads how far it is from another program, such as `script | plumora page wait Title`".into()
            );
        }
        std::thread::spawn(move || follow(&sender));
    }
    let mut page = Page::new(wanted, heard, asker());
    plumora_look::run(&mut page)?;
    Ok(page.answer())
}

fn lines() -> impl Iterator<Item = String> {
    let mut from = BufReader::new(std::io::stdin());
    std::iter::from_fn(move || {
        let mut line = Vec::new();
        let read = std::io::Read::take(&mut from, LONGEST).read_until(b'\n', &mut line).ok()?;
        (read > 0).then(|| String::from_utf8_lossy(&line).trim_end_matches(['\n', '\r']).to_string())
    })
}

fn follow(bell: &Bell<Event>) {
    for line in lines() {
        if !bell.send(Event::Line(line)) {
            return;
        }
    }
    bell.send(Event::End);
}

/// The name of the program that began this one, so that nobody takes its question for one of the desktop.
fn asker() -> String {
    let name = std::fs::read_to_string(format!("/proc/{}/comm", std::os::unix::process::parent_id()));
    name.map(|name| wanted::shown(&name, 1, 40)).unwrap_or_default()
}
