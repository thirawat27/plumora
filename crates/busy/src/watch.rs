//! Looks at the computer as long as somebody wants to see it, in a thread of its own.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use plumora_programs::Program;

use crate::reader::{Reader, Reading};
use crate::sensors::{Sensed, Sensors};
use crate::work::{Work, works};

/// The first two looks come soon after each other, because one alone says little.
const SOON: Duration = Duration::from_millis(400);

/// What one look has found.
#[derive(Clone, Debug)]
pub struct Look {
    pub reading: Reading,
    pub works: Vec<Work>,
    /// Only if somebody wants it: a part that sleeps could wake up for it.
    pub sensed: Option<Sensed>,
    /// When the next one is there.
    pub next: Instant,
}

/// Ends when nobody has it any more.
pub struct Watch(Arc<Mutex<State>>);

struct State {
    programs: Arc<Vec<Program>>,
    number: u64,
    look: Option<Arc<Look>>,
    wants_sensors: bool,
}

impl Watch {
    pub fn begin(programs: Vec<Program>, every: Duration) -> Self {
        let state =
            Arc::new(Mutex::new(State { programs: programs.into(), number: 0, look: None, wants_sensors: false }));
        let weak = Arc::downgrade(&state);
        thread::spawn(move || {
            let user = rustix::process::getuid().as_raw();
            let (mut reader, mut sensors, mut wait) = (Reader::default(), Sensors::default(), SOON);
            loop {
                let Some(state) = weak.upgrade() else { return };
                let now = lock(&state);
                let (programs, wants_sensors) = (Arc::clone(&now.programs), now.wants_sensors);
                drop(now);
                let reading = reader.read();
                let works = works(&reading, &programs, user);
                let sensed = wants_sensors.then(|| sensors.read());
                let next = Instant::now() + wait;
                let mut now = lock(&state);
                (now.number, now.look) = (now.number + 1, Some(Arc::new(Look { reading, works, sensed, next })));
                drop(now);
                drop(state);
                thread::sleep(wait);
                wait = every;
            }
        });
        Self(state)
    }

    /// Others are installed now.
    pub fn set_programs(&self, programs: Vec<Program>) {
        lock(&self.0).programs = programs.into();
    }

    /// From the next look on.
    pub fn want_sensors(&self, is: bool) {
        lock(&self.0).wants_sensors = is;
    }

    /// The last look, and which one it is, from 1 on. The first one knows nothing of what is done in a second.
    pub fn now(&self) -> (u64, Option<Arc<Look>>) {
        let state = lock(&self.0);
        (state.number, state.look.clone())
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Watch;

    #[test]
    fn it_looks_until_nobody_wants_it() {
        let watch = Watch::begin(Vec::new(), Duration::from_millis(50));
        let end = Instant::now() + Duration::from_secs(20);
        while watch.now().0 < 3 && Instant::now() < end {
            thread::sleep(Duration::from_millis(20));
        }
        let look = watch.now().1.unwrap();
        assert!(watch.now().0 >= 3 && !look.works.is_empty() && !look.reading.whole.cores.is_empty());
        let state = std::sync::Arc::downgrade(&watch.0);
        drop(watch);
        while state.upgrade().is_some() && Instant::now() < end {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(state.upgrade().is_none());
    }
}
