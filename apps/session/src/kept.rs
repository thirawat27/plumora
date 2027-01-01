//! A program that has to be there as long as the session.

use std::collections::VecDeque;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, ExitStatus};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{io, thread};

use rustix::io::Errno;
use rustix::process::{Pid, PidfdFlags, Signal, WaitId, WaitIdOptions, pidfd_open, pidfd_send_signal, waitid};

use crate::crashed;

/// Before it is started again. A window manager that ends takes them along, and then so does the session.
const PAUSE: Duration = Duration::from_secs(1);

pub struct Kept {
    name: &'static str,
    state: Mutex<State>,
    is_wanted_anew: Condvar,
}

#[derive(Default)]
struct State {
    /// How often somebody has wanted it anew.
    turn: u64,
    /// The one that runs. This stays with it, even when its number is given to another one.
    program: Option<OwnedFd>,
    number: Option<u32>,
}

pub struct Running {
    pub child: Child,
    /// The other side of its input, if that says that the session goes on.
    pub input: Option<UnixStream>,
}

impl Kept {
    /// `begin` starts the program each time.
    pub fn start(name: &'static str, begin: impl FnMut() -> io::Result<Running> + Send + 'static) -> Arc<Self> {
        let kept = Arc::new(Self { name, state: Mutex::default(), is_wanted_anew: Condvar::new() });
        let own = Arc::clone(&kept);
        thread::spawn(move || own.keep(begin));
        kept
    }

    /// Also one that was left out gets another chance.
    pub fn restart(&self) {
        let mut state = self.state();
        state.turn += 1;
        if let Some(program) = &state.program {
            // It has ended already if this does not work.
            let _ = pidfd_send_signal(program, Signal::TERM);
        }
        self.is_wanted_anew.notify_all();
    }

    /// Whether it is the process with this number.
    pub fn is(&self, number: u32) -> bool {
        self.state().number == Some(number)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, mut begin: impl FnMut() -> io::Result<Running>) {
        loop {
            // Whoever wants it anew before it has begun gets a new one anyway.
            let turn = self.state().turn;
            self.go_on(turn, &mut begin);
            let state = self.state();
            drop(self.is_wanted_anew.wait_while(state, |state| state.turn == turn));
        }
    }

    /// Until somebody wants it anew, or it is of no use.
    fn go_on(&self, turn: u64, begin: &mut impl FnMut() -> io::Result<Running>) {
        let mut starts = Starts::default();
        while starts.may_start(Instant::now()) {
            let begun = Instant::now();
            match begin().and_then(|running| self.run(running)) {
                Ok(ended) => {
                    if self.state().turn != turn {
                        return;
                    }
                    // It wants to begin afresh, and nobody is to notice.
                    if ended.success() {
                        continue;
                    }
                    plumora_base::complain!("plumora-session: {} has ended: {ended}", self.name);
                    crashed::tell(self.name, &ended, begun.elapsed());
                }
                Err(error) => {
                    plumora_base::complain!("plumora-session: cannot start {}: {error}", self.name);
                    return;
                }
            }
            let state = self.state();
            let waited = self.is_wanted_anew.wait_timeout_while(state, PAUSE, |state| state.turn == turn);
            if waited.unwrap_or_else(PoisonError::into_inner).0.turn != turn {
                return;
            }
        }
        plumora_base::complain!("plumora-session: {} ends again and again, and is left out", self.name);
    }

    fn run(&self, Running { mut child, input }: Running) -> io::Result<ExitStatus> {
        let program = pidfd_open(Pid::from_child(&child), PidfdFlags::empty()).ok();
        {
            let mut state = self.state();
            (state.program, state.number) = (program, Some(child.id()));
        }
        // Its number is its own until this has returned, and is forgotten before anybody else can have it.
        let ended = wait_for(&child).and_then(|()| {
            self.state().number = None;
            child.wait()
        });
        let mut state = self.state();
        (state.program, state.number) = (None, None);
        drop(state);
        drop(input);
        ended
    }
}

/// Until it has ended. Its number stays with it after that.
fn wait_for(child: &Child) -> io::Result<()> {
    let ended = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
    while let Err(error) = waitid(WaitId::Pid(Pid::from_child(child)), ended) {
        if error != Errno::INTR {
            return Err(error.into());
        }
    }
    Ok(())
}

/// When a program was started. One that never gets far must not keep the computer busy.
#[derive(Default)]
struct Starts(VecDeque<Instant>);

impl Starts {
    const MOST: usize = 5;
    const WITHIN: Duration = Duration::from_secs(60);

    fn may_start(&mut self, now: Instant) -> bool {
        self.0.retain(|start| now.duration_since(*start) < Self::WITHIN);
        self.0.push_back(now);
        self.0.len() <= Self::MOST
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use super::{Kept, Running, Starts};

    #[test]
    fn a_program_that_ends_at_once_is_left_out() {
        let begin = Instant::now();
        let at = |seconds| begin + Duration::from_secs(seconds);
        let mut starts = Starts::default();
        assert!((0..5).all(|second| starts.may_start(at(second))));
        assert!(!starts.may_start(at(5)));
        let mut starts = Starts::default();
        assert!((0..50).all(|count| starts.may_start(at(count * 13))));
    }

    #[test]
    fn one_that_is_wanted_anew_comes_at_once_and_as_often_as_somebody_wants() {
        let (begun, heard) = channel();
        let kept = Kept::start("sleep", move || {
            // The last one outlives the test, and must not hold its output.
            let mut command = Command::new("sleep");
            let child = command.arg("20").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
            begun.send(child.id()).unwrap();
            Ok(Running { child, input: None })
        });
        let next = || heard.recv_timeout(Duration::from_millis(900)).expect("it has not begun");
        let mut last = next();
        for _ in 0..8 {
            // It may not be known yet for a moment, and is as good as new then.
            while kept.state().program.is_none() {
                std::thread::yield_now();
            }
            kept.restart();
            let new = next();
            assert_ne!(new, last);
            last = new;
        }
        assert!(heard.try_recv().is_err());
    }

    #[test]
    fn one_that_wants_to_begin_afresh_does_so_at_once() {
        let (begun, heard) = channel();
        Kept::start("true", move || {
            begun.send(()).unwrap();
            Ok(Running { child: Command::new("true").stdin(Stdio::null()).spawn()?, input: None })
        });
        for _ in 0..3 {
            heard.recv_timeout(Duration::from_millis(900)).expect("it has waited");
        }
    }

    #[test]
    fn one_that_could_not_start_gets_another_chance() {
        let (tried, heard) = channel();
        let kept = Kept::start("nothing", move || {
            tried.send(()).unwrap();
            Err(std::io::ErrorKind::NotFound.into())
        });
        for _ in 0..3 {
            heard.recv_timeout(Duration::from_secs(10)).unwrap();
            kept.restart();
        }
    }
}
