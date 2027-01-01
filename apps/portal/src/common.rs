//! What all that programs can ask here have in common.

use std::collections::HashMap;

use plumora_bus::BUS;
use zbus::message::Header;
use zbus::{Connection, OwnedVariant, Variant, fdo};

pub const PLACE: &str = "/org/freedesktop/portal/desktop";
/// The only one that may ask. It knows which program it is, and anybody else could say a wrong one.
pub const PORTAL: &str = "org.freedesktop.portal.Desktop";

pub type Values = HashMap<String, OwnedVariant>;
/// A number, and what comes with it.
pub type Answer = (u32, Values);

pub const GIVEN: u32 = 0;
pub const LEFT: u32 = 1;
pub const FAILED: u32 = 2;

/// Returns its name on the bus.
pub async fn is_from_portal(header: &Header<'_>, connection: &Connection) -> fdo::Result<String> {
    let refused = || fdo::Error::AccessDenied("only the portal may ask".into());
    let place = "/org/freedesktop/DBus";
    let owner = connection.call_method(Some(BUS), place, Some(BUS), "GetNameOwner", &(PORTAL,)).await;
    let owner: String = owner.map_err(|_| refused())?.body().deserialize()?;
    let is = header.sender().is_some_and(|sender| sender.as_str() == owner);
    if is { Ok(owner) } else { Err(refused()) }
}

/// Nothing if it is not there, or something else.
pub fn option<'a, T>(options: &'a Values, name: &str) -> Option<T>
where
    T: TryFrom<&'a Variant<'a>>,
{
    options.get(name).and_then(|value| T::try_from(&**value).ok())
}

/// Numbers, texts and lists of them have nothing that could go wrong: only files have, and there are none here.
pub fn put<'a>(values: &mut Values, name: &str, value: impl Into<Variant<'a>>) {
    if let Ok(value) = value.into().try_into() {
        values.insert(name.to_string(), value);
    }
}
