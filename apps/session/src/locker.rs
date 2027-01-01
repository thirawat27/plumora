//! Locks the screens, and keeps `plumora-lock` there as long as they are locked. The window manager shows nothing but
//! black while it is gone.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use plumora_base::{complain, place_of};

use crate::door::Door;

const NAME: &str = "plumora-lock";
/// What it says when nobody sees anything else any more, and how it ends when it cannot lock anything.
const LOCKED: &str = "locked";
const UNABLE: i32 = 4;

/// Whoever wants the screens to be locked waits no longer than this.
const PATIENCE: Duration = Duration::from_secs(10);
/// Between two tries, each longer than the last one.
const PAUSE: Duration = Duration::from_millis(300);
const LONGEST_PAUSE: Duration = Duration::from_secs(5);

pub struct Locker {
    surroundings: Vec<(&'static str, String)>,
    door: Arc<Door>,
    stand: Mutex<Stand>,
    is_other: Condvar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stand {
    #[default]
    Open,
    Begins,
    Locked,
    /// Nobody could unlock them again, so they were not locked.
    Unable,
}

impl Locker {
    pub fn new(surroundings: &[(&'static str, String)], door: Arc<Door>) -> Arc<Self> {
        let surroundings = surroundings.to_vec();
        Arc::new(Self { surroundings, door, stand: Mutex::default(), is_other: Condvar::new() })
    }

    pub fn is_open(&self) -> bool {
        matches!(*self.stand(), Stand::Open | Stand::Unable)
    }

    /// Waits until they are. `begun` is done as soon as [`is_open`](Self::is_open) says no.
    pub fn lock(self: &Arc<Self>, is_away: bool, begun: impl FnOnce()) -> Result<(), String> {
        let mut stand = self.stand();
        if matches!(*stand, Stand::Open | Stand::Unable) {
            *stand = Stand::Begins;
            let own = Arc::clone(self);
            thread::spawn(move || own.keep(is_away));
        }
        drop(stand);
        begun();
        let stand = self.stand();
        let waited = self.is_other.wait_timeout_while(stand, PATIENCE, |stand| *stand == Stand::Begins);
        match *waited.unwrap_or_else(PoisonError::into_inner).0 {
            // Somebody was very quick.
            Stand::Locked | Stand::Open => Ok(()),
            Stand::Begins => Err("it takes too long".to_string()),
            Stand::Unable => Err("this computer has no PAM that could unlock it again".to_string()),
        }
    }

    fn stand(&self) -> MutexGuard<'_, Stand> {
        self.stand.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, stand: Stand) {
        *self.stand() = stand;
        self.is_other.notify_all();
    }

    /// Until somebody has shown who they are. It never gives up, because nobody could unlock the screens then.
    fn keep(&self, mut is_away: bool) {
        let mut pause = PAUSE;
        loop {
            match self.begin(is_away).and_then(|child| self.hear(child)) {
                Ok(Some(0)) => return self.set(Stand::Open),
                Ok(Some(UNABLE)) if *self.stand() == Stand::Begins => return self.set(Stand::Unable),
                Ok(code) => complain!("plumora-session: {NAME} has ended with {code:?}, and the screens stay locked"),
                Err(error) => complain!("plumora-session: cannot start {NAME}: {error}"),
            }
            // One that comes again may have been ended by somebody who wants to come in without a password.
            is_away = false;
            thread::sleep(pause);
            pause = (2 * pause).min(LONGEST_PAUSE);
        }
    }

    fn begin(&self, is_away: bool) -> std::io::Result<Child> {
        let mut command = Command::new(place_of(NAME));
        command.args(is_away.then_some("--away")).env_remove("DISPLAY").env("WAYLAND_SOCKET", "0");
        command.envs(self.surroundings.iter().cloned()).stdin(self.door.connect()?).stdout(Stdio::piped()).spawn()
    }

    /// With what it has ended.
    fn hear(&self, mut child: Child) -> std::io::Result<Option<i32>> {
        if let Some(output) = child.stdout.take() {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if line == LOCKED {
                    self.set(Stand::Locked);
                }
            }
        }
        Ok(child.wait()?.code())
    }
}
