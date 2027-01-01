//! The program that reads the screen aloud.

use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::complain;

/// The one that every distribution has.
pub const ORCA: &str = "orca";
/// How often somebody looks whether it still runs, but only while it is wanted.
const LOOK: Duration = Duration::from_secs(2);
/// One that ends sooner than that does so each time.
const SHORT: Duration = Duration::from_secs(20);

enum Event {
    Set(bool),
    End(Sender<()>),
}

pub struct Reader(Sender<Event>);

impl Reader {
    /// `also` are variables that it has to know besides those of this program. `fails` hears why nothing is read.
    pub fn start(program: &'static str, also: Vec<(String, String)>, fails: impl Fn(String) + Send + 'static) -> Self {
        let (says, heard) = channel();
        thread::spawn(move || follow(&heard, &Program { name: program, also }, &fails));
        Self(says)
    }

    pub fn set(&self, is_wanted: bool) {
        let _ = self.0.send(Event::Set(is_wanted));
    }

    /// Before the session ends. It would go on without it.
    pub fn end(&self) {
        let (done, is_done) = channel();
        if self.0.send(Event::End(done)).is_ok() {
            let _ = is_done.recv();
        }
    }
}

struct Program {
    name: &'static str,
    also: Vec<(String, String)>,
}

fn follow(heard: &Receiver<Event>, program: &Program, fails: &dyn Fn(String)) {
    let mut running: Option<(Child, Instant)> = None;
    loop {
        let event = match running {
            Some(_) => heard.recv_timeout(LOOK),
            None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match event {
            Ok(Event::Set(true)) if running.is_none() => running = begin(program, fails),
            Ok(Event::Set(true)) => {}
            Ok(Event::Set(false)) => stop(running.take()),
            Ok(Event::End(done)) => {
                stop(running.take());
                let _ = done.send(());
            }
            Err(RecvTimeoutError::Timeout) => {
                let Some((child, since)) = &mut running else { continue };
                if let Ok(Some(how)) = child.try_wait() {
                    complain!("plumora: {} has ended: {how}", program.name);
                    let is_short = since.elapsed() < SHORT;
                    running = None;
                    if is_short {
                        fails(format!("{} ends as soon as it begins", program.name));
                    } else {
                        // Whoever needs it cannot look for the reason.
                        running = begin(program, fails);
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => return stop(running.take()),
        }
    }
}

fn begin(program: &Program, fails: &dyn Fn(String)) -> Option<(Child, Instant)> {
    // There may be one from before.
    let mut command = Command::new(program.name);
    command.arg("--replace").envs(program.also.iter().cloned());
    // What greetd asks is for the login screen alone.
    command.env_remove("GREETD_SOCK").stdin(Stdio::null()).stdout(Stdio::null());
    command
        .spawn()
        .map_err(|error| fails(format!("{}: {error}", program.name)))
        .ok()
        .map(|child| (child, Instant::now()))
}

fn stop(running: Option<(Child, Instant)>) {
    if let Some((mut child, _)) = running {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::Reader;

    #[test]
    fn somebody_hears_why_nothing_is_read() {
        let (says, heard) = channel();
        let reader = Reader::start("/no/such/reader", Vec::new(), move |why| says.send(why).unwrap());
        reader.set(false);
        reader.set(true);
        let why = heard.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(why.starts_with("/no/such/reader"), "{why}");
        reader.end();
    }
}
