//! What is copied here can be pasted far away, and the other way round: what one session has of it.

use std::collections::BTreeMap;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_surface::{Shared, Shares, Sharing};
use zbus::{Connection, OwnedObjectPath, Variant};

use crate::common::PLACE;

const NAME: &str = "org.freedesktop.impl.portal.Clipboard";
/// A program that never answers does not keep more than these waiting.
const MOST: usize = 64;
const AFTER: Duration = Duration::from_millis(300);

/// Where somebody waits for what comes from far away, by a number.
#[derive(Default)]
struct Waiting {
    last: u32,
    all: BTreeMap<u32, OwnedFd>,
}

impl Waiting {
    fn add(&mut self, to: OwnedFd) -> u32 {
        if self.all.len() >= MOST {
            self.all.pop_first();
        }
        self.last = self.last.wrapping_add(1);
        self.all.insert(self.last, to);
        self.last
    }
}

/// Of one session. What came from far away goes with it.
pub struct Board {
    shared: Shared,
    waiting: Arc<Mutex<Waiting>>,
    /// The other thread ends when this does.
    _ends: UnixStream,
}

impl Board {
    pub fn new(connection: &Connection, session: &OwnedObjectPath, portal: &str) -> Result<Self, String> {
        let (shared, sharing) = Shared::new().map_err(|error| error.to_string())?;
        let (ends, end) = UnixStream::pair().map_err(|error| error.to_string())?;
        let waiting = Arc::<Mutex<Waiting>>::default();
        let tells = Tells {
            connection: connection.clone(),
            portal: portal.to_string(),
            session: session.clone(),
            waiting: Arc::clone(&waiting),
        };
        thread::spawn(move || {
            // The portal passes nothing on before it has heard that the program may have it.
            thread::sleep(AFTER);
            if let Err(why) = tells.hear(sharing, &end) {
                complain!("plumora-portal: nothing that is copied goes to a program any more: {why}");
            }
        });
        Ok(Self { shared, waiting, _ends: ends })
    }

    pub fn give(&self, ways: &[String]) -> Result<(), String> {
        self.shared.give(ways).map_err(|error| error.to_string())
    }

    pub fn read(&self, way: &str) -> Result<OwnedFd, String> {
        self.shared.read(way).map_err(|error| error.to_string())
    }

    /// Only once for each. Whoever waits sees the end when the program closes it.
    pub fn write(&self, number: u32) -> Option<OwnedFd> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner).all.remove(&number)
    }
}

/// What the other thread needs.
struct Tells {
    connection: Connection,
    portal: String,
    session: OwnedObjectPath,
    waiting: Arc<Mutex<Waiting>>,
}

impl Tells {
    fn hear(&self, mut sharing: Sharing, end: &UnixStream) -> Result<(), String> {
        end.set_nonblocking(true).map_err(|error| error.to_string())?;
        loop {
            let all = sharing.wait(end.as_fd()).map_err(|error| error.to_string())?;
            // Nobody ever writes into it.
            if !matches!(io::Read::read(&mut &*end, &mut [0]), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
            {
                return Ok(());
            }
            for shares in all {
                self.tell(shares).map_err(|error| error.to_string())?;
            }
        }
    }

    fn tell(&self, shares: Shares) -> zbus::Result<()> {
        let to = Some(self.portal.as_str());
        match shares {
            Shares::Changed { ways, is_far } => {
                let about =
                    BTreeMap::from([("mime_types", Variant::from(ways)), ("session_is_owner", Variant::from(is_far))]);
                let about = (&self.session, about);
                zbus::block_on(self.connection.emit_signal(to, PLACE, NAME, "SelectionOwnerChanged", &about))
            }
            Shares::Wanted { way, to: file } => {
                let number = self.waiting.lock().unwrap_or_else(PoisonError::into_inner).add(file);
                let about = (&self.session, way, number);
                zbus::block_on(self.connection.emit_signal(to, PLACE, NAME, "SelectionTransfer", &about))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST, Waiting};

    #[test]
    fn a_program_that_never_answers_keeps_nobody_waiting() {
        let mut waiting = Waiting::default();
        let file = || std::fs::File::open("/dev/null").unwrap().into();
        let first = waiting.add(file());
        for _ in 0..MOST {
            waiting.add(file());
        }
        assert!(waiting.all.len() == MOST && !waiting.all.contains_key(&first));
    }
}
