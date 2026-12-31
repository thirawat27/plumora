//! Waiting for what the window manager tells.

use std::io;
use std::os::fd::BorrowedFd;
use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;
use wayland_client::{Connection, EventQueue};

use crate::error::Error;

/// Waits until something happens, but not longer than `until`, and not when one of the files has something to read.
/// Then there may be no events. `events` says where the state keeps them.
pub(crate) fn wait<S, E>(
    connection: &Connection,
    queue: &mut EventQueue<S>,
    state: &mut S,
    events: impl Fn(&mut S) -> &mut Vec<E>,
    until: Option<Instant>,
    files: &[BorrowedFd<'_>],
) -> Result<Vec<E>, Error> {
    loop {
        queue.dispatch_pending(state)?;
        if !events(state).is_empty() {
            return Ok(std::mem::take(events(state)));
        }
        // A window manager that is busy takes the rest later.
        let is_sent = match connection.flush() {
            Ok(()) => true,
            Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => false,
            Err(error) => return Err(error.into()),
        };
        let Some(guard) = queue.prepare_read() else { continue };
        let wanted = if is_sent { PollFlags::IN } else { PollFlags::IN | PollFlags::OUT };
        let mut all = vec![PollFd::from_borrowed_fd(guard.connection_fd(), wanted)];
        all.extend(files.iter().map(|file| PollFd::from_borrowed_fd(*file, PollFlags::IN)));
        let left = until.map(|until| {
            let left = until.saturating_duration_since(Instant::now());
            Timespec { tv_sec: left.as_secs().cast_signed(), tv_nsec: left.subsec_nanos().into() }
        });
        let ready = match poll(&mut all, left.as_ref()) {
            Ok(ready) => ready,
            Err(rustix::io::Errno::INTR) => continue,
            Err(error) => return Err(io::Error::from(error).into()),
        };
        let is_told = !all[0].revents().difference(PollFlags::OUT).is_empty();
        let is_other = all[1..].iter().any(|file| !file.revents().is_empty());
        drop(all);
        if is_told {
            match guard.read() {
                Ok(_) => {}
                // Another thread, such as one of the graphics driver, was faster.
                Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => return Err(error.into()),
            }
        }
        if ready == 0 || is_other {
            queue.dispatch_pending(state)?;
            return Ok(std::mem::take(events(state)));
        }
    }
}
