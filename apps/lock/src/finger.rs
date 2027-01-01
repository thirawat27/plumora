//! A finger opens the screens as long as they are locked, and not only in the first seconds as at the login. Another
//! checker waits for it, so that nobody who types a password has to wait for the reader.

use std::time::{Duration, Instant};

use crate::checker::{Checker, Way, Word};

/// Who has waited so long had a reader.
const LONG: Duration = Duration::from_secs(10);
/// A reader can be away for a moment, such as when the computer wakes up.
const TRIES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Waits,
    /// It was another one, and the next may be right.
    Wrong,
    /// There were too many. Only the password opens it now.
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// After this time.
    Again(Duration),
    Unlock,
}

#[derive(Default)]
pub struct Finger {
    checker: Option<Checker>,
    since: Option<Instant>,
    tries: u32,
    /// Nothing without a reader.
    pub stand: Option<Stand>,
}

impl Finger {
    pub fn begin(&mut self, tell: impl Fn(Word) + Send + 'static) {
        self.since = Some(Instant::now());
        // Without it the password still opens the screens.
        self.checker = Checker::begin(Way::Finger, tell).ok();
    }

    pub fn hear(&mut self, word: Word) -> Next {
        match word {
            Word::Tells(_) => {
                self.stand.get_or_insert(Stand::Waits);
                Next::Nothing
            }
            Word::Fails(_) => {
                self.stand = Some(Stand::Wrong);
                Next::Nothing
            }
            Word::Is(true) => Next::Unlock,
            Word::Is(false) => {
                (self.checker, self.stand) = (None, self.stand.map(|_| Stand::Over));
                Next::Nothing
            }
            // It asks for nothing.
            Word::Broken(_) | Word::Asks { .. } => {
                (self.checker, self.stand) = (None, None);
                if self.since.is_some_and(|since| since.elapsed() > LONG) {
                    self.tries = 0;
                }
                self.tries += 1;
                if self.tries > TRIES { Next::Nothing } else { Next::Again(Duration::from_secs(2) * self.tries) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Finger, Next, Stand, TRIES};
    use crate::checker::Word;

    #[test]
    fn only_the_password_opens_it_after_too_many_fingers() {
        let mut finger = Finger::default();
        assert_eq!((finger.hear(Word::Tells("Lay it".into())), finger.stand), (Next::Nothing, Some(Stand::Waits)));
        assert_eq!((finger.hear(Word::Fails("No".into())), finger.stand), (Next::Nothing, Some(Stand::Wrong)));
        finger.hear(Word::Tells("Lay it".into()));
        assert_eq!(finger.stand, Some(Stand::Wrong), "it still says why it asks again");
        assert_eq!((finger.hear(Word::Is(false)), finger.stand), (Next::Nothing, Some(Stand::Over)));
        assert_eq!(finger.hear(Word::Is(true)), Next::Unlock);
    }

    #[test]
    fn a_reader_that_is_away_is_looked_for_a_few_times() {
        let mut finger = Finger::default();
        let again = (0..10).filter(|_| matches!(finger.hear(Word::Broken("gone".into())), Next::Again(_))).count();
        assert_eq!((again, finger.stand), (TRIES as usize, None));
        assert_eq!((finger.hear(Word::Is(false)), finger.stand), (Next::Nothing, None), "it has no reader");
    }
}
