//! What programs ask for to share what is copied. Somebody has to allow it with the rest of the session.

use zbus::message::Header;
use zbus::wire::OwnedFd;
use zbus::{Connection, OwnedObjectPath, fdo};

use crate::common::{Values, is_from_portal};
use crate::sessions::Sessions;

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
