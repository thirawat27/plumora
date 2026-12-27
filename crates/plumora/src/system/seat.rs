//! What logind and the login manager can do beyond ending the session, and what holds that up.

use std::time::Duration;
use zbus::blocking::{Connection, Proxy, connection, proxy};
use zbus::proxy::CacheProperties;
use zbus::zvariant::OwnedObjectPath;

const LOGIND: [&str; 3] =
    ["org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager"];
/// LightDM and SDDM have the first one, GDM the second.
const SEAT: [&str; 2] = ["org.freedesktop.DisplayManager", "org.freedesktop.DisplayManager.Seat"];
const GDM: [&str; 3] = [
    "org.gnome.DisplayManager",
    "/org/gnome/DisplayManager/LocalDisplayFactory",
    "org.gnome.DisplayManager.LocalDisplayFactory",
];

/// A program that does not want the computer to end now, and what it says about that.
#[derive(Clone, Debug, PartialEq)]
pub struct Holder {
    pub name: String,
    pub reason: String,
}

/// Where else the computer can start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    pub firmware: bool,
    /// The other entries of its boot menu: as the menu calls them, and as people do.
    pub systems: Vec<(String, String)>,
    /// Whether somebody else can come while this session stays.
    pub others: bool,
}

/// Nobody waits longer for a service that does not answer.
fn bus() -> zbus::Result<Connection> {
    connection::Builder::system()?.method_timeout(Duration::from_secs(2)).build()
}

fn service(bus: &Connection, [name, place, kind]: [&'static str; 3]) -> zbus::Result<Proxy<'static>> {
    service_at(bus, name, place.to_string(), kind)
}

fn service_at(
    bus: &Connection,
    name: &'static str,
    place: String,
    kind: &'static str,
) -> zbus::Result<Proxy<'static>> {
    // Every property is asked for once.
    proxy::Builder::new(bus)
        .destination(name)?
        .path(place)?
        .interface(kind)?
        .cache_properties(CacheProperties::No)
        .build()
}

/// Who holds up the end of the computer. The reasons are words of programs.
pub fn holders() -> Vec<Holder> {
    type Inhibitor = (String, String, String, String, u32, u32);
    let ask = || service(&bus()?, LOGIND)?.call::<_, _, Vec<Inhibitor>>("ListInhibitors", &());
    let all = ask().inspect_err(|error| eprintln!("logind does not say who holds up the end: {error}"));
    let all = all.unwrap_or_default().into_iter();
    all.filter_map(|(what, who, why, mode, ..)| read_holder(&what, &who, &why, &mode)).collect()
}

/// Those that only want a moment do not count: logind gives it to them.
fn read_holder(what: &str, who: &str, why: &str, mode: &str) -> Option<Holder> {
    if !what.split(':').any(|what| what == "shutdown") || !mode.starts_with("block") {
        return None;
    }
    Some(Holder { name: clean(who), reason: clean(why) })
}

fn clean(text: &str) -> String {
    let line: String = text.chars().take(200).map(|c| if c.is_control() { ' ' } else { c }).collect();
    line.trim().to_string()
}

pub fn ways() -> Ways {
    let Ok(bus) = bus() else { return Ways::default() };
    let can = |question: &str| {
        let answer = service(&bus, LOGIND).and_then(|logind| logind.call::<_, _, String>(question, &()));
        // With "challenge" it asks for the password.
        answer.is_ok_and(|answer| answer == "yes" || answer == "challenge")
    };
    let entries = || service(&bus, LOGIND)?.get_property::<Vec<String>>("BootLoaderEntries");
    let systems = if can("CanRebootToBootLoaderEntry") { entries().unwrap_or_default() } else { Vec::new() };
    Ways {
        firmware: can("CanRebootToFirmwareSetup"),
        systems: read_systems(&systems),
        others: can_switch(&bus),
    }
}

/// More would be no choice but a list.
const MOST: usize = 3;

fn read_systems(entries: &[String]) -> Vec<(String, String)> {
    let named = |entry: &String| {
        // It becomes a word of a command.
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
        if entry.is_empty() || entry.starts_with('-') || entry.len() > 200 || !entry.chars().all(is_plain) {
            return None;
        }
        let name = match entry.as_str() {
            "auto-windows" => "Windows".to_string(),
            "auto-osx" => "macOS".to_string(),
            // The firmware has its own place, and the others are no systems.
            own if own.starts_with("auto-") => return None,
            own => own.strip_suffix(".conf").or(own.strip_suffix(".efi")).unwrap_or(own).to_string(),
        };
        Some((entry.clone(), name))
    };
    let mut systems: Vec<_> = entries.iter().filter_map(named).collect();
    // Other systems before the kernels of this one.
    systems.sort_by_key(|(entry, _)| !entry.starts_with("auto-"));
    systems.truncate(MOST);
    systems
}

fn seat(bus: &Connection) -> Option<Proxy<'static>> {
    let place = std::env::var("XDG_SEAT_PATH").ok()?;
    service_at(bus, SEAT[0], place, SEAT[1]).ok()
}

fn has_gdm(bus: &Connection) -> bool {
    let names = zbus::blocking::fdo::DBusProxy::new(bus);
    let name = zbus::names::BusName::try_from(GDM[0]);
    names.is_ok_and(|names| name.is_ok_and(|name| names.name_has_owner(name).unwrap_or_default()))
}

/// greetd has no such thing: it waits until the session has ended.
fn can_switch(bus: &Connection) -> bool {
    let seat = seat(bus).and_then(|seat| seat.get_property::<bool>("CanSwitch").ok());
    seat.unwrap_or_else(|| has_gdm(bus))
}

/// Shows the login while this session stays. It has to be locked before.
pub fn switch() -> zbus::Result<()> {
    let bus = bus()?;
    if let Some(seat) = seat(&bus) {
        return seat.call("SwitchToGreeter", &());
    }
    service(&bus, GDM)?.call::<_, _, OwnedObjectPath>("CreateTransientDisplay", &()).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_who_blocks_the_end_is_named() {
        let holder = |what, mode| read_holder(what, "Update\n", " Packages are installed\u{1b}", mode);
        let expected = Holder { name: "Update".into(), reason: "Packages are installed".into() };
        assert_eq!(holder("sleep:shutdown", "block"), Some(expected.clone()));
        assert_eq!(holder("shutdown", "block-weak"), Some(expected));
        assert_eq!(holder("shutdown", "delay"), None);
        assert_eq!(holder("sleep:idle", "block"), None);
        assert_eq!(read_holder("shutdown", &"a".repeat(9000), "", "block").unwrap().name.len(), 200);
    }

    #[test]
    fn other_systems_have_their_names() {
        let entries = ["6.12.conf", "auto-reboot-to-firmware-setup", "auto-windows", "--force", "a b", "x;y"];
        let entries = entries.map(str::to_string);
        let pair = |entry: &str, name: &str| (entry.to_string(), name.to_string());
        assert_eq!(read_systems(&entries), [pair("auto-windows", "Windows"), pair("6.12.conf", "6.12")]);
        assert!(read_systems(&[]).is_empty());
        let many: Vec<String> = (0..50).map(|number| format!("{number}.conf")).collect();
        assert_eq!(read_systems(&many).len(), MOST);
    }
}
