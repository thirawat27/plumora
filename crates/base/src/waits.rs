//! Waiting for a time of the clock on the wall.

use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::time::{Duration, SystemTime};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use rustix::time::{
    ClockId, Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, clock_gettime, timerfd_create,
    timerfd_settime,
};

/// Waits until this time has come, somebody has set the clock, or one of the files has something to read. A time that has
/// come while the computer slept counts as soon as it is awake. Without a time only the files count.
pub fn wait_until(time: Option<SystemTime>, files: &[BorrowedFd<'_>]) -> io::Result<()> {
    let timer = match time {
        Some(time) => {
            let left = time.duration_since(SystemTime::now()).unwrap_or(Duration::ZERO);
            let now = clock_gettime(ClockId::Realtime);
            let nanos = now.tv_nsec + i64::from(left.subsec_nanos());
            let whole = i64::try_from(left.as_secs()).unwrap_or(i64::MAX / 4).min(i64::MAX / 4);
            let it_value =
                Timespec { tv_sec: now.tv_sec + whole + nanos / 1_000_000_000, tv_nsec: nanos % 1_000_000_000 };
            let it_interval = Timespec { tv_sec: 0, tv_nsec: 0 };
            let timer = timerfd_create(TimerfdClockId::Realtime, TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK)?;
            let flags = TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET;
            timerfd_settime(&timer, flags, &Itimerspec { it_interval, it_value })?;
            Some(timer)
        }
        None => None,
    };
    let all = timer.iter().map(AsFd::as_fd).chain(files.iter().copied());
    let mut all: Vec<PollFd<'_>> = all.map(|file| PollFd::from_borrowed_fd(file, PollFlags::IN)).collect();
    loop {
        match poll(&mut all, None) {
            Ok(_) => return Ok(()),
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::fd::AsFd;
    use std::time::{Duration, Instant, SystemTime};

    use super::wait_until;
    use crate::bell;

    #[test]
    fn it_waits_for_the_time_or_for_somebody() {
        let (bell, heard) = bell::<()>().unwrap();
        let began = Instant::now();
        wait_until(Some(SystemTime::now() + Duration::from_millis(80)), &[heard.file()]).unwrap();
        assert!(began.elapsed() >= Duration::from_millis(75) && began.elapsed() < Duration::from_secs(5));
        wait_until(Some(SystemTime::UNIX_EPOCH), &[]).unwrap();
        bell.send(());
        wait_until(None, &[heard.file()]).unwrap();
        wait_until(Some(SystemTime::now() + Duration::from_secs(60)), &[heard.file().as_fd()]).unwrap();
        assert!(began.elapsed() < Duration::from_secs(5));
    }
}
