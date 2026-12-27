//! Thunderbolt devices and who lets them in: bolt.

use super::wires::{self, Facts, Service};
use std::path::Path;
use zbus::blocking::Connection;
use zbus::proxy::MethodFlags;
use zbus::zvariant::OwnedObjectPath;

pub const BOLT: Service = ["org.freedesktop.bolt", "/org/freedesktop/bolt", "org.freedesktop.bolt1.Manager"];
const DEVICE: &str = "org.freedesktop.bolt1.Device";

/// Nobody has a hundred of them.
const MOST: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thunder {
    path: String,
    pub uid: String,
    pub name: String,
    pub is_here: bool,
    pub is_allowed: bool,
    /// Whether it may come again without a question.
    pub is_known: bool,
}

impl Thunder {
    fn of(path: &str, facts: &Facts) -> Option<Self> {
        // The computer itself is in the list too.
        if wires::word(facts, "Type") != "peripheral" {
            return None;
        }
        let status = wires::word(facts, "Status");
        let label = Some(wires::word(facts, "Label")).filter(|label| !label.is_empty());
        let name = || format!("{} {}", wires::word(facts, "Vendor"), wires::word(facts, "Name"));
        Some(Self {
            path: path.to_string(),
            uid: wires::word(facts, "Uid"),
            name: label.unwrap_or_else(name).trim().to_string(),
            // One that is just coming has nothing to ask yet.
            is_here: !matches!(&status[..], "" | "unknown" | "disconnected" | "connecting"),
            is_allowed: status.starts_with("authoriz"),
            is_known: wires::is_so(facts, "Stored"),
        })
    }

    /// Whether somebody has to say if it may do something.
    pub fn is_new(&self) -> bool {
        self.is_here && !self.is_allowed && !self.is_known && !self.uid.is_empty()
    }
}

/// Whether the computer can have such devices. Without one the service does not even start.
pub fn is_there() -> bool {
    Path::new("/sys/bus/thunderbolt/devices").read_dir().is_ok_and(|mut all| all.next().is_some())
}

/// All devices that the service knows, and `None` without it.
pub fn devices(bus: &Connection) -> Option<Vec<Thunder>> {
    // The service ends when nobody needs it, and comes again for this question.
    let paths: Vec<OwnedObjectPath> = if is_there() {
        wires::call_with(bus, BOLT, "ListDevices", MethodFlags::AllowInteractiveAuth, &()).ok()?
    } else {
        wires::call(bus, BOLT, "ListDevices", &()).ok()?
    };
    let device = |path: &OwnedObjectPath| {
        Thunder::of(path.as_str(), &wires::facts(bus, [BOLT[0], path.as_str(), DEVICE])?)
    };
    let mut all: Vec<Thunder> = paths.iter().take(MOST).filter_map(device).collect();
    all.sort_by_key(|device| (!device.is_here, device.name.to_lowercase()));
    Some(all)
}

/// Lets it in, this time or from now on. The system can ask for the password first.
pub fn allow(device: &Thunder, always: bool) -> zbus::Result<()> {
    let (bus, flag) = (wires::patient_bus()?, MethodFlags::AllowInteractiveAuth);
    if always {
        let words = (&device.uid, "auto", "");
        return wires::call_with::<_, OwnedObjectPath>(&bus, BOLT, "EnrollDevice", flag, &words).map(|_| ());
    }
    wires::call_with(&bus, [BOLT[0], &device.path, DEVICE], "Authorize", flag, &("",))
}

/// It has to ask again the next time.
pub fn forget(device: &Thunder) -> zbus::Result<()> {
    let bus = wires::patient_bus()?;
    wires::call_with(&bus, BOLT, "ForgetDevice", MethodFlags::AllowInteractiveAuth, &(&device.uid,))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{OwnedValue, Value};

    #[test]
    fn only_a_stranger_has_to_be_let_in() {
        let device = |kind: &str, status: &str, stored: bool| {
            let words =
                [("Type", kind), ("Status", status), ("Vendor", "CalDigit"), ("Name", "TS4\n"), ("Uid", "u")];
            let mut facts: Facts = words
                .map(|(name, word)| (name.to_string(), OwnedValue::try_from(Value::from(word)).unwrap()))
                .into();
            facts.insert("Stored".to_string(), OwnedValue::from(stored));
            Thunder::of("/d", &facts)
        };
        let new = device("peripheral", "connected", false).unwrap();
        assert!(new.is_new() && new.is_here && !new.is_allowed);
        assert_eq!(new.name, "CalDigit TS4");
        for (status, stored) in
            [("authorized", false), ("connected", true), ("disconnected", false), ("", false)]
        {
            assert!(!device("peripheral", status, stored).unwrap().is_new(), "{status}");
        }
        assert_eq!(device("host", "authorized", true), None);
        assert_eq!(Thunder::of("/d", &Facts::new()), None);
    }
}
