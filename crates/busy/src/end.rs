//! Ends a process, and never another one that has got its number since.

use std::io;

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::process::{self, Process};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It can still save something, or ask.
    Asks,
    /// At once. What was not saved is lost.
    AtOnce,
}

/// One that has ended already is no failure.
pub fn end(process: &Process, how: How) -> io::Result<()> {
    let gone = |error: rustix::io::Errno| if error == rustix::io::Errno::SRCH { Ok(()) } else { Err(error.into()) };
    let id = i32::try_from(process.id).ok().and_then(Pid::from_raw).ok_or(io::ErrorKind::InvalidInput)?;
    // From now on it is this one, whatever happens to its number.
    let held = match pidfd_open(id, PidfdFlags::empty()) {
        Ok(held) => held,
        Err(error) => return gone(error),
    };
    let place = std::path::Path::new("/proc").join(process.id.to_string());
    if process::read(&place, process.id, 1).is_none_or(|now| now.began != process.began) {
        return Ok(());
    }
    let signal = if how == How::Asks { Signal::TERM } else { Signal::KILL };
    pidfd_send_signal(held, signal).or_else(gone)
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    use super::{How, end};
    use crate::Reader;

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
}
