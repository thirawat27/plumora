//! What is copied here can be pasted far away, and the other way round.

use std::collections::BTreeMap;
use std::io;
use std::os::fd::{AsFd, OwnedFd as File};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_surface::{Shared, Shares, Sharing};
use zbus::message::Header;
use zbus::wire::OwnedFd;
use zbus::{Connection, OwnedObjectPath, Variant, fdo};

use crate::common::{PLACE, Values, is_from_portal};
use crate::sessions::Sessions;

const NAME: &str = "org.freedesktop.impl.portal.Clipboard";
/// A program that never answers does not keep more than these waiting.
const MOST: usize = 64;
const AFTER: Duration = Duration::from_millis(300);

/// Where somebody waits for what comes from far away, by a number.
#[derive(Default)]
struct Waiting {
    last: u32,
    all: BTreeMap<u32, File>,
}

impl Waiting {
    fn add(&mut self, to: File) -> u32 {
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

    pub fn read(&self, way: &str) -> Result<File, String> {
        self.shared.read(way).map_err(|error| error.to_string())
    }

    /// Only once for each. Whoever waits sees the end when the program closes it.
    pub fn write(&self, number: u32) -> Option<File> {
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

pub struct Clipboard(pub Sessions);

fn failed(why: String) -> fdo::Error {
    fdo::Error::Failed(why)
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Clipboard")]
impl Clipboard {
    /// Before it begins. Somebody is asked for it with all the rest.
    async fn request_clipboard(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        is_from_portal(&header, connection).await?;
        self.0.want(&session, &Values::new(), |wanted| wanted.uses.clipboard = true);
        Ok(())
    }

    fn set_selection(
        &self,
        session: OwnedObjectPath,
        options: Values,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let ways = options.get("mime_types").and_then(|ways| ways.try_clone().ok());
        let ways = ways.and_then(|ways| Vec::<String>::try_from(ways).ok()).unwrap_or_default();
        self.0.board(&header, &session, |board| board.give(&ways))?.map_err(failed)
    }

    fn selection_write(
        &self,
        session: OwnedObjectPath,
        serial: u32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<OwnedFd> {
        let file = self.0.board(&header, &session, |board| board.write(serial))?;
        file.map(OwnedFd::from).ok_or_else(|| failed("nobody waits for this".into()))
    }

    /// One that could not be written is closed here, so that nobody waits for it.
    fn selection_write_done(
        &self,
        session: OwnedObjectPath,
        serial: u32,
        _is_done: bool,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.board(&header, &session, |board| board.write(serial)).map(drop)
    }

    fn selection_read(
        &self,
        session: OwnedObjectPath,
        way: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<OwnedFd> {
        self.0.board(&header, &session, |board| board.read(way))?.map(OwnedFd::from).map_err(failed)
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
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
