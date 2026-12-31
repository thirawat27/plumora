//! Takes away what is old, if somebody has chosen that.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_files::{Places, Rules, clean, old};

/// Nothing goes at once: whoever has just chosen it can still see what it would be, and take it back.
const FIRST: Duration = Duration::from_secs(60 * 60);
const AGAIN: Duration = Duration::from_secs(12 * 60 * 60);

pub struct Cleaner(Sender<Rules>);

impl Cleaner {
    pub fn start() -> Self {
        let (says, heard) = channel();
        thread::spawn(move || follow(&heard, FIRST, AGAIN, &|rules| run(rules)));
        Self(says)
    }

    pub fn set(&self, rules: Rules) {
        let _ = self.0.send(rules);
    }
}

fn follow(heard: &Receiver<Rules>, first: Duration, again: Duration, run: &dyn Fn(Rules)) {
    let (mut rules, mut wait) = (Rules::default(), first);
    loop {
        let changed = match rules == Rules::default() {
            // Nothing wakes the computer up as long as nobody wants it.
            true => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            false => heard.recv_timeout(wait),
        };
        match changed {
            Ok(changed) if changed != rules => (rules, wait) = (changed, first),
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {
                run(rules);
                wait = again;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn run(rules: Rules) {
    let places = Places::own();
    for (path, error) in clean(&old(rules, &places), &places) {
        complain!("plumora-daemon: {} is old, but stays: {error}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use plumora_files::Rules;

    use super::follow;

    #[test]
    fn it_cleans_after_a_while_and_not_at_once() {
        let (says, heard) = channel();
        let ran = Mutex::new(Vec::new());
        let ran = &ran;
        let short = Duration::from_millis(300);
        thread::scope(|scope| {
            scope.spawn(move || {
                follow(&heard, short, Duration::from_secs(60), &|rules| ran.lock().unwrap().push(rules))
            });
            let rules = |trash| Rules { trash, ..Rules::default() };
            says.send(rules(1)).unwrap();
            thread::sleep(short / 3);
            says.send(rules(0)).unwrap();
            thread::sleep(short * 2);
            assert!(ran.lock().unwrap().is_empty());
            says.send(rules(2)).unwrap();
            thread::sleep(short * 3);
            assert_eq!(*ran.lock().unwrap(), [rules(2)]);
            drop(says);
        });
    }
}
