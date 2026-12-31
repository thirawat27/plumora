//! The light below the keys. Newer versions of UPower have one for each keyboard, and not all of them have one for all
//! together.

use plumora_link::Light;
use zbus::{Connection, OwnedObjectPath};

use crate::battery::{MOST, PLACE, UPOWER, question};

const NAME: &str = "org.freedesktop.UPower.KbdBacklight";
const ALL: &str = "/org/freedesktop/UPower/KbdBacklight";

/// It, and its path.
pub fn ask(connection: &Connection) -> Option<(String, Light)> {
    let look = |path: &str| {
        let number =
            |what: &str| -> Option<u32> { question::<i32>(connection, path, NAME, what).ok()?.try_into().ok() };
        let most = number("GetMaxBrightness").filter(|most| *most > 0)?;
        let now = number("GetBrightness")?.min(most);
        Some((path.to_string(), Light { now, most }))
    };
    look(ALL).or_else(|| {
        let all: Vec<OwnedObjectPath> = question(connection, PLACE, UPOWER, "EnumerateKbdBacklights").ok()?;
        all.iter().take(MOST).find_map(|path| look(path.as_str()))
    })
}

pub fn set(connection: &Connection, path: &str, now: u32) -> zbus::Result<()> {
    let now = i32::try_from(now).unwrap_or(i32::MAX);
    zbus::block_on(connection.call_method(Some(UPOWER), path, Some(NAME), "SetBrightness", &(now,)))?;
    Ok(())
}
