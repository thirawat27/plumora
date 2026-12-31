//! What hangs on Thunderbolt and USB4, as bolt knows it. Such a device can reach the memory, so the person says which
//! ones may.

use std::collections::HashMap;

use zbus::{Connection, Message, OwnedObjectPath, OwnedVariant};

const NAME: &str = "org.freedesktop.bolt";
const PLACE: &str = "/org/freedesktop/bolt";
const MANAGER: &str = "org.freedesktop.bolt1.Manager";
const DEVICE: &str = "org.freedesktop.bolt1.Device";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thing {
    pub id: String,
    pub name: String,
    pub is_there: bool,
    pub may: bool,
    /// It may again whenever it comes.
    pub is_kept: bool,
}

/// Nothing where the computer has no such socket.
pub fn read(connection: &Connection) -> zbus::Result<Option<Vec<Thing>>> {
    let paths = |what: &str| -> zbus::Result<Vec<OwnedObjectPath>> {
        call(connection, PLACE, MANAGER, what, &())?.body().deserialize()
    };
    if paths("ListDomains")?.is_empty() {
        return Ok(None);
    }
    let mut things = Vec::new();
    for path in paths("ListDevices")? {
        // It can have gone since.
        let told = call(connection, path.as_str(), "org.freedesktop.DBus.Properties", "GetAll", &(DEVICE,));
        let is = told.and_then(|told| told.body().deserialize::<HashMap<String, OwnedVariant>>());
        things.extend(is.ok().and_then(|is| thing(&is)));
    }
    things.sort_by_key(|thing| (!thing.is_there, thing.name.to_lowercase()));
    Ok(Some(things))
}

/// Nothing for the computer itself, which is one of them.
fn thing(is: &HashMap<String, OwnedVariant>) -> Option<Thing> {
    let text = |name: &str| is.get(name).and_then(|value| <&str>::try_from(&**value).ok()).unwrap_or_default();
    if text("Type") == "host" {
        return None;
    }
    let label = text("Label");
    let name = if label.is_empty() { format!("{} {}", text("Vendor"), text("Name")) } else { label.to_string() };
    let status = text("Status");
    Some(Thing {
        id: text("Uid").to_string(),
        name: name.trim().to_string(),
        is_there: !["", "unknown", "disconnected"].contains(&status),
        may: status.starts_with("authorized"),
        is_kept: is.get("Stored").is_some_and(|value| bool::try_from(&**value) == Ok(true)),
    })
}

/// Now, and whenever it comes again.
pub fn allow(connection: &Connection, id: &str) -> zbus::Result<()> {
    call(connection, PLACE, MANAGER, "EnrollDevice", &(id, "auto", "")).map(drop)
}

pub fn forget(connection: &Connection, id: &str) -> zbus::Result<()> {
    call(connection, PLACE, MANAGER, "ForgetDevice", &(id,)).map(drop)
}

fn call<B>(connection: &Connection, place: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(NAME), place, Some(interface), what, about))
}

#[cfg(test)]
mod tests {
    use zbus::{OwnedVariant, Str};

    use super::{Thing, thing};

    #[test]
    fn the_computer_is_no_device_and_a_label_is_the_name() {
        let is = |all: &[(&str, &str)]| {
            let value = |text: &str| OwnedVariant::from(Str::from(text.to_string()));
            thing(&all.iter().map(|(name, text)| (name.to_string(), value(text))).collect())
        };
        assert_eq!(is(&[("Type", "host"), ("Name", "Laptop")]), None);
        let dock = [("Type", "peripheral"), ("Uid", "a"), ("Vendor", "CalDigit"), ("Name", "TS4")];
        let wanted = Thing { id: "a".into(), name: "CalDigit TS4".into(), is_there: false, may: false, is_kept: false };
        assert_eq!(is(&dock), Some(wanted.clone()));
        let there = [&dock[..], &[("Status", "connected"), ("Label", "Desk")]].concat();
        assert_eq!(is(&there), Some(Thing { name: "Desk".into(), is_there: true, ..wanted.clone() }));
        let allowed = [&dock[..], &[("Status", "authorized")]].concat();
        assert_eq!(is(&allowed), Some(Thing { is_there: true, may: true, ..wanted }));
    }
}
