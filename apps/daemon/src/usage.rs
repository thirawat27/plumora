//! How long somebody has looked at the screen today, and when it is time for a break. Nothing of it runs as long as
//! nobody wants it, and what it counts never leaves this computer.

mod count;

use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use std::{fs, io, thread};

use count::{AWAY, Count, Moment};
use plumora_base::{Bell, Heard, bell, complain, write_whole};
use plumora_link::{State, Usage as Used};
use plumora_notices::{Notices, Own};
use plumora_settings::{Settings, USAGE_BREAK, USAGE_COUNT};
use plumora_surface::Idle;

use crate::reminders::Says;

const TICK: Duration = Duration::from_secs(60);
/// The disk can rest in between.
const KEEP: Duration = Duration::from_secs(5 * 60);
/// A window manager that was not there can come.
const AGAIN: Duration = Duration::from_secs(60);
const TAG: &str = "break";

enum Told {
    Ways(Ways),
    /// The program that is used now.
    Using(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ways {
    counts: bool,
    /// In minutes. Never, if it is 0.
    until_break: u32,
}

pub struct Usage(Bell<Told>);

impl Usage {
    pub fn start(
        place: PathBuf,
        notices: Arc<Notices>,
        says: Arc<Says>,
        tell: impl Fn(State) + Send + 'static,
    ) -> io::Result<Self> {
        let (bell, heard) = bell()?;
        tell(State::Usage(None));
        let watch = Watch { place, notices, says, tell, ways: Ways::default(), program: String::new() };
        thread::spawn(move || watch.run(heard));
        Ok(Self(bell))
    }

    pub fn follow(&self, settings: &Settings) {
        let until_break = u32::try_from(settings.get(&USAGE_BREAK)).unwrap_or_default();
        self.0.send(Told::Ways(Ways { counts: settings.get(&USAGE_COUNT), until_break }));
    }

    pub fn using(&self, program: String) {
        self.0.send(Told::Using(program));
    }
}

struct Watch<T> {
    place: PathBuf,
    notices: Arc<Notices>,
    says: Arc<Says>,
    tell: T,
    ways: Ways,
    program: String,
}

impl<T: Fn(State)> Watch<T> {
    fn run(mut self, mut heard: Heard<Told>) {
        let mut has_complained = false;
        loop {
            if self.ways == Ways::default() {
                (self.tell)(State::Usage(None));
                // Nothing wakes the computer up, until somebody wants it.
                if let Err(error) = plumora_base::wait_until(None, &[heard.file()]) {
                    complain!("plumora-daemon: the screen time cannot wait: {error}");
                    thread::sleep(AGAIN);
                }
                self.hear(heard.take());
                continue;
            }
            if let Err(error) = self.count(&mut heard) {
                (self.tell)(State::Usage(None));
                if !std::mem::replace(&mut has_complained, true) {
                    complain!("plumora-daemon: nobody says whether somebody is there, so no time is counted: {error}");
                }
                let _ = plumora_base::wait_until(Some(SystemTime::now() + AGAIN), &[heard.file()]);
                self.hear(heard.take());
            }
        }
    }

    fn hear(&mut self, all: Vec<Told>) {
        for told in all {
            match told {
                Told::Ways(ways) => self.ways = ways,
                Told::Using(program) => self.program = program,
            }
        }
        if !self.ways.counts {
            forget(&self.place);
        }
    }

    /// As long as somebody wants it.
    fn count(&mut self, heard: &mut Heard<Told>) -> Result<(), plumora_surface::Error> {
        let mut idle = Idle::new(AWAY)?;
        let mut count = Count::new(moment());
        if self.ways.counts {
            count.read(&fs::read_to_string(&self.place).unwrap_or_default());
        }
        count.with(&self.program, moment());
        let mut kept = Instant::now();
        let mut last: Option<Option<Used>> = None;
        while self.ways != Ways::default() {
            let usage = self.ways.counts.then(|| count.usage());
            if last.as_ref() != Some(&usage) {
                (self.tell)(State::Usage(usage.clone()));
                last = Some(usage);
            }
            if count.is_long(self.ways.until_break) {
                self.remind();
            }
            // Nobody is there who could look, and the events say when somebody comes.
            let until = (!count.is_away()).then(|| Instant::now() + TICK);
            let events = idle.wait(until, heard.file());
            let before = (self.ways, self.program.clone());
            self.hear(heard.take());
            let mut has_rested = count.go_on(moment());
            for is_away in events.inspect_err(|_| self.keep(&count))? {
                if is_away {
                    count.leave(moment());
                } else {
                    has_rested |= count.come(moment());
                }
            }
            if has_rested {
                self.notices.take_back(TAG);
            }
            if before.1 != self.program {
                count.with(&self.program, moment());
            }
            if before.0.counts != self.ways.counts {
                count.forget();
            } else if count.is_away() || kept.elapsed() >= KEEP {
                kept = Instant::now();
                self.keep(&count);
            }
        }
        Ok(())
    }

    fn keep(&self, count: &Count) {
        if !self.ways.counts {
            return;
        }
        // Nobody else can read it, and it stays so when it is written again.
        let made = self
            .place
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::OpenOptions::new().append(true).create(true).mode(0o600).open(&self.place));
        if let Err(error) = made.and_then(|_| write_whole(&self.place, count.write().as_bytes())) {
            complain!("plumora-daemon: {}: {error}", self.place.display());
        }
    }

    fn remind(&self) {
        let (words, minutes) = (&self.says.words, self.ways.until_break.to_string());
        let text = words.fill(
            "You have used the computer for {minutes} min. Look at something far away, and walk a little.",
            &[("minutes", &minutes)],
        );
        self.notices.ring(Own {
            tag: TAG.into(),
            title: words.say("Time for a break").into(),
            text,
            icon: "health".into(),
            ..Own::default()
        });
    }
}

fn moment() -> Moment {
    Moment { used: Instant::now(), whole: SystemTime::now(), day: plumora_words::now().date() }
}

fn forget(place: &Path) {
    match fs::remove_file(place) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            complain!("plumora-daemon: {}: {error}", place.display());
        }
        _ => {}
    }
}
