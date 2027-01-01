//! The clock of the computer. systemd keeps it, or what others have in its place. Where nobody does, it is asked and
//! set as an administrator would.

use std::collections::HashMap;

use zbus::{Connection, OwnedVariant};

use crate::plain_clock;
pub use crate::plain_clock::Clock;
use crate::service::{Why, change_on_bus, read_on_bus};

const CLOCK: &str = "org.freedesktop.timedate1";
const PLACE: &str = "/org/freedesktop/timedate1";

pub fn read() -> Result<Clock, Why> {
    match read_on_bus(read_kept) {
        Err(Why::Missing) => Ok(plain_clock::read()),
        told => told,
    }
}

pub fn set_zone(zone: &str) -> Result<(), Why> {
    or_else(change_on_bus(|bus| set_kept_zone(bus, zone)), || plain_clock::set_zone(zone))
}

pub fn set_from_network(is: bool) -> Result<(), Why> {
    or_else(change_on_bus(|bus| set_kept_network(bus, is)), || plain_clock::set_from_network(is))
}

/// In millionths of a second since 1970.
pub fn set_time(time: i64) -> Result<(), Why> {
    or_else(change_on_bus(|bus| set_kept_time(bus, time)), || plain_clock::set_time(time))
}

fn or_else(done: Result<(), Why>, by_hand: impl FnOnce() -> Result<(), Why>) -> Result<(), Why> {
    if done == Err(Why::Missing) { by_hand() } else { done }
}

fn read_kept(connection: &Connection) -> zbus::Result<Clock> {
    let about = Some("org.freedesktop.DBus.Properties");
    let told = zbus::block_on(connection.call_method(Some(CLOCK), PLACE, about, "GetAll", &(CLOCK,)))?.body();
    let told: HashMap<String, OwnedVariant> = told.deserialize()?;
    let is = |name: &str| told.get(name).and_then(|is| bool::try_from(&**is).ok()).unwrap_or_default();
    let zone = told.get("Timezone").and_then(|zone| <&str>::try_from(&**zone).ok()).unwrap_or("UTC").to_string();
    Ok(Clock { zone, is_from_network: is("NTP"), can_be: is("CanNTP"), is_right: Some(is("NTPSynchronized")) })
}

fn set_kept_zone(connection: &Connection, zone: &str) -> zbus::Result<()> {
    call(connection, "SetTimezone", &(zone, true))
}

fn set_kept_network(connection: &Connection, is: bool) -> zbus::Result<()> {
    call(connection, "SetNTP", &(is, true))
}

fn set_kept_time(connection: &Connection, time: i64) -> zbus::Result<()> {
    call(connection, "SetTime", &(time, false, true))
}

fn call<B>(connection: &Connection, what: &str, about: &B) -> zbus::Result<()>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(CLOCK), PLACE, Some(CLOCK), what, about)).map(drop)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use plumora_bus::Trial;
    use zbus::{connection, fdo};

    use super::{CLOCK, Clock, PLACE, read_kept, set_kept_network, set_kept_time, set_kept_zone};

    struct Timedate(Clock, Arc<Mutex<Vec<String>>>);

    #[zbus::interface(name = "org.freedesktop.timedate1")]
    impl Timedate {
        #[zbus(property)]
        fn timezone(&self) -> &str {
            &self.0.zone
        }

        #[zbus(property, name = "NTP")]
        fn network(&self) -> bool {
            self.0.is_from_network
        }

        #[zbus(property, name = "CanNTP")]
        fn can(&self) -> bool {
            true
        }

        #[zbus(name = "SetTimezone")]
        fn set_zone(&mut self, zone: &str, asks: bool) -> fdo::Result<()> {
            if !zone.contains('/') {
                return Err(fdo::Error::InvalidArgs("no such zone".into()));
            }
            self.0.zone = zone.into();
            self.1.lock().unwrap().push(format!("asks {asks}"));
            Ok(())
        }

        #[zbus(name = "SetNTP")]
        fn set_network(&mut self, is: bool, _asks: bool) {
            self.0.is_from_network = is;
        }

        fn set_time(&self, time: i64, _is_relative: bool, _asks: bool) {
            self.1.lock().unwrap().push(format!("time {time}"));
        }
    }

    #[test]
    fn the_clock_is_read_and_set() {
        let (bus, done) = (Trial::new(), Arc::new(Mutex::new(Vec::new())));
        let clock = Clock { zone: "Etc/UTC".into(), is_from_network: true, can_be: true, is_right: Some(false) };
        let service = connection::Builder::address(bus.address.as_str())
            .name(CLOCK)
            .serve_at(PLACE, Timedate(clock.clone(), Arc::clone(&done)));
        let _service = zbus::block_on(service.build()).unwrap();
        let own = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
        assert_eq!(read_kept(&own).unwrap(), clock);
        set_kept_zone(&own, "Asia/Bangkok").unwrap();
        set_kept_network(&own, false).unwrap();
        set_kept_time(&own, 7).unwrap();
        let now = read_kept(&own).unwrap();
        assert_eq!((now.zone.as_str(), now.is_from_network), ("Asia/Bangkok", false));
        assert!(set_kept_zone(&own, "nowhere").is_err());
        assert_eq!(*done.lock().unwrap(), ["asks true", "time 7"]);
    }
}
