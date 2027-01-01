//! Showing screens and windows to others, such as in a call.

use plumora_link::CastWanted;
use zbus::message::Header;
use zbus::{Connection, OwnedObjectPath, fdo};

use crate::common::{Answer, Values, is_from_portal, option};
use crate::sessions::Sessions;

/// The numbers of the portal: a whole screen, a window.
const SCREENS: u32 = 1;
const WINDOWS: u32 = 2;
/// The pointer is not in the picture, or is a part of it.
const HIDDEN: u32 = 1;
const PART: u32 = 2;

pub struct ScreenCast(pub Sessions);

/// What a program asks for.
fn wish(options: &Values, wanted: &mut CastWanted) {
    // Without a word from it, it gets screens.
    let types = option(options, "types").unwrap_or(SCREENS);
    (wanted.screens, wanted.windows) = (types & SCREENS != 0, types & WINDOWS != 0);
    wanted.many = option(options, "multiple").unwrap_or(false);
    wanted.pointer = option::<u32>(options, "cursor_mode") == Some(PART);
}

#[zbus::interface(name = "org.freedesktop.impl.portal.ScreenCast")]
impl ScreenCast {
    async fn create_session(
        &self,
        _handle: OwnedObjectPath,
        session: OwnedObjectPath,
        program: &str,
        _options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        let portal = is_from_portal(&header, connection).await?;
        Ok(self.0.create(connection, (session, program), portal).await)
    }

    async fn select_sources(
        &self,
        _handle: OwnedObjectPath,
        session: OwnedObjectPath,
        _program: &str,
        options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        Ok(self.0.want(&session, &options, |wanted| wish(&options, wanted)))
    }

    #[expect(clippy::too_many_arguments, reason = "the portal asks like this")]
    async fn start(
        &self,
        handle: OwnedObjectPath,
        session: OwnedObjectPath,
        _program: &str,
        _window: &str,
        _options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        Ok(self.0.start(connection, (&handle, &session), |_, _| ()).await)
    }

    #[zbus(property)]
    fn available_source_types(&self) -> u32 {
        SCREENS | WINDOWS
    }

    #[zbus(property)]
    fn available_cursor_modes(&self) -> u32 {
        HIDDEN | PART
    }

    /// The first one in which something can be allowed for the next time.
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }
}
