//! What BlueZ has: the radios of the computer, and the devices that they know or hear. Whatever is not as it should be
//! counts as not said.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::HashMap;

use plumora_base::clean;
use plumora_link::{BlueDevice, Bluetooth, Kind};
use zbus::{OwnedVariant, Variant};

pub const BLUEZ: &str = "org.bluez";
pub const ADAPTER: &str = "org.bluez.Adapter1";
pub const DEVICE: &str = "org.bluez.Device1";
pub const BATTERY: &str = "org.bluez.Battery1";

pub type Values = HashMap<String, OwnedVariant>;
/// Everything that an object has, by the names of its interfaces.
pub type Interfaces = HashMap<String, Values>;

/// In a full train there are hundreds, and nobody reads them.
const MOST: usize = 64;

/// The objects by their paths, in the same order each time.
#[derive(Default)]
pub struct World {
    pub is_there: bool,
    all: BTreeMap<String, Interfaces>,
}

impl World {
    pub fn come(&mut self, path: &str, interfaces: Interfaces) {
        self.all.entry(path.into()).or_default().extend(interfaces);
    }

    pub fn go(&mut self, path: &str, interfaces: &[String]) {
        if let Some(it) = self.all.get_mut(path) {
            it.retain(|name, _| !interfaces.contains(name));
            if it.is_empty() {
                self.all.remove(path);
            }
        }
    }

    pub fn change(&mut self, path: &str, interface: &str, values: Values, gone: &[String]) {
        if let Some(known) = self.all.get_mut(path).and_then(|it| it.get_mut(interface)) {
            known.retain(|name, _| !gone.contains(name));
            known.extend(values);
        }
    }

    /// The radio that counts: one that is on, or the first one.
    pub fn adapter(&self) -> Option<&str> {
        let all = || self.all.iter().filter_map(|(path, it)| Some((path.as_str(), it.get(ADAPTER)?)));
        all().find(|(_, it)| flag(it, "Powered")).or_else(|| all().next()).map(|(path, _)| path)
    }

    fn devices(&self) -> impl Iterator<Item = (&str, &Values, &Interfaces)> {
        let adapter = self.adapter().unwrap_or_default();
        let device = |(path, it)| Some((String::as_str(path), Interfaces::get(it, DEVICE)?, it));
        self.all.iter().filter_map(device).filter(move |(_, it, _)| word(it, "Adapter") == adapter)
    }

    /// The path of the device with this address, and whether it is known.
    pub fn device(&self, id: &str) -> Option<(&str, bool)> {
        let is = |(_, it, _): &(&str, &Values, &Interfaces)| word(it, "Address") == id;
        self.devices().find(is).map(|(path, it, _)| (path, flag(it, "Paired")))
    }

    pub fn told(&self) -> Bluetooth {
        let radio = self.adapter().and_then(|path| self.all.get(path)?.get(ADAPTER));
        let mut devices: Vec<_> = self.devices().filter_map(|(_, it, all)| device(it, all)).collect();
        devices
            .sort_by_cached_key(|it| (Reverse(it.is_on), Reverse(it.is_known), it.name.to_lowercase(), it.id.clone()));
        devices.truncate(MOST);
        Bluetooth {
            is_there: self.is_there,
            is_on: radio.map(|it| flag(it, "Powered")),
            devices,
            ..Bluetooth::default()
        }
    }
}

fn device(it: &Values, all: &Interfaces) -> Option<BlueDevice> {
    let is_known = flag(it, "Paired");
    let is_heard = matches!(get(it, "RSSI"), Some(Variant::I16(_)));
    let name = clean(word(it, "Alias"));
    // BlueZ makes a name from the address for those that have none. Most of them are things of the neighbors.
    let has_name = !clean(word(it, "Name")).is_empty();
    if !is_known && !(is_heard && has_name) || word(it, "Address").is_empty() {
        return None;
    }
    let level = match all.get(BATTERY).and_then(|it| get(it, "Percentage")) {
        Some(Variant::U8(level)) => Some((*level).min(100)),
        _ => None,
    };
    let (id, is_on) = (word(it, "Address").to_string(), flag(it, "Connected"));
    Some(BlueDevice { id, name, kind: kind(word(it, "Icon")), is_known, is_on, level })
}

/// The names are those of icons.
fn kind(icon: &str) -> Kind {
    match icon {
        "input-mouse" => Kind::Mouse,
        "input-keyboard" => Kind::Keyboard,
        "input-gaming" => Kind::Game,
        "input-tablet" => Kind::Pen,
        "phone" => Kind::Phone,
        "audio-headset" | "audio-headphones" => Kind::Headset,
        "audio-card" | "multimedia-player" => Kind::Speaker,
        _ => Kind::Other,
    }
}

fn get<'a>(values: &'a Values, name: &str) -> Option<&'a Variant<'a>> {
    values.get(name).map(|value| &**value)
}

fn flag(values: &Values, name: &str) -> bool {
    matches!(get(values, name), Some(Variant::Bool(true)))
}

/// A text or the path of an object.
fn word<'a>(values: &'a Values, name: &str) -> &'a str {
    match get(values, name) {
        Some(Variant::Str(word)) => word.as_str(),
        Some(Variant::ObjectPath(path)) => path.as_str(),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::Kind;
    use zbus::{ObjectPath, OwnedVariant, Variant};

    use super::{ADAPTER, BATTERY, DEVICE, Interfaces, Values, World};

    fn values<const N: usize>(all: [(&str, Variant<'static>); N]) -> Values {
        all.map(|(name, is)| (name.to_string(), OwnedVariant::try_from(is).unwrap())).into()
    }

    fn with(interface: &str, is: Values) -> Interfaces {
        [(interface.to_string(), is)].into()
    }

    fn device(address: &str, name: &str, more: Values) -> Interfaces {
        let adapter = ObjectPath::try_from("/hci0").unwrap();
        let mut all = values([
            ("Address", address.to_string().into()),
            ("Name", name.to_string().into()),
            ("Alias", name.to_string().into()),
            ("Adapter", adapter.into()),
        ]);
        all.extend(more);
        with(DEVICE, all)
    }

    #[test]
    fn known_ones_stay_and_others_have_to_be_heard() {
        let mut world = World::default();
        assert!(world.told().is_on.is_none() && world.adapter().is_none());
        world.come("/hci0", with(ADAPTER, values([("Powered", true.into())])));
        world.come("/hci0/a", device("A", "Zed", values([("Paired", true.into()), ("Icon", "input-mouse".into())])));
        world.come("/hci0/a", with(BATTERY, values([("Percentage", 80_u8.into())])));
        world.come("/hci0/b", device("B", "Phone\n", values([("RSSI", (-60_i16).into())])));
        world.come("/hci0/c", device("C", "", values([("RSSI", (-60_i16).into())])));
        world.come("/hci0/d", device("D", "Gone", Values::new()));
        let told = world.told();
        let names: Vec<_> = told.devices.iter().map(|it| (it.name.as_str(), it.kind, it.level)).collect();
        assert_eq!(names, [("Zed", Kind::Mouse, Some(80)), ("Phone", Kind::Other, None)]);
        assert_eq!(world.device("B"), Some(("/hci0/b", false)));

        world.change("/hci0/b", DEVICE, Values::new(), &["RSSI".to_string()]);
        world.go("/hci0/a", &[BATTERY.to_string()]);
        let told = world.told();
        assert_eq!((told.devices.len(), told.devices[0].level), (1, None));
        world.go("/hci0", &[ADAPTER.to_string()]);
        assert!(world.told().devices.is_empty());
    }
}
