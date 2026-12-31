//! Warmer light in the evening. It belongs to nobody's window, so the program behind all of them does it, in a thread
//! that sleeps until something changes.

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_look::settings::{NIGHT, NIGHT_FROM, NIGHT_UNTIL, NIGHT_WARMTH, Night as When, Settings};
use plumora_look::surface::{DAY, Error, Warmth};
use plumora_look::words;

/// How often it looks at the clock. The computer may have slept, or be somewhere else.
const CLOCK: Duration = Duration::from_secs(60);
/// Nobody likes it when it comes at once.
const STEP: Duration = Duration::from_millis(50);
const KELVINS: u32 = 75;

/// What somebody has chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rule {
    when: When,
    warmth: u32,
    /// The hours at which it begins and ends.
    from: i64,
    until: i64,
}

impl Rule {
    fn of(settings: &Settings) -> Self {
        Self {
            when: settings.get(&NIGHT),
            warmth: u32::try_from(settings.get(&NIGHT_WARMTH)).unwrap_or(DAY),
            from: settings.get(&NIGHT_FROM),
            until: settings.get(&NIGHT_UNTIL),
        }
    }

    fn at(self, hour: i64) -> u32 {
        let is_night = match self.when {
            When::Never => false,
            When::Always => true,
            When::Hours if self.from <= self.until => (self.from..self.until).contains(&hour),
            When::Hours => hour >= self.from || hour < self.until,
        };
        if is_night { self.warmth } else { DAY }
    }
}

#[derive(Default)]
pub struct Night {
    told: Option<Rule>,
    thread: Option<(Sender<Rule>, UnixStream)>,
}

impl Night {
    pub fn follow(&mut self, settings: &Settings) {
        let rule = Rule::of(settings);
        // Most never want it, and then there is no thread.
        if self.told == Some(rule) || self.thread.is_none() && rule.when == When::Never {
            return;
        }
        self.told = Some(rule);
        if self.thread.is_none() {
            let Ok((wakes, wakened)) = UnixStream::pair() else { return };
            let (tells, told) = channel();
            thread::spawn(move || {
                if let Err(error) = keep(&told, wakened) {
                    complain!("plumora-desk: the light for the night: {error}");
                }
            });
            self.thread = Some((tells, wakes));
        }
        if let Some((tells, wakes)) = &mut self.thread
            && (tells.send(rule).is_err() || wakes.write_all(&[1]).is_err())
        {
            // It has ended. The next change tries again.
            self.thread = None;
        }
    }
}

fn keep(told: &Receiver<Rule>, mut wakened: UnixStream) -> Result<(), Error> {
    wakened.set_nonblocking(true)?;
    let mut warmth = Warmth::new()?;
    let Ok(mut rule) = told.recv() else { return Ok(()) };
    let mut now = DAY;
    loop {
        let wanted = rule.at(words::now().hour().into());
        if now != wanted {
            now = if now < wanted { (now + KELVINS).min(wanted) } else { now.saturating_sub(KELVINS).max(wanted) };
            warmth.set(now)?;
        }
        let pause = match rule.when {
            _ if now != wanted => Some(STEP),
            When::Hours => Some(CLOCK),
            When::Never | When::Always => None,
        };
        warmth.wait(pause.map(|pause| Instant::now() + pause), wakened.as_fd())?;
        // Nobody is at the other end any more.
        if matches!(wakened.read(&mut [0; 64]), Ok(0)) {
            return Ok(());
        }
        if let Some(new) = told.try_iter().last() {
            rule = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::Night as When;
    use plumora_look::surface::DAY;

    use super::Rule;

    #[test]
    fn a_night_can_go_over_midnight() {
        let rule = |when, from, until| Rule { when, warmth: 3500, from, until };
        let hours = |rule: Rule| (0..24).filter(|hour| rule.at(*hour) != DAY).collect::<Vec<_>>();
        assert_eq!(hours(rule(When::Hours, 22, 3)), [0, 1, 2, 22, 23]);
        assert_eq!(hours(rule(When::Hours, 1, 3)), [1, 2]);
        assert_eq!(hours(rule(When::Always, 1, 3)).len(), 24);
        assert!(hours(rule(When::Never, 1, 3)).is_empty());
    }
}
