//! logind lets whoever sits at the computer change the light, and nobody else.

use std::time::Duration;

use zbus::{Connection, connection};

const LOGIND: &str = "org.freedesktop.login1";
/// The one of whoever asks.
const SESSION: &str = "/org/freedesktop/login1/session/auto";
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Logind {
    address: Option<String>,
    /// From the first time on.
    bus: Option<Connection>,
}

impl Logind {
    pub fn new(address: Option<String>) -> Self {
        Self { address, bus: None }
    }

    pub fn set(&mut self, lamp: &str, light: u32) -> zbus::Result<()> {
        // One that has ended is of no use any more.
        let bus = match self.bus.take() {
            Some(bus) => bus,
            None => {
                let address = self.address.as_deref();
                let builder = address.map_or_else(connection::Builder::system, connection::Builder::address);
                zbus::block_on(builder.method_timeout(PATIENCE).build())?
            }
        };
        let interface = Some("org.freedesktop.login1.Session");
        let about = ("backlight", lamp, light);
        zbus::block_on(bus.call_method(Some(LOGIND), SESSION, interface, "SetBrightness", &about))?;
        self.bus = Some(bus);
        Ok(())
    }
}
