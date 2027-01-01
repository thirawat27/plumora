//! Whether the pictures come in time. The window manager says when it has shown one, and with much to blur a slow computer
//! needs long for it.

use std::time::Duration;

/// A picture that takes so long makes movements look like steps: fewer than 20 come in a second.
const LATE: Duration = Duration::from_millis(50);
/// Then the screen was off, or nobody could see it.
const UNSEEN: Duration = Duration::from_millis(1000);
/// Of so many pictures that belong to movements, three quarters have to be late.
const COUNT: u32 = 80;

#[derive(Debug, Default)]
pub(crate) struct Lateness {
    all: u32,
    late: u32,
}

impl Lateness {
    /// Hears how long one took. Says once that the computer is too slow.
    pub(crate) fn hear(&mut self, took: Duration) -> bool {
        if took > UNSEEN {
            return false;
        }
        self.all += 1;
        self.late += u32::from(took > LATE);
        let is_over = self.all == COUNT;
        let is_slow = is_over && self.late * 4 >= COUNT * 3;
        if is_over {
            *self = Self::default();
        }
        is_slow
    }
}

/// Alovira takes a longer time between two pictures for a rest, and goes on as if none had passed.
const REST: Duration = Duration::from_millis(100);

/// How much faster everything has to move for a picture that comes so long after the last one. Otherwise a movement
/// would take many seconds on a slow computer.
pub(crate) fn catching_up(since: Duration) -> f32 {
    if since > REST { since.as_secs_f32() * 60.0 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Lateness;

    fn heard(took: impl Fn(u64) -> u64) -> bool {
        let mut lateness = Lateness::default();
        (0..160).any(|number| lateness.hear(Duration::from_millis(took(number))))
    }

    #[test]
    fn only_a_computer_that_is_always_late_is_slow() {
        assert!(heard(|_| 70));
        assert!(!heard(|_| 33));
        assert!(!heard(|number| if number % 2 == 0 { 90 } else { 20 }), "something else has been at work");
        assert!(!heard(|_| 5000), "the screen was off");
    }
}
