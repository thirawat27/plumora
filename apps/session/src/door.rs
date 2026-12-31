//! The way of the desktop's own programs to the window manager. They come through a socket that nobody else can reach,
//! and may do more than others.

use std::io::{self, IoSlice};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;

use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};

pub struct Door(UnixStream);

impl Door {
    /// Also returns the side of the window manager.
    pub fn new() -> io::Result<(Self, OwnedFd)> {
        let (ours, its) = UnixStream::pair()?;
        Ok((Self(ours), its.into()))
    }

    /// A connection with the window manager, for one program.
    pub fn connect(&self) -> io::Result<OwnedFd> {
        let (program, manager) = UnixStream::pair()?;
        let files = [manager.as_fd()];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut message = SendAncillaryBuffer::new(&mut space);
        message.push(SendAncillaryMessage::ScmRights(&files));
        // A file cannot travel without at least one byte.
        sendmsg(&self.0, &[IoSlice::new(&[0])], &mut message, SendFlags::NOSIGNAL)?;
        Ok(program.into())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{IoSliceMut, Read, Write};
    use std::mem::MaybeUninit;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, recvmsg};

    use super::Door;

    #[test]
    fn a_connection_arrives_at_the_other_side() {
        let (door, manager) = Door::new().unwrap();
        let mut program = UnixStream::from(door.connect().unwrap());
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut message = RecvAncillaryBuffer::new(&mut space);
        let mut byte = [0];
        recvmsg(&manager, &mut [IoSliceMut::new(&mut byte)], &mut message, RecvFlags::CMSG_CLOEXEC).unwrap();
        let mut files = message.drain().filter_map(|part| match part {
            RecvAncillaryMessage::ScmRights(files) => Some(files),
            _ => None,
        });
        let mut other = UnixStream::from(files.next().unwrap().next().unwrap());
        program.write_all(b"hello").unwrap();
        drop(program);
        let mut heard = String::new();
        other.read_to_string(&mut heard).unwrap();
        assert_eq!(heard, "hello");
        drop(manager);
        // A program that another test begins holds a copy of all that is open until it runs.
        let is_closed = |_| {
            door.connect().is_err() || {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        };
        assert!((0..500).any(is_closed));
    }
}
