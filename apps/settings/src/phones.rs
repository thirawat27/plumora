//! Phones and other computers, as KDE Connect knows them.

use std::collections::HashMap;

use zbus::{Connection, Message, OwnedVariant};

const NAME: &str = "org.kde.kdeconnect";
const PLACE: &str = "/modules/kdeconnect";
const DAEMON: &str = "org.kde.kdeconnect.daemon";
const DEVICE: &str = "org.kde.kdeconnect.device";
/// More than anybody has.
const MOST: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pair {
    No,
    /// It was asked from here.
    Asked,
    /// It asks us.
    Asks,
    Yes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    pub id: String,
    pub name: String,
    pub pair: Pair,
    pub is_near: bool,
    /// Both show the same while they get to know each other.
    pub code: String,
    pub battery: Option<u8>,
    pub can_ring: bool,
}

/// All that are near, and those that were joined before.
pub fn read(connection: &Connection) -> zbus::Result<Vec<Phone>> {
    let ids: Vec<String> = call(connection, "", DAEMON, "devices", &(false, false))?.body().deserialize()?;
    let mut phones: Vec<_> = ids.into_iter().take(MOST).filter_map(|id| phone(connection, id).ok()).collect();
    phones.retain(|phone| phone.is_near || phone.pair != Pair::No);
    phones.sort_by_key(|phone| (phone.pair == Pair::No, !phone.is_near, phone.name.to_lowercase()));
    Ok(phones)
}

fn phone(connection: &Connection, id: String) -> zbus::Result<Phone> {
    let is = all_of(connection, &device(&id), DEVICE)?;
    let has = |name: &str| is.get(name).is_some_and(|value| bool::try_from(&**value) == Ok(true));
    let text = |name: &str| is.get(name).and_then(|value| <&str>::try_from(&**value).ok()).unwrap_or_default();
    let pair = if has("isPaired") || has("isTrusted") {
        Pair::Yes
    } else if has("isPairRequestedByPeer") {
        Pair::Asks
    } else if has("isPairRequested") {
        Pair::Asked
    } else {
        Pair::No
    };
    let is_near = has("isReachable");
    let is_joined = is_near && pair == Pair::Yes;
    // Only some have these, and none before it is joined.
    let part = |name: &str| {
        let place = format!("{}/{name}", device(&id));
        is_joined.then(|| all_of(connection, &place, &format!("{DEVICE}.{name}")).ok()).flatten()
    };
    let charge = part("battery").and_then(|is| i32::try_from(&**is.get("charge")?).ok());
    let battery = charge.and_then(|charge| u8::try_from(charge).ok()).filter(|charge| *charge <= 100);
    Ok(Phone {
        name: text("name").to_string(),
        code: text("verificationKey").to_string(),
        can_ring: part("findmyphone").is_some(),
        id,
        pair,
        is_near,
        battery,
    })
}

#[derive(Clone, Copy, Debug)]
pub enum Does {
    Join,
    Accept,
    /// Also what was asked from here or from there.
    Leave(Pair),
    Ring,
}

pub fn act(connection: &Connection, id: &str, does: Does) -> zbus::Result<()> {
    let place = device(id);
    match does {
        Does::Join => call(connection, &place, DEVICE, "requestPairing", &()),
        Does::Accept => call(connection, &place, DEVICE, "acceptPairing", &()),
        Does::Leave(Pair::Yes) => call(connection, &place, DEVICE, "unpair", &()),
        Does::Leave(_) => call(connection, &place, DEVICE, "cancelPairing", &()),
        Does::Ring => call(connection, &format!("{place}/findmyphone"), &format!("{DEVICE}.findmyphone"), "ring", &()),
    }
    .map(drop)
}

fn device(id: &str) -> String {
    format!("/devices/{id}")
}

fn all_of(connection: &Connection, place: &str, interface: &str) -> zbus::Result<HashMap<String, OwnedVariant>> {
    call(connection, place, "org.freedesktop.DBus.Properties", "GetAll", &(interface,))?.body().deserialize()
}

fn call<B>(connection: &Connection, place: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    let place = format!("{PLACE}{place}");
    zbus::block_on(connection.call_method(Some(NAME), place.as_str(), Some(interface), what, about))
}
