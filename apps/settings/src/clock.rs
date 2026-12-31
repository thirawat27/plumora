//! The clock of the computer. systemd keeps it, or what others have in its place.

use std::collections::HashMap;

use zbus::{Connection, OwnedVariant};

const CLOCK: &str = "org.freedesktop.timedate1";
const PLACE: &str = "/org/freedesktop/timedate1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    /// Such as `Asia/Bangkok`.
    pub zone: String,
    /// Whether the time comes from the network, and whether it could.
    pub is_from_network: bool,
    pub can_be: bool,
    /// It has come from there.
    pub is_right: bool,
}

pub fn read(connection: &Connection) -> zbus::Result<Clock> {
    let about = Some("org.freedesktop.DBus.Properties");
    let told = zbus::block_on(connection.call_method(Some(CLOCK), PLACE, about, "GetAll", &(CLOCK,)))?.body();
    let told: HashMap<String, OwnedVariant> = told.deserialize()?;
    let is = |name: &str| told.get(name).and_then(|is| bool::try_from(&**is).ok()).unwrap_or_default();
    let zone = told.get("Timezone").and_then(|zone| <&str>::try_from(&**zone).ok()).unwrap_or("UTC").to_string();
    Ok(Clock { zone, is_from_network: is("NTP"), can_be: is("CanNTP"), is_right: is("NTPSynchronized") })
}

pub fn set_zone(connection: &Connection, zone: &str) -> zbus::Result<()> {
    call(connection, "SetTimezone", &(zone, true))
}

pub fn set_from_network(connection: &Connection, is: bool) -> zbus::Result<()> {
    call(connection, "SetNTP", &(is, true))
}

/// In millionths of a second since 1970.
pub fn set_time(connection: &Connection, time: i64) -> zbus::Result<()> {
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

    use super::{CLOCK, Clock, PLACE, read, set_from_network, set_time, set_zone};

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
        let clock = Clock { zone: "Etc/UTC".into(), is_from_network: true, can_be: true, is_right: false };
        let service = connection::Builder::address(bus.address.as_str())
            .name(CLOCK)
            .serve_at(PLACE, Timedate(clock.clone(), Arc::clone(&done)));
        let _service = zbus::block_on(service.build()).unwrap();
        let own = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
        assert_eq!(read(&own).unwrap(), clock);
        set_zone(&own, "Asia/Bangkok").unwrap();
        set_from_network(&own, false).unwrap();
        set_time(&own, 7).unwrap();
        let now = read(&own).unwrap();
        assert_eq!((now.zone.as_str(), now.is_from_network), ("Asia/Bangkok", false));
        assert!(set_zone(&own, "nowhere").is_err());
        assert_eq!(*done.lock().unwrap(), ["asks true", "time 7"]);
    }
}
