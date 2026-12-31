//! Timers. They run here because the programs with a window may end at any time.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use plumora_link::{State, Timer, TimerAct};
use rustix::time::{ClockId, clock_gettime};

/// More at once are a mistake, such as a script that never ends.
const MOST: usize = 50;
/// The longest is a week.
const LONGEST: u32 = 7 * 24 * 60 * 60;
/// While the computer sleeps, waiting stands still. So it looks at the clock at least this often.
const LOOK: Duration = Duration::from_secs(20);

pub struct Timers {
    shared: Arc<(Mutex<Running>, Condvar)>,
    tell: Box<dyn Fn(State) + Send + Sync>,
}

impl Timers {
    /// `ring` gets the title and the name of each one that is over.
    pub fn start(
        ring: impl Fn(String, String) + Send + 'static,
        tell: impl Fn(State) + Clone + Send + Sync + 'static,
    ) -> Self {
        let shared: Arc<(Mutex<Running>, Condvar)> = Arc::default();
        tell(State::Timers(Vec::new()));
        let (own, say) = (Arc::clone(&shared), tell.clone());
        thread::spawn(move || follow(&own, &ring, &say));
        Self { shared, tell: Box::new(tell) }
    }

    pub fn act(&self, does: TimerAct) -> Result<(), String> {
        let mut running = lock(&self.shared.0);
        running.act(does, now(), time())?;
        // Whoever comes next waits, so that the older state is never told last.
        (self.tell)(State::Timers(running.list()));
        self.shared.1.notify_one();
        Ok(())
    }
}

fn follow((shared, changed): &(Mutex<Running>, Condvar), ring: &dyn Fn(String, String), tell: &dyn Fn(State)) {
    let mut running = lock(shared);
    loop {
        let over = running.over(now());
        if !over.is_empty() {
            tell(State::Timers(running.list()));
            over.into_iter().for_each(|one| ring(one.title, one.timer.name));
        }
        running = match running.next(now()) {
            // Without a timer nothing wakes up the computer.
            None => changed.wait(running).unwrap_or_else(PoisonError::into_inner),
            Some(left) => changed.wait_timeout(running, left.min(LOOK)).unwrap_or_else(PoisonError::into_inner).0,
        };
    }
}

fn lock(running: &Mutex<Running>) -> MutexGuard<'_, Running> {
    running.lock().unwrap_or_else(PoisonError::into_inner)
}

struct One {
    timer: Timer,
    title: String,
    due: Duration,
}

/// Those that run. `now` is always on the clock that goes on while the computer sleeps, and that nobody can set.
#[derive(Default)]
struct Running {
    all: Vec<One>,
    last: u32,
}

impl Running {
    /// `time` is in seconds since 1970.
    fn act(&mut self, does: TimerAct, now: Duration, time: i64) -> Result<(), String> {
        match does {
            TimerAct::Begin { seconds: seconds @ 1..=LONGEST, name, title } => {
                if self.all.len() >= MOST {
                    return Err(format!("{MOST} timers run already"));
                }
                self.last = self.last.wrapping_add(1);
                let timer = Timer { number: self.last, name, end: time + i64::from(seconds) };
                self.all.push(One { timer, title, due: now + Duration::from_secs(seconds.into()) });
                self.all.sort_by_key(|one| one.due);
            }
            TimerAct::Begin { .. } => return Err("a timer runs for at least a second and at most a week".into()),
            TimerAct::Stop(number) => {
                let place = self.all.iter().position(|one| one.timer.number == number);
                self.all.remove(place.ok_or_else(|| format!("no timer has the number {number}"))?);
            }
            TimerAct::StopAll => self.all.clear(),
        }
        Ok(())
    }

    fn list(&self) -> Vec<Timer> {
        self.all.iter().map(|one| one.timer.clone()).collect()
    }

    /// Takes away those that are over.
    fn over(&mut self, now: Duration) -> Vec<One> {
        let many = self.all.partition_point(|one| one.due <= now);
        self.all.drain(..many).collect()
    }

    /// How long until the next one is over.
    fn next(&self, now: Duration) -> Option<Duration> {
        Some(self.all.first()?.due.saturating_sub(now))
    }
}

fn now() -> Duration {
    let now = clock_gettime(ClockId::Boottime);
    Duration::new(now.tv_sec.try_into().unwrap_or_default(), now.tv_nsec.try_into().unwrap_or_default())
}

fn time() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().cast_signed()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use plumora_link::TimerAct;

    use super::{LONGEST, MOST, Running};

    fn begin(seconds: u32, name: &str) -> TimerAct {
        TimerAct::Begin { seconds, name: name.into(), title: "over".into() }
    }

    #[test]
    fn they_are_over_in_their_order() {
        let at = Duration::from_secs;
        let mut running = Running::default();
        for (seconds, name) in [(90, "tea"), (30, "egg"), (3600, "cake")] {
            running.act(begin(seconds, name), at(1000), 5000).unwrap();
        }
        let names = |running: &Running| running.list().into_iter().map(|it| (it.name, it.end)).collect::<Vec<_>>();
        assert_eq!(names(&running), [("egg".into(), 5030), ("tea".into(), 5090), ("cake".into(), 8600)]);
        assert_eq!(running.next(at(1010)), Some(at(20)));
        assert!(running.over(at(1029)).is_empty());
        // The computer has slept for a while.
        let over: Vec<String> = running.over(at(1200)).into_iter().map(|one| one.timer.name).collect();
        assert_eq!(over, ["egg", "tea"]);
        running.act(TimerAct::Stop(3), at(1200), 5200).unwrap();
        assert!(running.act(TimerAct::Stop(3), at(1200), 5200).is_err());
        assert_eq!(running.next(at(1200)), None);
    }

    #[test]
    fn neither_too_long_nor_too_many() {
        let mut running = Running::default();
        assert!(running.act(begin(0, ""), Duration::ZERO, 0).is_err());
        assert!(running.act(begin(LONGEST + 1, ""), Duration::ZERO, 0).is_err());
        (0..MOST).for_each(|_| running.act(begin(LONGEST, ""), Duration::ZERO, 0).unwrap());
        assert!(running.act(begin(1, ""), Duration::ZERO, 0).is_err());
        running.act(TimerAct::StopAll, Duration::ZERO, 0).unwrap();
        assert!(running.list().is_empty());
    }
}
