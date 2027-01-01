//! Ends a process, or lets it wait, and never another one that has got its number since.

use std::io;

use rustix::process::{PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::allowed::pid;
use crate::process::{Process, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It can still save something, or ask.
    Asks,
    /// At once. What was not saved is lost.
    AtOnce,
    /// It stays as it is and does nothing, until it goes on.
    Pauses,
    GoesOn,
}

/// One that has ended already is no failure.
pub fn end(process: &Process, how: How) -> io::Result<()> {
    let gone = |error: rustix::io::Errno| if error == rustix::io::Errno::SRCH { Ok(()) } else { Err(error.into()) };
    // From now on it is this one, whatever happens to its number.
    let held = match pidfd_open(pid(process.id)?, PidfdFlags::empty()) {
        Ok(held) => held,
        Err(error) => return gone(error),
    };
    let Some(now) = process.now() else { return Ok(()) };
    let signal = match how {
        How::Asks => Signal::TERM,
        How::AtOnce => Signal::KILL,
        How::Pauses => Signal::STOP,
        How::GoesOn => Signal::CONT,
    };
    pidfd_send_signal(&held, signal).or_else(gone)?;
    // One that is paused hears nothing until it goes on.
    if how == How::Asks && now.state == State::Paused {
        return pidfd_send_signal(&held, Signal::CONT).or_else(gone);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{How, end};
    use crate::Reader;
    use crate::process::State;

    #[test]
    fn only_the_one_that_is_meant_ends() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let found = Reader::default().read().all.into_iter().find(|(it, _)| it.id == child.id()).unwrap().0;
        let mut other = found.clone();
        other.began += 1;
        end(&other, How::AtOnce).unwrap();
        assert_eq!(child.try_wait().unwrap(), None);
        end(&found, How::Asks).unwrap();
        assert_eq!(child.wait().unwrap().signal(), Some(15));
        end(&found, How::AtOnce).unwrap();
    }

    #[test]
    fn one_that_is_paused_goes_on_and_can_end() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let find = || Reader::default().read().all.into_iter().find(|(it, _)| it.id == child.id()).unwrap().0;
        let found = find();
        let wait = |is: State| {
            let until = Instant::now() + Duration::from_secs(10);
            while (find().state == State::Paused) != (is == State::Paused) {
                assert!(Instant::now() < until, "it is never {is:?}");
                thread::sleep(Duration::from_millis(5));
            }
        };
        for (how, is) in [(How::Pauses, State::Paused), (How::GoesOn, State::Waits), (How::Pauses, State::Paused)] {
            end(&found, how).unwrap();
            wait(is);
        }
        end(&found, How::Asks).unwrap();
        assert_eq!(child.wait().unwrap().signal(), Some(15));
    }
}
