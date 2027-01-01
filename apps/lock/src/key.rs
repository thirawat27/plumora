//! A security key that is plugged in opens the screens when somebody touches it, if it was added in the settings.

use std::thread;
use std::time::{Duration, Instant};

use plumora_base::{Bell, has_token, tokens};

use crate::checker::{Checker, Way, Word};
use crate::lock::Event;

/// How often somebody looks whether one was plugged in.
const LOOKS: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_secs(2);
/// The key itself gives up after a while in which nobody touches it. Sooner it is another reason.
const SOON: Duration = Duration::from_secs(5);
const TRIES: u32 = 5;

#[derive(Default)]
pub struct Key {
    checker: Option<Checker>,
    since: Option<Instant>,
    is_there: bool,
    tries: u32,
    /// It waits until somebody touches it.
    pub waits: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    Again(Duration),
    Unlock,
}

/// Tells when one comes and goes, as long as the program runs. Without one that may open anything there is nothing to do.
pub fn watch(bell: Bell<Event>) {
    if tokens().is_empty() {
        return;
    }
    thread::spawn(move || {
        let mut was = false;
        loop {
            let is = has_token();
            if is != was {
                bell.send(Event::Plugged(is));
                was = is;
            }
            thread::sleep(LOOKS);
        }
    });
}

impl Key {
    pub fn plugged(&mut self, is_there: bool, tell: impl Fn(Word) + Send + 'static) {
        *self = Self { is_there, ..Self::default() };
        self.begin(tell);
    }

    /// Nothing if it has gone meanwhile, or if one waits already.
    pub fn begin(&mut self, tell: impl Fn(Word) + Send + 'static) {
        if self.is_there && self.checker.is_none() {
            self.since = Some(Instant::now());
            self.checker = Checker::begin(Way::Key, tell).ok();
        }
    }

    pub fn hear(&mut self, word: Word) -> Next {
        match word {
            Word::Tells(_) => {
                self.waits = true;
                Next::Nothing
            }
            Word::Fails(_) => Next::Nothing,
            Word::Is(true) => Next::Unlock,
            // It asks for nothing.
            Word::Is(false) | Word::Broken(_) | Word::Asks { .. } => {
                (self.checker, self.waits) = (None, false);
                if self.since.is_some_and(|since| since.elapsed() > SOON) {
                    self.tries = 0;
                }
                self.tries += 1;
                if self.is_there && self.tries <= TRIES { Next::Again(AGAIN) } else { Next::Nothing }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, Next, TRIES};
    use crate::checker::Word;

    #[test]
    fn a_key_that_is_not_known_is_left_alone_after_a_while() {
        let mut key = Key { is_there: true, ..Key::default() };
        let again = (0..10).filter(|_| matches!(key.hear(Word::Is(false)), Next::Again(_))).count();
        assert_eq!(again, TRIES as usize);
        assert!(!key.waits);
    }

    #[test]
    fn it_opens_only_when_it_was_touched() {
        let mut key = Key { is_there: true, ..Key::default() };
        assert_eq!((key.hear(Word::Tells("Touch it".into())), key.waits), (Next::Nothing, true));
        assert_eq!(key.hear(Word::Is(true)), Next::Unlock);
        let mut gone = Key::default();
        assert_eq!(gone.hear(Word::Broken("gone".into())), Next::Nothing, "nobody looks for one that has gone");
    }
}
