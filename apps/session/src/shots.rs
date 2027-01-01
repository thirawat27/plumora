//! Lets `plumora-shot` take a picture. It has to come from here, because the window manager shows the screens only to the
//! programs that the session starts. One is at work at a time, and none while the screens are locked.

use std::io::{self, BufRead, BufReader};
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use plumora_base::{complain, place_of};
use plumora_link::{Asker, Lines, ShotDone, ShotWanted, line};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::door::Door;
use crate::locker::Locker;

const NAME: &str = "plumora-shot";

pub struct Shots {
    surroundings: Vec<(&'static str, String)>,
    door: Arc<Door>,
    locker: Arc<Locker>,
    /// The one that is at work, with its number. When it is done it may still hold what was copied, and does not count.
    working: Mutex<Option<(u32, OwnedFd)>>,
}

impl Shots {
    pub fn new(surroundings: &[(&'static str, String)], door: Arc<Door>, locker: Arc<Locker>) -> Arc<Self> {
        Arc::new(Self { surroundings: surroundings.to_vec(), door, locker, working: Mutex::default() })
    }

    /// Answers when somebody is done with it.
    pub fn take(self: &Arc<Self>, wanted: &ShotWanted, asker: Asker) -> io::Result<()> {
        let (child, leaving) = match self.begin(wanted) {
            Ok(child) => (child, asker.leaving()),
            Err(why) => return asker.answer::<ShotDone>(Err(why)),
        };
        let (own, number) = (Arc::clone(self), child.id());
        match leaving {
            Ok(leaving) => drop(thread::spawn(move || {
                leaving();
                own.stop(Some(number));
            })),
            Err(error) => complain!("plumora-session: {error}"),
        }
        let own = Arc::clone(self);
        thread::spawn(move || own.hear(child, asker));
        Ok(())
    }

    /// Ends what is at work, or only the one with this number.
    pub fn stop(&self, only: Option<u32>) {
        if let Some((number, program)) = &*self.working()
            && only.is_none_or(|only| only == *number)
        {
            // It has ended already if this does not work.
            let _ = pidfd_send_signal(program, Signal::TERM);
        }
    }

    fn working(&self) -> MutexGuard<'_, Option<(u32, OwnedFd)>> {
        self.working.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, wanted: &ShotWanted) -> Result<Child, String> {
        let mut working = self.working();
        // After the lock has begun, `stop` waits for what happens here.
        if !self.locker.is_open() {
            return Err("the screens are locked".into());
        }
        if working.is_some() {
            return Err("somebody is taking a picture already".into());
        }
        let mut command = Command::new(place_of(NAME));
        command.arg(line(wanted).trim_end()).env_remove("DISPLAY").envs(self.surroundings.iter().cloned());
        command.env("WAYLAND_SOCKET", "0").stdout(Stdio::piped());
        let begun = self.door.connect().and_then(|way| command.stdin(way).spawn());
        let mut child = begun.map_err(|error| format!("cannot start {NAME}: {error}"))?;
        match pidfd_open(Pid::from_child(&child), PidfdFlags::empty()) {
            Ok(program) => *working = Some((child.id(), program)),
            Err(error) => {
                // Nobody could end it when the screens are locked.
                let _ = child.kill().and_then(|()| child.wait());
                return Err(format!("cannot follow {NAME}: {error}"));
            }
        }
        Ok(child)
    }

    /// It says one line when it is done, and ends when nobody needs it any more.
    fn hear(&self, mut child: Child, asker: Asker) {
        let mut said = String::new();
        if let Some(output) = child.stdout.take() {
            let _ = BufReader::new(output).read_line(&mut said);
        }
        *self.working() = None;
        let done = Lines::default().read::<Result<ShotDone, String>>(said.as_bytes());
        let done = done.ok().and_then(|mut all| all.pop()).unwrap_or_else(|| Err(format!("{NAME} has ended")));
        // Whoever does not wait any more needs no answer.
        let _ = asker.answer(done);
        let _ = child.wait();
    }
}
