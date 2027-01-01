//! The socket.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

/// A daemon that crashes while it starts a program leaves its socket to that one until the program has begun, and then it
/// still seems to run.
const MOMENT: Duration = Duration::from_millis(20);
const MOMENTS: u32 = 50;

/// Takes the place of a daemon that has crashed, but not that of one that still runs.
pub fn open(place: &Path) -> io::Result<UnixListener> {
    if let Some(folder) = place.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    }
    match UnixListener::bind(place) {
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            for _ in 0..MOMENTS {
                if UnixStream::connect(place).is_err() {
                    fs::remove_file(place)?;
                    return UnixListener::bind(place);
                }
                sleep(MOMENT);
            }
            Err(io::Error::new(error.kind(), "another daemon runs already"))
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;
    use std::thread::{self, sleep};
    use std::time::Duration;
    use std::{env, fs, process};

    use super::open;

    #[test]
    fn a_socket_that_is_held_a_moment_longer_belongs_to_nobody() {
        let place = env::temp_dir().join(format!("plumora-door-{}", process::id()));
        let old = UnixListener::bind(&place).unwrap();
        let held = thread::spawn(move || {
            sleep(Duration::from_millis(150));
            drop(old);
        });
        let new = open(&place).unwrap();
        held.join().unwrap();
        assert!(open(&place).is_err(), "this one runs");
        drop(new);
        fs::remove_file(place).unwrap();
    }
}
