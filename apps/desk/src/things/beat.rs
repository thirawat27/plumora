//! Looks how busy the computer is, in a thread of its own. It only looks again after somebody has drawn what it has said:
//! below a window that fills the screen nobody draws, and then it sleeps.

use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use plumora_base::{Bell, Heard, bell, complain};
use plumora_busy::{Beat, Pulse};

const PAUSE: Duration = Duration::from_secs(2);
/// The first look says nothing about the processor, so the second one comes soon.
const SOON: Duration = Duration::from_millis(300);
/// What changes less than this looks the same: two of a hundred.
const LEAST: f32 = 0.02;

pub struct Beats {
    asks: Sender<()>,
    heard: Heard<Beat>,
    /// Somebody was asked, and has not said anything yet.
    waits: bool,
    pub last: Option<Beat>,
}

impl Beats {
    /// Ends when it is dropped. The disk is the one with this folder.
    pub fn new(folder: PathBuf) -> Option<Self> {
        let told = |error| complain!("plumora-desk: nobody can see how busy the computer is: {error}");
        let (ring, heard) = bell().map_err(told).ok()?;
        let (asks, asked) = channel();
        let look = move || follow(&asked, &ring, Pulse::new(folder));
        thread::Builder::new().name("beat".into()).spawn(look).map_err(told).ok()?;
        Some(Self { asks, heard, waits: false, last: None })
    }

    /// What was said last is on the screen now.
    pub fn go_on(&mut self) {
        if !self.waits {
            self.waits = self.asks.send(()).is_ok();
        }
    }

    pub fn bell(&self) -> BorrowedFd<'_> {
        self.heard.file()
    }

    /// Whether something is new.
    pub fn listen(&mut self) -> bool {
        let Some(beat) = self.heard.take().pop() else { return false };
        (self.last, self.waits) = (Some(beat), false);
        true
    }
}

fn follow(asked: &Receiver<()>, ring: &Bell<Beat>, mut pulse: Pulse) {
    let mut told = pulse.read();
    let mut pause = SOON;
    while asked.recv().is_ok() {
        loop {
            // Nobody asks twice, so this only ends early when nobody is there any more.
            if asked.recv_timeout(pause) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            pause = PAUSE;
            let beat = pulse.read();
            if looks_other(&told, &beat) {
                told = beat;
                break;
            }
        }
        if !ring.send(told) {
            return;
        }
    }
}

/// Whether anybody can see a difference.
fn looks_other(old: &Beat, new: &Beat) -> bool {
    let part = |(used, all): (u64, u64)| used as f32 / all.max(1) as f32;
    let is_far = |old: f32, new: f32| (old - new).abs() >= LEAST;
    let is_other = match (old.processor, new.processor) {
        (Some(old), Some(new)) => is_far(old, new),
        (old, new) => old.is_some() != new.is_some(),
    };
    is_other || is_far(part(old.memory), part(new.memory)) || is_far(part(old.disk), part(new.disk))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use plumora_busy::Beat;

    use super::{Beats, looks_other};

    #[test]
    fn small_changes_wake_nobody() {
        let beat = |processor, memory| Beat { processor, memory: (memory, 1000), disk: (5, 10) };
        assert!(!looks_other(&beat(Some(0.1), 500), &beat(Some(0.115), 510)));
        assert!(looks_other(&beat(Some(0.1), 500), &beat(Some(0.13), 500)));
        assert!(looks_other(&beat(Some(0.1), 500), &beat(Some(0.1), 530)));
        assert!(looks_other(&beat(None, 500), &beat(Some(0.0), 500)));
        assert!(!looks_other(&Beat::default(), &Beat::default()));
    }

    #[test]
    fn it_waits_until_somebody_has_seen_it() {
        let mut beats = Beats::new("/".into()).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(!beats.listen(), "nobody has asked");
        beats.go_on();
        beats.go_on();
        let is_new = (0..60).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            beats.listen()
        });
        let last = beats.last.unwrap();
        assert!(is_new && last.processor.is_some() && last.memory.1 > 0 && last.disk.1 > 0, "{last:?}");
        std::thread::sleep(Duration::from_millis(500));
        assert!(!beats.waits && !beats.listen());
    }
}
