//! Using the computer from far away, and seeing it if the program wants that, too.

use plumora_link::{Began, CastDoes, CastWanted, Uses};
use zbus::message::Header;
use zbus::wire::OwnedFd;
use zbus::{Connection, OwnedObjectPath, fdo};

use crate::common::{Answer, Values, is_from_portal, option, put};
use crate::sessions::Sessions;

/// The numbers of the portal: the keyboard, the pointer.
const KEYS: u32 = 1;
const POINTER: u32 = 2;

pub struct RemoteDesktop(pub Sessions);

fn given(began: &Began, values: &mut Values) {
    let keys = if began.uses.keys { KEYS } else { 0 };
    let pointer = if began.uses.pointer { POINTER } else { 0 };
    put(values, "devices", keys | pointer);
    put(values, "clipboard_enabled", began.uses.clipboard);
}

#[zbus::interface(name = "org.freedesktop.impl.portal.RemoteDesktop")]
impl RemoteDesktop {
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

    async fn select_devices(
        &self,
        _handle: OwnedObjectPath,
        session: OwnedObjectPath,
        _program: &str,
        options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        // Without a word from it, it gets all.
        let types = option(&options, "types").unwrap_or(KEYS | POINTER);
        let uses = Uses { keys: types & KEYS != 0, pointer: types & POINTER != 0, clipboard: false };
        // It can have asked for the clipboard before.
        let change = |wanted: &mut CastWanted| wanted.uses = Uses { clipboard: wanted.uses.clipboard, ..uses };
        Ok(self.0.want(&session, &options, change))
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
        Ok(self.0.start(connection, (&handle, &session), given).await)
    }

    fn notify_pointer_motion(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        x: f64,
        y: f64,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.does(&header, &session, &CastDoes::Move(x, y))
    }

    fn notify_pointer_motion_absolute(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        stream: u32,
        x: f64,
        y: f64,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.does(&header, &session, &CastDoes::MoveTo { stream, x, y })
    }

    fn notify_pointer_button(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        button: i32,
        state: u32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.does(&header, &session, &CastDoes::Button { button: positive(button)?, is_down: state == 1 })
    }

    fn notify_pointer_axis(
        &self,
        session: OwnedObjectPath,
        options: Values,
        x: f64,
        y: f64,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let is_over = option(&options, "finish").unwrap_or(false);
        self.0.does(&header, &session, &CastDoes::Scroll { x, y, is_over })
    }

    fn notify_pointer_axis_discrete(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        axis: u32,
        steps: i32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.does(&header, &session, &CastDoes::Turn { is_across: axis == 1, steps })
    }

    fn notify_keyboard_keycode(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        key: i32,
        state: u32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.does(&header, &session, &CastDoes::Key { key: positive(key)?, is_down: state == 1 })
    }

    fn notify_keyboard_keysym(
        &self,
        session: OwnedObjectPath,
        _options: Values,
        sign: i32,
        state: u32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        self.0.does(&header, &session, &CastDoes::Sign { sign: positive(sign)?, is_down: state == 1 })
    }

    /// From now on everything comes through this, and not over the bus.
    #[zbus(name = "ConnectToEIS")]
    fn connect_to_eis(
        &self,
        session: OwnedObjectPath,
        _program: &str,
        _options: Values,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<OwnedFd> {
        self.0.hands(&header, &session).map(OwnedFd::from)
    }

    #[zbus(property)]
    fn available_device_types(&self) -> u32 {
        KEYS | POINTER
    }

    /// From 2 on programs can come with libei.
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

fn positive(number: i32) -> fdo::Result<u32> {
    u32::try_from(number).map_err(|_| fdo::Error::InvalidArgs("there is no such key".into()))
}
