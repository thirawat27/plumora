//! Adds up what every program needs from the login on. It is only in the memory of the computer, until somebody logs out.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use plumora_busy::{Ledger, Of, Reader};
use plumora_link::{Begun, Spender, Spending, Spent, State};
use plumora_programs::{Folders, Program, installed};
use plumora_words::Language;

/// Seldom enough that nobody feels it. Somebody who looks at the numbers asks for newer ones.
const EVERY: Duration = Duration::from_secs(60);
const SOONEST: Duration = Duration::from_secs(2);
/// The other parts of the desktop began a little earlier than this one.
const BEFORE: Duration = Duration::from_secs(20);
/// How long a list of the programs that are installed is good for.
const LIST: Duration = Duration::from_secs(10 * 60);
/// More are not told. Those that have needed the least are missing.
const MOST: usize = 200;

enum Told {
    Look,
    Begun(Vec<Begun>, u32),
}

#[derive(Clone)]
pub struct Spends(Sender<Told>);

impl Spends {
    pub fn start(tell: impl Fn(State) + Send + 'static) -> Self {
        let (says, heard) = channel();
        thread::spawn(move || follow(&heard, &tell));
        Self(says)
    }

    /// Somebody wants to see it.
    pub fn look(&self) {
        let _ = self.0.send(Told::Look);
    }

    /// Those that have begun with the login, measured for so many seconds.
    pub fn begun(&self, all: Vec<Begun>, seconds: u32) {
        let _ = self.0.send(Told::Begun(all, seconds));
    }
}

fn follow(heard: &Receiver<Told>, tell: &dyn Fn(State)) {
    let user = plumora_base::User::own_number();
    let (mut ledger, mut reader) = (Ledger::new(BEFORE), Reader::default());
    let (mut programs, mut read) = (known(), Instant::now());
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().cast_signed();
    let mut spent = Spent { since, ..Spent::default() };
    let mut last: Option<Instant> = None;
    loop {
        if last.is_none_or(|last| last.elapsed() >= SOONEST) {
            if read.elapsed() > LIST {
                (programs, read) = (known(), Instant::now());
            }
            ledger.add(&reader.read(), &programs, user);
            last = Some(Instant::now());
            spent.all = ledger.all().into_iter().take(MOST).map(spending).collect();
        }
        tell(State::Spent(spent.clone()));
        match heard.recv_timeout(EVERY) {
            Ok(Told::Begun(all, seconds)) => (spent.begun, spent.measured) = (all, seconds),
            Ok(Told::Look) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn known() -> Vec<Program> {
    let names = Language::of_session().names();
    installed(&Folders::of_session(), &names.iter().map(String::as_str).collect::<Vec<_>>())
}

fn spending(spent: plumora_busy::Spent) -> Spending {
    let of = match spent.of {
        Of::Program(id) => Spender::Program(id),
        Of::Other(name) => Spender::Other(name),
        Of::Desktop => Spender::Desktop,
        Of::System => Spender::System,
    };
    let (read, written) = spent.disk;
    Spending { of, processor: spent.processor.as_millis() as u64, memory: spent.memory, read, written }
}
