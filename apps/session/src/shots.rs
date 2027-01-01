//! Lets `plumora-shot` take a picture. It has to come from here, because the window manager shows the screens only to the
//! programs that the session starts. One is at work at a time, and none while the screens are locked. Beside it somebody can
//! draw on the screen, so that there are pictures of that too.

use std::io::{self, BufRead, BufReader};
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use plumora_base::{complain, place_of};
use plumora_link::{Asker, Lines, ShotDone, ShotWanted, ShotWhat, line};
use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::casts::Casts;
use crate::door::Door;
use crate::locker::Locker;

const NAME: &str = "plumora-shot";

/// The number of a program, and what can end it.
type Working = Option<(u32, OwnedFd)>;

pub struct Shots {
    surroundings: Vec<(&'static str, String)>,
    door: Arc<Door>,
    locker: Arc<Locker>,
    casts: Arc<Casts>,
    /// The one that is at work, with its number. When it is done it may still hold what was copied, and does not count.
    /// Beside it is the one with which somebody draws on the screen.
    working: Mutex<[Working; 2]>,
}

/// Which of the two it is.
fn place(wanted: &ShotWanted) -> usize {
    usize::from(wanted.what == ShotWhat::Draw)
}

impl Shots {
    pub fn new(
        surroundings: &[(&'static str, String)],
        (door, locker, casts): (Arc<Door>, Arc<Locker>, Arc<Casts>),
    ) -> Arc<Self> {
        Arc::new(Self { surroundings: surroundings.to_vec(), door, locker, casts, working: Mutex::default() })
    }

    /// Answers when somebody is done with it.
    pub fn take(self: &Arc<Self>, wanted: &ShotWanted, asker: Asker) -> io::Result<()> {
        let place = place(wanted);
        // The same key begins to draw and ends it.
        let drawing = self.working()[1].as_ref().map(|(number, _)| *number);
        if wanted.what == ShotWhat::Draw && drawing.is_some() {
            self.stop(drawing);
            return asker.answer(Ok(ShotDone::Left));
        }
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
        thread::spawn(move || own.hear(child, place, asker));
        Ok(())
    }

    /// Ends what is at work, or only the one with this number.
    pub fn stop(&self, only: Option<u32>) {
        for (number, program) in self.working().iter().flatten() {
            if only.is_none_or(|only| only == *number) {
                // It has ended already if this does not work.
                let _ = pidfd_send_signal(program, Signal::TERM);
            }
        }
    }

    fn working(&self) -> MutexGuard<'_, [Working; 2]> {
        self.working.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, wanted: &ShotWanted) -> Result<Child, String> {
        let mut all = self.working();
        let working = &mut all[place(wanted)];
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
    fn hear(&self, mut child: Child, place: usize, asker: Asker) {
        let mut said = String::new();
        if let Some(output) = child.stdout.take() {
            let _ = BufReader::new(output).read_line(&mut said);
        }
        self.working()[place] = None;
        let done = Lines::default().read::<Result<ShotDone, String>>(said.as_bytes());
        let done = done.ok().and_then(|mut all| all.pop());
        // Whoever draws is done when it ends, however that comes.
        let ended = || if place == 1 { Ok(ShotDone::Left) } else { Err(format!("{NAME} has ended")) };
        let done = done.unwrap_or_else(ended).and_then(|done| match done {
            ShotDone::Film(what) => self.casts.film(what.clone()).map(|()| ShotDone::Film(what)),
            done => Ok(done),
        });
        // Whoever does not wait any more needs no answer.
        let _ = asker.answer(done);
        let _ = child.wait();
    }
}
