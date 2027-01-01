//! Looks at the computer as long as somebody wants to see it, in a thread of its own.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use plumora_programs::Program;

use crate::about::{About, about};
use crate::machine::{Machine, Machines};
use crate::process::Process;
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
    /// Only if somebody wants it, too.
    pub machine: Option<Machine>,
    /// When it was.
    pub at: Instant,
    /// When the next one is there.
    pub next: Instant,
}

/// What costs something, and is only read while it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wants {
    /// What each process moves to and from the disks.
    pub disks: bool,
    pub sensors: bool,
    pub machine: bool,
    /// The one of which everything is to be known.
    pub about: Option<Process>,
}

impl Default for Wants {
    fn default() -> Self {
        Self { disks: true, sensors: false, machine: false, about: None }
    }
}

/// Ends when it is dropped.
pub struct Watch(Arc<Shared>);

struct Shared {
    state: Mutex<State>,
    /// Somebody wants something else now.
    bell: Condvar,
}

/// What was found of the one with this number that began then. Nothing if it has ended.
type Known = ((u32, u64), Option<Arc<About>>);

struct State {
    programs: Arc<Vec<Program>>,
    number: u64,
    look: Option<Arc<Look>>,
    wants: Wants,
    about: Option<Known>,
    /// Nothing while it rests.
    every: Option<Duration>,
    /// Somebody waits for the next one, also while it rests.
    is_asked: bool,
    is_over: bool,
}

impl State {
    /// When to look again.
    fn due(&self) -> Option<Instant> {
        let Some(last) = &self.look else { return Some(Instant::now()) };
        let soon = self.number < 2 || self.is_asked;
        let every = if soon { Some(self.every.map_or(SOON, |every| every.min(SOON))) } else { self.every };
        every.map(|every| last.at + every)
    }

    /// The one of which nothing is known yet.
    fn new_one(&self) -> Option<Process> {
        let wanted = self.wants.about.as_ref()?;
        let is_known = self.about.as_ref().is_some_and(|(of, _)| *of == (wanted.id, wanted.began));
        (!is_known).then(|| wanted.clone())
    }
}

impl Watch {
    pub fn begin(programs: Vec<Program>, every: Duration) -> Self {
        let state = State {
            programs: programs.into(),
            number: 0,
            look: None,
            wants: Wants::default(),
            about: None,
            every: Some(every),
            is_asked: false,
            is_over: false,
        };
        let shared = Arc::new(Shared { state: Mutex::new(state), bell: Condvar::new() });
        let own = Arc::clone(&shared);
        thread::spawn(move || Eyes::default().follow(&own));
        Self(shared)
    }

    /// Others are installed now.
    pub fn set_programs(&self, programs: Vec<Program>) {
        self.0.lock().programs = programs.into();
    }

    /// From now on. What is new comes soon, also while it rests.
    pub fn want(&self, wants: Wants) {
        let mut state = self.0.lock();
        if state.wants != wants {
            state.is_asked |= wants.machine && !state.wants.machine;
            state.is_asked |= wants.sensors && !state.wants.sensors;
            state.wants = wants;
            self.0.bell.notify_all();
        }
    }

    /// How long it waits between two looks. With nothing it rests, until somebody asks.
    pub fn set_every(&self, every: Option<Duration>) {
        let mut state = self.0.lock();
        if state.every != every {
            state.every = every;
            self.0.bell.notify_all();
        }
    }

    /// Something has happened that somebody wants to see now.
    pub fn look_again(&self) {
        self.0.lock().is_asked = true;
        self.0.bell.notify_all();
    }

    /// The last look, and which one it is, from 1 on. The first one knows nothing of what is done in a second.
    pub fn now(&self) -> (u64, Option<Arc<Look>>) {
        let state = self.0.lock();
        (state.number, state.look.clone())
    }

    /// What is known of the one that somebody wants to know about. Within it is nothing if that one has ended.
    pub fn about(&self) -> Option<Option<Arc<About>>> {
        let state = self.0.lock();
        let wanted = state.wants.about.as_ref()?;
        state.about.as_ref().filter(|(of, _)| *of == (wanted.id, wanted.began)).map(|(_, about)| about.clone())
    }

    /// When it makes sense to ask it again.
    pub fn due(&self) -> Option<Instant> {
        let state = self.0.lock();
        if state.new_one().is_some() { Some(Instant::now()) } else { state.due() }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.lock().is_over = true;
        self.0.bell.notify_all();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the thread knows from its last looks.
#[derive(Default)]
struct Eyes {
    reader: Reader,
    sensors: Sensors,
    machines: Option<Machines>,
}

impl Eyes {
    fn follow(mut self, shared: &Shared) {
        let user = rustix::process::getuid().as_raw();
        let mut state = shared.lock();
        while !state.is_over {
            if let Some(one) = state.new_one() {
                drop(state);
                let found = about(&one).map(Arc::new);
                state = shared.lock();
                state.about = Some(((one.id, one.began), found));
                continue;
            }
            let wait = state.due().map(|due| due.saturating_duration_since(Instant::now()));
            if wait != Some(Duration::ZERO) {
                state = match wait {
                    Some(wait) => shared.bell.wait_timeout(state, wait).unwrap_or_else(PoisonError::into_inner).0,
                    None => shared.bell.wait(state).unwrap_or_else(PoisonError::into_inner),
                };
                continue;
            }
            let (programs, wants) = (Arc::clone(&state.programs), state.wants.clone());
            state.is_asked = false;
            drop(state);
            let look = self.look(&programs, &wants, user);
            let known = wants.about.map(|one| ((one.id, one.began), about(&one).map(Arc::new)));
            state = shared.lock();
            (state.number, state.look, state.about) = (state.number + 1, Some(Arc::new(look)), known);
            if let (Some(next), Some(look)) = (state.due(), &mut state.look) {
                Arc::make_mut(look).next = next;
            }
        }
    }

    fn look(&mut self, programs: &[Program], wants: &Wants, user: u32) -> Look {
        self.reader.with_disks = wants.disks;
        let at = Instant::now();
        let reading = self.reader.read();
        let works = works(&reading, programs, user);
        let sensed = wants.sensors.then(|| self.sensors.read());
        // What was counted long ago would say how it was all the time since then.
        let machines = wants.machine.then(|| self.machines.take().unwrap_or_default());
        self.machines = machines;
        let machine = self.machines.as_mut().map(Machines::read);
        Look { reading, works, sensed, machine, at, next: at }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{Wants, Watch};
    use crate::process::Process;

    fn until(mut is: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !is() {
            assert!(Instant::now() < end, "it never was");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn it_looks_until_nobody_wants_it() {
        let watch = Watch::begin(Vec::new(), Duration::from_millis(50));
        until(|| watch.now().0 >= 3);
        let look = watch.now().1.unwrap();
        assert!(!look.works.is_empty() && !look.reading.whole.cores.is_empty());
        assert!(look.machine.is_none() && look.sensed.is_none());
        let state = std::sync::Arc::downgrade(&watch.0);
        drop(watch);
        until(|| state.upgrade().is_none());
    }

    #[test]
    fn while_it_rests_it_only_looks_when_somebody_asks() {
        let watch = Watch::begin(Vec::new(), Duration::from_millis(20));
        until(|| watch.now().0 >= 2);
        watch.set_every(None);
        // One can have begun already.
        thread::sleep(Duration::from_millis(300));
        let number = watch.now().0;
        thread::sleep(Duration::from_millis(200));
        assert_eq!((watch.now().0, watch.due()), (number, None));
        watch.want(Wants { machine: true, ..Wants::default() });
        until(|| watch.now().0 == number + 1);
        let look = watch.now().1.unwrap();
        assert!(look.machine.is_some());
        watch.look_again();
        until(|| watch.now().0 == number + 2);
    }

    #[test]
    fn it_tells_all_about_one() {
        let watch = Watch::begin(Vec::new(), Duration::from_secs(60));
        until(|| watch.now().0 >= 2);
        let look = watch.now().1.unwrap();
        let own = look.reading.all.iter().find(|(it, _)| it.id == std::process::id()).unwrap().0.clone();
        assert!(watch.about().is_none());
        watch.want(Wants { about: Some(own.clone()), ..Wants::default() });
        until(|| watch.about().is_some());
        assert_eq!(watch.about().unwrap().unwrap().process.id, own.id);
        // This one is not there any more.
        watch.want(Wants { about: Some(Process { began: own.began + 1, ..own }), ..Wants::default() });
        until(|| watch.about().is_some());
        assert_eq!(watch.about(), Some(None));
        assert_eq!(watch.now().0, 2);
    }
}
