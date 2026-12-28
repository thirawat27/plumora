//! What NetworkManager has told about itself, and what the desktop shows of it.

use super::super::media::clean;
use super::service::Failure;
use super::*;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use zbus::{OwnedVariant, Variant};

pub(super) type Values = HashMap<String, OwnedVariant>;
/// Everything that an object has, by the names of its interfaces.
pub(super) type Interfaces = HashMap<String, Values>;

pub(super) const MANAGER: &str = "org.freedesktop.NetworkManager";
/// Of a service that is broken no more is kept.
const MOST: usize = 4096;

// The numbers of NetworkManager.
const CABLE: u32 = 1;
const WIFI: u32 = 2;
const BLUETOOTH: u32 = 5;
const MODEM: u32 = 8;
/// The cable of a container. On its host NetworkManager leaves it alone.
const VETH: u32 = 20;
const UNMANAGED: u32 = 10;
const UNPLUGGED: u32 = 20;
const NEEDS_IP: u32 = 70;
const ACTIVE: u32 = 100;
const CAN_BE_HOTSPOT: u32 = 0x40;

/// How a network lets somebody in.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(super) enum Guard {
    #[default]
    Open,
    Password,
    /// With an account, as in companies.
    Company,
    /// WEP, which protects nothing.
    Old,
}

/// Whether something is connected.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Stand {
    On,
    /// It has all but its address.
    Nearly,
    Begins,
    #[default]
    Off,
}

impl Stand {
    fn of_device(state: u32) -> Self {
        match state {
            ACTIVE => Self::On,
            NEEDS_IP..ACTIVE => Self::Nearly,
            40..NEEDS_IP => Self::Begins,
            _ => Self::Off,
        }
    }

    /// From the state of a connection that is active.
    fn of_active(state: u32) -> Self {
        match state {
            // It has none yet at the very start.
            0 | 1 => Self::Begins,
            2 => Self::On,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Trouble {
    #[default]
    None,
    /// A web page wants something first.
    Portal,
    NoInternet,
}

/// What the bar and the panel say in a word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub by: Option<Network>,
    /// How strong the radio is, from 0 to 3.
    pub step: u8,
    /// Of the Wi-Fi network.
    pub name: String,
    pub vpn: bool,
    pub trouble: Trouble,
    pub begins: bool,
}

impl From<Option<Network>> for Link {
    fn from(by: Option<Network>) -> Self {
        Self { by, step: 3, ..Self::default() }
    }
}

#[derive(Debug, Default)]
struct Device {
    kind: u32,
    state: u32,
    name: String,
    /// The connection that it has, and the point that its radio talks to.
    active: String,
    point: String,
    points: Vec<String>,
    abilities: u32,
    /// When it has searched last, in a count of its own.
    searched: i64,
}

#[derive(Debug, Default)]
struct Point {
    name: Vec<u8>,
    flags: [u32; 3],
    mode: u32,
    step: u8,
}

#[derive(Debug, Default)]
struct Active {
    connection: String,
    kind: String,
    state: u32,
}

/// A connection that is saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Known {
    pub name: String,
    pub kind: String,
    pub uuid: String,
    pub ssid: Vec<u8>,
    pub guard: Guard,
    pub is_hotspot: bool,
    /// What does the work of a VPN.
    pub service: String,
}

#[derive(Debug, Default)]
pub(super) struct World {
    wifi_on: bool,
    wifi_allowed: bool,
    connectivity: u32,
    primary: String,
    /// Where NetworkManager looks whether there is internet.
    page: String,
    devices: BTreeMap<String, Device>,
    points: HashMap<String, Point>,
    known: BTreeMap<String, Known>,
    actives: HashMap<String, Active>,
    /// What has failed, and the number of the reason: of a device or of an active connection.
    failures: Vec<(String, u32)>,
}

/// A Wi-Fi network, whatever number of points it has.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Net {
    pub ssid: Vec<u8>,
    pub name: String,
    pub guard: Guard,
    pub step: u8,
    pub stand: Stand,
    /// Its saved connections.
    pub known: Vec<String>,
    pub uuid: String,
    pub active: String,
    /// The strongest point, and the device that hears it. There is none for one that hides.
    pub point: String,
    pub device: String,
    /// Whether it takes only the newest kind of protection, and whether it hides what is sent although
    /// it has no password.
    pub is_newest: bool,
    pub is_veiled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Wire {
    pub device: String,
    /// The name of the device, where there are more than one.
    pub name: String,
    pub is_plugged: bool,
    pub stand: Stand,
    pub active: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Tunnel {
    pub connection: String,
    pub name: String,
    pub stand: Stand,
    pub active: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Mobile {
    pub device: String,
    pub name: String,
    pub stand: Stand,
    pub active: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Hotspot {
    pub device: String,
    /// The connection for it, if there was one before.
    pub connection: Option<String>,
    pub name: String,
    pub stand: Stand,
    pub active: String,
}

/// Everything there is to choose from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Lists {
    pub has_radio: bool,
    pub wifi_on: bool,
    pub wifi_allowed: bool,
    /// The devices with a radio for Wi-Fi, and when they have searched last.
    pub radios: Vec<(String, i64)>,
    pub nets: Vec<Net>,
    pub wires: Vec<Wire>,
    pub tunnels: Vec<Tunnel>,
    pub mobile: Option<Mobile>,
    pub hotspot: Option<Hotspot>,
    pub trouble: Trouble,
    pub page: String,
}

fn inner<'a>(value: &'a Variant<'a>) -> &'a Variant<'a> {
    if let Variant::Variant(value) = value { value } else { value }
}

fn number(value: &Variant) -> Option<u32> {
    match inner(value) {
        Variant::U8(number) => Some(u32::from(*number)),
        Variant::U16(number) => Some(u32::from(*number)),
        Variant::U32(number) => Some(*number),
        Variant::I32(number) => u32::try_from(*number).ok(),
        _ => None,
    }
}

fn time(value: &Variant) -> Option<i64> {
    match inner(value) {
        Variant::I64(number) => Some(*number),
        other => number(other).map(i64::from),
    }
}

fn flag(value: &Variant) -> Option<bool> {
    if let Variant::Bool(is_on) = inner(value) { Some(*is_on) } else { None }
}

pub(super) fn text(value: &Variant) -> Option<String> {
    const LONGEST: usize = 1024;
    let text = match inner(value) {
        Variant::Str(text) => text.as_str(),
        Variant::ObjectPath(path) => path.as_str(),
        _ => return None,
    };
    Some(text.chars().take(LONGEST).collect())
}

/// The name of a network, which are bytes. It has 32 of them at most.
fn bytes(value: &Variant) -> Option<Vec<u8>> {
    let Variant::Array(bytes) = inner(value) else { return None };
    let byte = |value: &Variant| if let Variant::U8(byte) = value { Some(*byte) } else { None };
    bytes.inner().iter().take(32).map(byte).collect()
}

fn paths(value: &Variant) -> Option<Vec<String>> {
    let Variant::Array(paths) = inner(value) else { return None };
    Some(paths.inner().iter().take(MOST).filter_map(text).collect())
}

/// Takes over a value. Whether it is another one than before.
fn set<T: PartialEq>(place: &mut T, new: Option<T>) -> bool {
    match new {
        Some(new) if new != *place => {
            *place = new;
            true
        }
        _ => false,
    }
}

/// What people read for a name that can be any bytes.
pub(super) fn readable(name: &[u8]) -> String {
    let text = clean(&String::from_utf8_lossy(name));
    if !text.is_empty() {
        return text;
    }
    name.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ")
}

/// From percent to what the sign shows.
fn step(strength: u32) -> u8 {
    match strength {
        0..25 => 0,
        25..50 => 1,
        50..70 => 2,
        _ => 3,
    }
}

impl Point {
    /// What `flags` of the point, of WPA and of its successor say.
    fn guard(&self) -> Guard {
        const WITH_KEY: u32 = 0x100 | 0x400;
        const WITH_ACCOUNT: u32 = 0x200 | 0x2000;
        let [own, wpa, rsn] = self.flags;
        let all = wpa | rsn;
        if all & WITH_KEY != 0 {
            Guard::Password
        } else if all & WITH_ACCOUNT != 0 {
            Guard::Company
        } else if all == 0 && own & 1 != 0 {
            Guard::Old
        } else {
            Guard::Open
        }
    }

    fn is_newest(&self) -> bool {
        (self.flags[1] | self.flags[2]) & 0x500 == 0x400
    }

    fn is_veiled(&self) -> bool {
        self.flags[2] & 0x800 != 0
    }
}

impl Known {
    /// From what a saved connection answers, which has no passwords.
    pub fn read(settings: &Interfaces) -> Self {
        let get = |part: &str, key: &str| settings.get(part)?.get(key);
        let word = |part: &str, key: &str| get(part, key).and_then(|value| text(value)).unwrap_or_default();
        let guard = match word("802-11-wireless-security", "key-mgmt").as_str() {
            "wpa-psk" | "sae" => Guard::Password,
            "wpa-eap" | "wpa-eap-suite-b-192" => Guard::Company,
            "none" | "ieee8021x" => Guard::Old,
            _ => Guard::Open,
        };
        Self {
            name: clean(&word("connection", "id")),
            kind: word("connection", "type"),
            uuid: word("connection", "uuid"),
            ssid: get("802-11-wireless", "ssid").and_then(|value| bytes(value)).unwrap_or_default(),
            guard,
            is_hotspot: word("802-11-wireless", "mode") == "ap",
            service: word("vpn", "service-type"),
        }
    }

    fn is_wifi(&self) -> bool {
        self.kind == "802-11-wireless" && !self.is_hotspot
    }

    fn is_tunnel(&self) -> bool {
        matches!(self.kind.as_str(), "vpn" | "wireguard")
    }
}

impl World {
    /// Takes over what has changed at an object. Whether the desktop shows something of it.
    pub fn apply(&mut self, path: &str, interface: &str, values: &Values) -> bool {
        let Some(part) = interface.strip_prefix(MANAGER) else { return false };
        let get = |key: &str| values.get(key).map(|value| &**value);
        let word = |key: &str| get(key).and_then(text);
        let count = |key: &str| get(key).and_then(number);
        match part {
            "" => {
                set(&mut self.wifi_on, get("WirelessEnabled").and_then(flag))
                    | set(&mut self.wifi_allowed, get("WirelessHardwareEnabled").and_then(flag))
                    | set(&mut self.connectivity, count("Connectivity"))
                    | set(&mut self.primary, word("PrimaryConnection"))
                    | set(&mut self.page, word("ConnectivityCheckUri"))
            }
            ".Device" | ".Device.Wireless" => {
                let is_new = !self.devices.contains_key(path);
                if is_new && self.devices.len() >= MOST {
                    return false;
                }
                let device = self.devices.entry(path.to_string()).or_default();
                is_new
                    | set(
                        &mut device.kind,
                        count("DeviceType").map(|kind| if kind == VETH { CABLE } else { kind }),
                    )
                    | set(&mut device.state, count("State"))
                    | set(&mut device.name, word("Interface").map(|name| clean(&name)))
                    | set(&mut device.active, word("ActiveConnection"))
                    | set(&mut device.point, word("ActiveAccessPoint"))
                    | set(&mut device.points, get("AccessPoints").and_then(paths))
                    | set(&mut device.abilities, count("WirelessCapabilities"))
                    | set(&mut device.searched, get("LastScan").and_then(time))
            }
            ".AccessPoint" => {
                let is_new = !self.points.contains_key(path);
                if is_new && self.points.len() >= MOST {
                    return false;
                }
                let point = self.points.entry(path.to_string()).or_default();
                let [own, wpa, rsn] = &mut point.flags;
                is_new
                    | set(&mut point.name, get("Ssid").and_then(bytes))
                    | set(own, count("Flags"))
                    | set(wpa, count("WpaFlags"))
                    | set(rsn, count("RsnFlags"))
                    | set(&mut point.mode, count("Mode"))
                    | set(&mut point.step, count("Strength").map(step))
            }
            ".Connection.Active" => {
                let is_new = !self.actives.contains_key(path);
                if is_new && self.actives.len() >= MOST {
                    return false;
                }
                let active = self.actives.entry(path.to_string()).or_default();
                is_new
                    | set(&mut active.connection, word("Connection"))
                    | set(&mut active.kind, word("Type"))
                    | set(&mut active.state, count("State"))
            }
            _ => false,
        }
    }

    /// Something begins, for which what has failed before does not count.
    pub fn forget_failures(&mut self) {
        self.failures.clear();
    }

    pub fn learn(&mut self, path: &str, known: Known) -> bool {
        if self.known.len() >= MOST && !self.known.contains_key(path) {
            return false;
        }
        self.known.insert(path.to_string(), known.clone()) != Some(known)
    }

    /// An object is gone.
    pub fn remove(&mut self, path: &str) -> bool {
        self.devices.remove(path).is_some()
            | self.points.remove(path).is_some()
            | self.known.remove(path).is_some()
            | self.actives.remove(path).is_some()
    }

    /// Why something has ended, if that was told. What the device says is closer to the truth.
    pub fn failure_of(&self, active: &str, device: &str) -> Option<Failure> {
        let find = |path: &str| self.failures.iter().rev().find(|(known, _)| known == path);
        let of_device = find(device).map(|(_, reason)| Failure::read(*reason, true));
        of_device.or_else(|| find(active).map(|(_, reason)| Failure::read(*reason, false)))
    }

    /// Remembers why something did not work, for whoever waits for it.
    pub fn fail(&mut self, path: &str, reason: u32) {
        const KEPT: usize = 32;
        self.failures.push((path.to_string(), reason));
        if self.failures.len() > KEPT {
            self.failures.remove(0);
        }
    }

    /// Whether a connection that was begun is there, and how far it is. A device says more than that.
    pub fn stand_of(&self, active: &str, device: &str) -> Option<Stand> {
        let stand = Stand::of_active(self.actives.get(active)?.state);
        let device = self.devices.get(device).filter(|device| device.active == active);
        match (stand, device.map(|device| Stand::of_device(device.state))) {
            (Stand::Begins, Some(Stand::Nearly)) => Some(Stand::Nearly),
            _ => Some(stand),
        }
    }

    /// Whether others go online through a device.
    pub fn is_wifi_shared(&self, device: &str) -> bool {
        let connection = self.devices.get(device).and_then(|device| self.actives.get(&device.active));
        connection.and_then(|active| self.known.get(&active.connection)).is_some_and(|known| known.is_hotspot)
    }

    pub fn link(&self) -> Link {
        let on = self.devices.iter().filter(|(path, device)| {
            device.state == ACTIVE
                && matches!(device.kind, CABLE | WIFI | MODEM | BLUETOOTH)
                && !self.is_wifi_shared(path)
        });
        // The one that NetworkManager uses, else the best.
        let best = on.min_by_key(|(_, device)| (device.active != self.primary, device.kind));
        let primary = self.actives.get(&self.primary).filter(|active| active.state == 2);
        let mut link = Link::default();
        match best.map(|(_, device)| (device.kind, device)) {
            Some((CABLE, _)) => link.by = Some(Network::Cable),
            Some((WIFI, device)) => {
                link.by = Some(Network::Radio);
                let point = self.points.get(&device.point);
                let active = self.actives.get(&device.active);
                let known = active.and_then(|active| self.known.get(&active.connection));
                link.step = point.map_or(3, |point| point.step);
                let name = point.map(|point| &point.name).filter(|name| !name.is_empty());
                link.name =
                    name.or(known.map(|known| &known.ssid)).map(|name| readable(name)).unwrap_or_default();
            }
            Some(_) => link.by = Some(Network::Mobile),
            // Such as the bridge of a computer that has others in it.
            None if primary.is_some_and(|active| {
                let is_hotspot = self.known.get(&active.connection).is_some_and(|known| known.is_hotspot);
                !is_hotspot && !matches!(active.kind.as_str(), "vpn" | "wireguard")
            }) =>
            {
                link.by = Some(Network::Cable);
            }
            None => {}
        }
        let begins = |device: &Device| {
            matches!(device.kind, CABLE | WIFI | MODEM)
                && matches!(Stand::of_device(device.state), Stand::Begins | Stand::Nearly)
        };
        link.begins = link.by.is_none() && self.devices.values().any(begins);
        link.vpn = self
            .actives
            .values()
            .any(|active| active.state == 2 && matches!(active.kind.as_str(), "vpn" | "wireguard"));
        if link.by.is_some() {
            link.trouble = self.trouble();
        }
        link
    }

    fn trouble(&self) -> Trouble {
        match self.connectivity {
            2 => Trouble::Portal,
            1 | 3 => Trouble::NoInternet,
            _ => Trouble::None,
        }
    }

    pub fn lists(&self) -> Lists {
        let devices = |kind: u32| {
            self.devices.iter().filter(move |(_, device)| device.kind == kind && device.state > UNMANAGED)
        };
        let link = self.link();
        Lists {
            has_radio: devices(WIFI).next().is_some(),
            wifi_on: self.wifi_on,
            wifi_allowed: self.wifi_allowed,
            radios: devices(WIFI).map(|(path, device)| (path.clone(), device.searched)).collect(),
            nets: self.nets(),
            wires: self.wires(devices(CABLE).collect()),
            tunnels: self.tunnels(),
            mobile: devices(MODEM).next().map(|(path, device)| self.mobile(path, device)),
            hotspot: devices(WIFI)
                .find(|(_, device)| device.abilities & CAN_BE_HOTSPOT != 0)
                .map(|(path, device)| self.hotspot(path, device)),
            trouble: link.trouble,
            page: self.page.clone(),
        }
    }

    fn nets(&self) -> Vec<Net> {
        let mut nets: Vec<Net> = Vec::new();
        let mut places: HashMap<(&[u8], Guard), usize> = HashMap::new();
        let radios = || {
            self.devices.iter().filter(|(path, device)| {
                device.kind == WIFI && device.state > UNMANAGED && !self.is_wifi_shared(path)
            })
        };
        for (path, device) in radios() {
            for name in &device.points {
                let Some(point) = self.points.get(name) else { continue };
                // One that hides its name sends none, or only zeros. Other modes are no networks to join.
                if point.name.iter().all(|byte| *byte == 0) || !matches!(point.mode, 0 | 2) {
                    continue;
                }
                let guard = point.guard();
                let place = *places.entry((&point.name, guard)).or_insert_with(|| {
                    nets.push(Net {
                        ssid: point.name.clone(),
                        name: readable(&point.name),
                        guard,
                        ..Net::default()
                    });
                    nets.len() - 1
                });
                let net = &mut nets[place];
                let is_used = device.point == *name;
                if is_used {
                    net.stand = Stand::of_device(device.state);
                    net.active.clone_from(&device.active);
                }
                if net.point.is_empty() || point.step > net.step {
                    (net.step, net.is_newest, net.is_veiled) =
                        (point.step, point.is_newest(), point.is_veiled());
                    (net.point, net.device) = (name.clone(), path.clone());
                }
            }
        }
        for (path, known) in self.known.iter().filter(|(_, known)| known.is_wifi()) {
            if let Some(place) = places.get(&(&known.ssid[..], known.guard)) {
                let net = &mut nets[*place];
                net.known.push(path.clone());
                net.uuid.clone_from(&known.uuid);
            }
        }
        for (path, device) in radios().filter(|(_, device)| Stand::of_device(device.state) != Stand::Off) {
            let Some(active) = self.actives.get(&device.active) else { continue };
            let known = self.known.get(&active.connection);
            let is_it =
                |net: &&mut Net| net.active == device.active || net.known.contains(&active.connection);
            if let Some(net) = nets.iter_mut().find(is_it) {
                net.active.clone_from(&device.active);
                net.stand = Stand::of_device(device.state);
                if known.is_some() && !net.known.contains(&active.connection) {
                    net.known.push(active.connection.clone());
                }
            } else if let Some(known) = known {
                // It hides, or is gone just now.
                nets.push(Net {
                    ssid: known.ssid.clone(),
                    name: readable(&known.ssid),
                    guard: known.guard,
                    stand: Stand::of_device(device.state),
                    known: vec![active.connection.clone()],
                    uuid: known.uuid.clone(),
                    active: device.active.clone(),
                    device: path.clone(),
                    ..Net::default()
                });
            }
        }
        nets.sort_by_cached_key(|net| {
            // One that only begins stays where it was clicked.
            (net.stand != Stand::On, net.known.is_empty(), Reverse(net.step), net.name.to_lowercase())
        });
        nets
    }

    fn wires(&self, devices: Vec<(&String, &Device)>) -> Vec<Wire> {
        let is_alone = devices.len() < 2;
        let wire = |(path, device): (&String, &Device)| Wire {
            device: path.clone(),
            name: if is_alone { String::new() } else { device.name.clone() },
            is_plugged: device.state > UNPLUGGED,
            stand: Stand::of_device(device.state),
            active: device.active.clone(),
        };
        devices.into_iter().map(wire).collect()
    }

    fn tunnels(&self) -> Vec<Tunnel> {
        let active_of = |connection: &String| {
            let all = self.actives.iter().filter(|(_, active)| active.connection == *connection);
            all.min_by_key(|(_, active)| Reverse(active.state == 2))
        };
        let tunnel = |(path, known): (&String, &Known)| {
            let active = active_of(path);
            Tunnel {
                connection: path.clone(),
                name: known.name.clone(),
                stand: active.map_or(Stand::Off, |(_, active)| Stand::of_active(active.state)),
                active: active.map(|(path, _)| path.clone()).unwrap_or_default(),
            }
        };
        let mut tunnels: Vec<_> =
            self.known.iter().filter(|(_, known)| known.is_tunnel()).map(tunnel).collect();
        tunnels.sort_by_cached_key(|tunnel| tunnel.name.to_lowercase());
        tunnels
    }

    fn mobile(&self, path: &str, device: &Device) -> Mobile {
        let known = |known: &&Known| matches!(known.kind.as_str(), "gsm" | "cdma");
        let active = self.actives.get(&device.active).and_then(|active| self.known.get(&active.connection));
        Mobile {
            device: path.to_string(),
            name: active
                .or(self.known.values().find(known))
                .map(|known| known.name.clone())
                .unwrap_or_default(),
            stand: Stand::of_device(device.state),
            active: device.active.clone(),
        }
    }

    fn hotspot(&self, path: &str, device: &Device) -> Hotspot {
        let is_on = self.is_wifi_shared(path);
        let active = self.actives.get(&device.active).filter(|_| is_on).map(|active| &active.connection);
        let first = || self.known.iter().find(|(_, known)| known.is_hotspot).map(|(path, _)| path);
        let connection = active.or_else(first);
        let known = connection.and_then(|path| self.known.get(path));
        Hotspot {
            device: path.to_string(),
            connection: connection.cloned(),
            name: known.map(|known| readable(&known.ssid)).unwrap_or_default(),
            stand: if is_on { Stand::of_device(device.state) } else { Stand::Off },
            active: if is_on { device.active.clone() } else { String::new() },
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const RADIO: &str = "/radio";

    pub fn values<const N: usize>(values: [(&str, Variant<'static>); N]) -> Values {
        values.into_iter().map(|(key, value)| (key.to_string(), value.try_into().unwrap())).collect()
    }

    fn path(path: &'static str) -> Variant<'static> {
        zbus::ObjectPath::try_from(path).unwrap().into()
    }

    /// A point of the radio: its name, its flags for WPA2 and WPA3, and how strong it is.
    fn point(world: &mut World, number: usize, name: &[u8], flags: u32, strength: u8) {
        let place = format!("/point/{number}");
        let point = values([
            ("Ssid", name.to_vec().into()),
            ("Flags", Variant::from(u32::from(flags != 0))),
            ("RsnFlags", Variant::from(flags)),
            ("Mode", Variant::from(2_u32)),
            ("Strength", Variant::from(strength)),
        ]);
        world.apply(&place, "org.freedesktop.NetworkManager.AccessPoint", &point);
        world.devices.get_mut(RADIO).unwrap().points.push(place);
    }

    fn known(name: &str, guard: Guard) -> Known {
        Known {
            name: name.to_string(),
            kind: "802-11-wireless".to_string(),
            ssid: name.as_bytes().to_vec(),
            guard,
            ..Known::default()
        }
    }

    /// A computer with Wi-Fi, which is connected with the first point of `Home`.
    pub fn at_home() -> World {
        let mut world = World::default();
        let all = values([
            ("WirelessEnabled", true.into()),
            ("WirelessHardwareEnabled", true.into()),
            ("Connectivity", 4_u32.into()),
            ("PrimaryConnection", path("/active")),
        ]);
        assert!(world.apply("/", MANAGER, &all));
        let radio = values([
            ("DeviceType", WIFI.into()),
            ("State", ACTIVE.into()),
            ("ActiveConnection", path("/active")),
        ]);
        world.apply(RADIO, "org.freedesktop.NetworkManager.Device", &radio);
        let radio = values([("ActiveAccessPoint", path("/point/1")), ("LastScan", 7_i64.into())]);
        world.apply(RADIO, "org.freedesktop.NetworkManager.Device.Wireless", &radio);
        point(&mut world, 1, b"Home", 0x100, 45);
        point(&mut world, 2, b"Home", 0x100, 90);
        point(&mut world, 3, b"Home", 0, 95);
        point(&mut world, 4, b"Work", 0x200, 60);
        point(&mut world, 5, b"Grandma", 0x400, 10);
        point(&mut world, 6, b"", 0x100, 99);
        point(&mut world, 7, &[0, 0], 0x100, 99);
        world.learn("/known/1", known("Home", Guard::Password));
        world.learn("/known/2", known("Home", Guard::Password));
        world.learn("/known/3", known("Grandma", Guard::Password));
        let active = values([("Connection", path("/known/1")), ("State", 2_u32.into())]);
        world.apply("/active", "org.freedesktop.NetworkManager.Connection.Active", &active);
        world
    }

    #[test]
    fn points_of_one_name_are_one_network() {
        let lists = at_home().lists();
        let names: Vec<_> = lists.nets.iter().map(|net| (net.name.as_str(), net.guard)).collect();
        let (password, company) = (Guard::Password, Guard::Company);
        // The one that is on, those that are known, and the others by their strength. One of the same name
        // without a password is somebody else's.
        let wanted = [("Home", password), ("Grandma", password), ("Home", Guard::Open), ("Work", company)];
        assert_eq!(names, wanted);
        let home = &lists.nets[0];
        assert_eq!((home.stand, home.step, home.point.as_str()), (Stand::On, 3, "/point/2"));
        assert_eq!(home.known, ["/known/1", "/known/2"]);
        assert!(lists.nets[1].is_newest && !home.is_newest);
        assert_eq!(lists.radios, [(RADIO.to_string(), 7)]);
    }

    #[test]
    fn the_sign_says_what_is_connected() {
        let mut world = at_home();
        let link = world.link();
        assert_eq!((link.by, link.step, link.name.as_str()), (Some(Network::Radio), 1, "Home"));
        assert!(!link.vpn && !link.begins && link.trouble == Trouble::None);
        world.connectivity = 2;
        assert_eq!(world.link().trouble, Trouble::Portal);
        world.connectivity = 3;
        assert_eq!(world.link().trouble, Trouble::NoInternet);
        let tunnel = Active { kind: "wireguard".to_string(), state: 2, ..Active::default() };
        world.actives.insert("/tunnel".to_string(), tunnel);
        assert!(world.link().vpn);
        // It begins again, and nothing connects the computer meanwhile.
        world.devices.get_mut(RADIO).unwrap().state = 50;
        world.actives.remove("/active");
        let link = world.link();
        assert_eq!((link.by, link.begins, link.trouble), (None, true, Trouble::None));
    }

    #[test]
    fn a_cable_that_is_used_counts_more_than_the_radio() {
        let mut world = at_home();
        let cable = Device { kind: CABLE, state: ACTIVE, active: "/cable".to_string(), ..Device::default() };
        world.devices.insert("/cable".to_string(), cable);
        assert_eq!(world.link().by, Some(Network::Radio));
        world.primary = "/cable".to_string();
        assert_eq!(world.link().by, Some(Network::Cable));
        world.primary = "/".to_string();
        assert_eq!(world.link().by, Some(Network::Cable));
        world.devices.remove("/cable");
        let device = "org.freedesktop.NetworkManager.Device";
        world.apply("/veth", device, &values([("DeviceType", VETH.into()), ("State", ACTIVE.into())]));
        assert_eq!(world.link().by, Some(Network::Cable));
    }

    #[test]
    fn only_a_step_of_the_strength_is_news() {
        let mut world = at_home();
        let mut tell = |strength: u8| {
            let values = values([("Strength", strength.into())]);
            world.apply("/point/1", "org.freedesktop.NetworkManager.AccessPoint", &values)
        };
        assert!(!tell(46) && !tell(49) && tell(50) && !tell(69) && tell(70) && !tell(255));
    }

    #[test]
    fn a_hidden_network_that_is_used_is_in_the_list() {
        let mut world = at_home();
        world.learn("/known/4", known("Cellar", Guard::Password));
        world.actives.get_mut("/active").unwrap().connection = "/known/4".to_string();
        world.devices.get_mut(RADIO).unwrap().point = "/point/6".to_string();
        let net = &world.lists().nets[0];
        assert_eq!((net.name.as_str(), net.stand, net.point.as_str()), ("Cellar", Stand::On, ""));
        assert_eq!(world.link().name, "Cellar");
    }

    #[test]
    fn any_bytes_can_be_a_name() {
        assert_eq!(readable("บ้าน".as_bytes()), "บ้าน");
        assert_eq!(readable(b"\xff\xfeabc"), "\u{fffd}\u{fffd}abc");
        assert_eq!(readable(b"a\n\x07b"), "a b");
        assert_eq!(readable("\u{202e}x".as_bytes()), "x");
        assert_eq!(readable(b"\x01 \x02"), "01 20 02");
    }

    #[test]
    fn nonsense_changes_nothing() {
        let mut world = at_home();
        let before = world.lists();
        let wrong = values([
            ("DeviceType", "x".into()),
            ("State", (-5_i32).into()),
            ("ActiveConnection", 3_u32.into()),
            ("AccessPoints", "x".into()),
            ("LastScan", true.into()),
        ]);
        assert!(!world.apply(RADIO, "org.freedesktop.NetworkManager.Device", &wrong));
        let wrong = values([("Ssid", "text".into()), ("Strength", "x".into()), ("Mode", 1.5.into())]);
        assert!(!world.apply("/point/1", "org.freedesktop.NetworkManager.AccessPoint", &wrong));
        assert!(!world.apply("/", "org.example.Other", &wrong));
        assert_eq!(world.lists(), before);
    }

    #[test]
    fn there_is_an_end_to_what_is_kept() {
        let mut world = World::default();
        for number in 0..MOST + 10 {
            let place = format!("/{number}");
            world.apply(&place, "org.freedesktop.NetworkManager.AccessPoint", &Values::new());
            world.apply(&place, "org.freedesktop.NetworkManager.Device", &Values::new());
            world.apply(&place, "org.freedesktop.NetworkManager.Connection.Active", &Values::new());
            world.learn(&place, Known::default());
            world.fail(&place, 7);
        }
        assert_eq!(
            [world.points.len(), world.devices.len(), world.actives.len(), world.known.len()],
            [MOST; 4]
        );
        assert!(world.failures.len() < 100);
        assert!(world.remove("/5") && !world.remove("/5"));
    }

    #[test]
    fn the_device_knows_best_why_it_failed() {
        let mut world = at_home();
        world.fail("/active", 3);
        assert_eq!(world.failure_of("/active", RADIO), Some(Failure::Other));
        world.fail(RADIO, 7);
        assert_eq!(world.failure_of("/active", RADIO), Some(Failure::WrongPassword));
        world.forget_failures();
        assert_eq!(world.failure_of("/active", RADIO), None);
    }

    #[test]
    fn a_hotspot_is_no_network_to_join() {
        let mut world = at_home();
        world.devices.get_mut(RADIO).unwrap().abilities = CAN_BE_HOTSPOT;
        assert_eq!(world.lists().hotspot.unwrap().stand, Stand::Off);
        let own = Known { is_hotspot: true, ..known("Mine", Guard::Password) };
        world.learn("/known/1", own);
        let lists = world.lists();
        let hotspot = lists.hotspot.unwrap();
        assert_eq!((hotspot.stand, hotspot.name.as_str()), (Stand::On, "Mine"));
        assert!(lists.nets.is_empty() && world.link().by.is_none());
    }
}
