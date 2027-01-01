//! What NetworkManager has told about itself, and what the desktop shows of it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

use plumora_link::{Guard, Hotspot, Net, NetId, Network, Radio, Stand, Trouble, Tunnel, Way, Why};

use crate::know::{Interfaces, Known, Said, Values, is_tunnel, readable};

pub const MANAGER: &str = "org.freedesktop.NetworkManager";
pub const PLACE: &str = "/org/freedesktop/NetworkManager";
pub const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
pub const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
pub const POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
pub const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
/// Of a service that is broken no more is kept, and nobody chooses from more networks.
const MOST: usize = 4096;
const MOST_NETS: usize = 100;

// The numbers of NetworkManager.
const CABLE: u32 = 1;
const WIFI: u32 = 2;
const BLUETOOTH: u32 = 5;
const MODEM: u32 = 8;
/// The cable of a container. On its host NetworkManager leaves it alone.
const VETH: u32 = 20;
const UNMANAGED: u32 = 10;
const PREPARES: u32 = 40;
const IS_ON: u32 = 100;
/// By this name the connection for others is found again.
pub const HOTSPOT: &str = "Plumora hotspot";
const HAS_FAILED: u32 = 120;
const IS_ACTIVE: u32 = 2;
const HAS_ENDED: u32 = 4;
/// Of a radio that others can join.
const CAN_SHARE: u32 = 0x40;

#[derive(Default)]
pub struct World {
    objects: BTreeMap<String, Interfaces>,
    /// The saved connections by their paths.
    known: BTreeMap<String, Known>,
    /// Why something has ended, by the path of the device or of the active connection.
    failures: HashMap<String, Why>,
}

/// A network with what it takes to join it.
pub struct Heard {
    pub net: Net,
    /// Its strongest sender, and the device that hears it. There is none for one that hides.
    pub point: String,
    pub device: String,
    /// Its saved connections, and the active one.
    pub known: Vec<String>,
    pub active: String,
    /// Whether it takes only the newest kind of password, and whether it hides what is sent although it has none.
    pub is_newest: bool,
    pub is_veiled: bool,
}

/// Where the network shows its own page instead. That works only without TLS, and the address goes to a browser.
fn login(asked: &str) -> String {
    let is_page = asked.starts_with("http://") && !asked.contains(|sign: char| sign.is_control() || sign == ' ');
    if is_page { asked } else { "http://example.com/" }.to_string()
}

impl World {
    pub fn new(objects: HashMap<String, Interfaces>) -> Self {
        Self { objects: objects.into_iter().take(MOST).collect(), ..Self::default() }
    }

    /// Something is there now, or has more than before.
    pub fn come(&mut self, path: &str, interfaces: Interfaces) {
        if self.objects.len() < MOST || self.objects.contains_key(path) {
            self.objects.entry(path.to_string()).or_default().extend(interfaces);
        }
    }

    pub fn change(&mut self, path: &str, interface: &str, values: Values) {
        if let Some(object) = self.objects.get_mut(path) {
            object.entry(interface.to_string()).or_default().extend(values);
        }
    }

    pub fn go(&mut self, path: &str) {
        self.objects.remove(path);
        self.known.remove(path);
    }

    pub fn learn(&mut self, path: &str, known: Known) {
        if self.known.len() < MOST || self.known.contains_key(path) {
            self.known.insert(path.to_string(), known);
        }
    }

    /// A device has another state now, and this is why.
    pub fn device_is(&mut self, path: &str, state: u32, reason: u32) {
        if state == HAS_FAILED {
            let why = match reason {
                7 => Why::WrongPassword,
                8 | 10 | 11 => Why::Refused,
                5 | 6 | 15..=17 => Why::NoAddress,
                18 | 19 => Why::CannotShare,
                53 => Why::TooFar,
                _ => Why::Other,
            };
            self.fail(path, why);
        }
    }

    pub fn active_is(&mut self, path: &str, state: u32, reason: u32) {
        if state == HAS_ENDED {
            self.fail(path, if matches!(reason, 9 | 10) { Why::WrongPassword } else { Why::Other });
        }
    }

    fn fail(&mut self, path: &str, why: Why) {
        if self.failures.len() < MOST {
            self.failures.insert(path.to_string(), why);
        }
    }

    /// Something new begins, for which what has failed before does not count.
    pub fn forget_failures(&mut self) {
        self.failures.clear();
    }

    /// What the device says is closer to the truth.
    pub fn failure(&self, active: &str, device: &str) -> Option<Why> {
        self.failures.get(device).or_else(|| self.failures.get(active)).copied()
    }

    pub fn is_on(&self, active: &str) -> bool {
        self.said(active, ACTIVE).number("State") == IS_ACTIVE
    }

    fn said(&self, path: &str, interface: &str) -> Said<'_> {
        Said(self.objects.get(path).and_then(|object| object.get(interface)))
    }

    /// Those that NetworkManager looks after, of this kind.
    fn devices(&self, kind: u32) -> impl Iterator<Item = (&str, Said<'_>)> {
        let devices = self.objects.iter().map(|(path, object)| (path.as_str(), Said(object.get(DEVICE))));
        devices.filter(move |(_, device)| kind_of(*device) == kind && device.number("State") > UNMANAGED)
    }

    /// The radios with which one can join something.
    pub fn radios(&self) -> impl Iterator<Item = &str> {
        self.devices(WIFI).filter(|(_, device)| !self.is_shared(*device)).map(|(path, _)| path)
    }

    pub fn known_of(&self, active: &str) -> Option<&Known> {
        self.known.get(self.said(active, ACTIVE).word("Connection"))
    }

    /// Whether others go online through it.
    fn is_shared(&self, device: Said<'_>) -> bool {
        self.known_of(device.word("ActiveConnection")).is_some_and(|known| known.is_hotspot)
    }

    pub fn told(&self) -> Network {
        let manager = self.said(PLACE, MANAGER);
        let way = self.way(manager);
        let begins = |kind| {
            let mut begin =
                self.devices(kind).filter(|(_, device)| (PREPARES..IS_ON).contains(&device.number("State")));
            begin.any(|(_, device)| !self.is_shared(device))
        };
        let trouble = way.as_ref().and(match manager.number("Connectivity") {
            2 => Some(Trouble::Portal),
            1 | 3 => Some(Trouble::NoInternet),
            _ => None,
        });
        Network {
            is_there: manager.0.is_some(),
            begins: way.is_none() && [CABLE, WIFI, MODEM].into_iter().any(begins),
            trouble,
            login: (trouble == Some(Trouble::Portal)).then(|| login(manager.word("ConnectivityCheckUri"))),
            way,
            radio: self.devices(WIFI).next().map(|_| Radio {
                is_on: manager.flag("WirelessEnabled"),
                is_allowed: manager.flag("WirelessHardwareEnabled"),
            }),
            mobile: self.devices(MODEM).next().map(|_| manager.flag("WwanEnabled")),
            nets: self.nets().into_iter().take(MOST_NETS).map(|heard| heard.net).collect(),
            tunnels: self.tunnels(),
            hotspot: self.hotspot(),
            failed: None,
        }
    }

    fn way(&self, manager: Said<'_>) -> Option<Way> {
        let primary = manager.word("PrimaryConnection");
        let on = [CABLE, WIFI, BLUETOOTH, MODEM]
            .into_iter()
            .flat_map(|kind| self.devices(kind).map(move |(path, device)| (kind, path, device)))
            .filter(|(_, _, device)| device.number("State") == IS_ON && !self.is_shared(*device));
        // The one that is used, else the best.
        let best = on.min_by_key(|(kind, _, device)| (device.word("ActiveConnection") != primary, *kind));
        match best {
            Some((CABLE, ..)) => Some(Way::Cable),
            Some((WIFI, path, device)) => {
                let point = self.said(self.said(path, WIRELESS).word("ActiveAccessPoint"), POINT);
                let known = self.known_of(device.word("ActiveConnection")).map(|known| known.net.clone());
                let name = point.name("Ssid").or(known).unwrap_or_default();
                let step = if point.0.is_some() { step(point) } else { 3 };
                Some(Way::Radio { name: readable(&name), step })
            }
            Some(_) => Some(Way::Mobile),
            // Such as the bridge of a computer that has others in it.
            None => {
                let kind = self.said(primary, ACTIVE).word("Type");
                let is_hotspot = self.known_of(primary).is_some_and(|known| known.is_hotspot);
                (self.is_on(primary) && !is_hotspot && !is_tunnel(kind)).then_some(Way::Cable)
            }
        }
    }

    pub fn nets(&self) -> Vec<Heard> {
        let mut all: Vec<Heard> = Vec::new();
        let mut places: HashMap<NetId, usize> = HashMap::new();
        for device in self.radios() {
            let radio = self.said(device, WIRELESS);
            for path in radio.paths("AccessPoints") {
                let point = self.said(path, POINT);
                // Other modes are no networks to join.
                let Some(name) = point.name("Ssid").filter(|_| matches!(point.number("Mode"), 0 | 2)) else { continue };
                let id = NetId { name, guard: guard(point) };
                let place = *places.entry(id.clone()).or_insert_with(|| {
                    all.push(Heard::new(id));
                    all.len() - 1
                });
                let heard = &mut all[place];
                if radio.word("ActiveAccessPoint") == path {
                    self.used(heard, device);
                }
                if heard.point.is_empty() || step(point) > heard.net.step {
                    let (wpa, rsn) = (point.number("WpaFlags"), point.number("RsnFlags"));
                    heard.net.step = step(point);
                    (heard.point, heard.device) = (path.to_string(), device.to_string());
                    (heard.is_newest, heard.is_veiled) = ((wpa | rsn) & 0x500 == 0x400, rsn & 0x800 != 0);
                }
            }
        }
        for (path, known) in self.known.iter().filter(|(_, known)| known.is_net()) {
            let id = NetId { name: known.net.clone(), guard: known.guard };
            if let Some(place) = places.get(&id) {
                all[*place].known.push(path.clone());
                all[*place].net.is_known = true;
            }
        }
        for device in self.radios() {
            self.add_used(&mut all, device);
        }
        all.sort_by_cached_key(|Heard { net, .. }| {
            // One that only begins stays where it was clicked.
            (net.stand != Stand::On, !net.is_known, Reverse(net.step), net.name.to_lowercase())
        });
        all
    }

    /// What the device uses, although it hides, or its sender is not known yet.
    fn add_used(&self, all: &mut Vec<Heard>, device: &str) {
        let active = self.said(device, DEVICE).word("ActiveConnection");
        let connection = self.said(active, ACTIVE).word("Connection");
        let Some(known) = self.known.get(connection).filter(|known| known.is_net()) else { return };
        if self.stand(device) == Stand::Off {
            return;
        }
        let is_it = |heard: &&mut Heard| heard.active == active || heard.known.iter().any(|path| path == connection);
        if let Some(heard) = all.iter_mut().find(is_it) {
            self.used(heard, device);
            return;
        }
        let mut heard = Heard::new(NetId { name: known.net.clone(), guard: known.guard });
        (heard.known, heard.net.is_known) = (vec![connection.to_string()], true);
        heard.device = device.to_string();
        self.used(&mut heard, device);
        all.push(heard);
    }

    fn used(&self, heard: &mut Heard, device: &str) {
        heard.net.stand = self.stand(device);
        heard.active = self.said(device, DEVICE).word("ActiveConnection").to_string();
    }

    fn stand(&self, device: &str) -> Stand {
        match self.said(device, DEVICE).number("State") {
            IS_ON => Stand::On,
            PREPARES..IS_ON => Stand::Begins,
            _ => Stand::Off,
        }
    }

    /// The saved connections for a network.
    pub fn known_for(&self, id: &NetId) -> Vec<String> {
        let is_it = |known: &Known| known.is_net() && known.net == id.name && known.guard == id.guard;
        self.known.iter().filter(|(_, known)| is_it(known)).map(|(path, _)| path.clone()).collect()
    }

    fn tunnels(&self) -> Vec<Tunnel> {
        let tunnels = self.known.iter().filter(|(_, known)| known.is_tunnel());
        let mut tunnels: Vec<_> = tunnels
            .map(|(path, known)| Tunnel {
                id: known.uuid.clone(),
                name: known.name.clone(),
                stand: match self.active_for(path).map(|active| self.said(active, ACTIVE).number("State")) {
                    Some(IS_ACTIVE) => Stand::On,
                    // It has none yet at the very start.
                    Some(0 | 1) => Stand::Begins,
                    _ => Stand::Off,
                },
            })
            .collect();
        tunnels.sort_by_cached_key(|tunnel| tunnel.name.to_lowercase());
        tunnels
    }

    /// One that somebody has made elsewhere counts while it is on.
    fn hotspot(&self) -> Option<Hotspot> {
        self.sharer()?;
        let on = self.shared().map(|(active, device)| (self.known_of(active), self.stand(device)));
        let (known, stand) = on.unwrap_or_else(|| (self.own_hotspot().map(|(_, known)| known), Stand::Off));
        Some(Hotspot { name: known.map(|known| readable(&known.net)), stand })
    }

    /// The active connection through which others go online, and its device.
    pub fn shared(&self) -> Option<(&str, &str)> {
        let (path, device) = self.devices(WIFI).find(|(_, device)| self.is_shared(*device))?;
        Some((device.word("ActiveConnection"), path))
    }

    /// The radio that others could join, rather one that is not in use.
    pub fn sharer(&self) -> Option<&str> {
        let can = |path: &str| self.said(path, WIRELESS).number("WirelessCapabilities") & CAN_SHARE != 0;
        let radios = self.devices(WIFI).filter(|(path, _)| can(path));
        radios.min_by_key(|(_, device)| device.number("State") == IS_ON).map(|(path, _)| path)
    }

    /// The saved one that this desktop has made.
    pub fn own_hotspot(&self) -> Option<(&str, &Known)> {
        let own = self.known.iter().find(|(_, known)| known.is_hotspot && known.name == HOTSPOT);
        own.map(|(path, known)| (path.as_str(), known))
    }

    /// The path of the VPN with this id.
    pub fn tunnel(&self, id: &str) -> Option<&str> {
        self.known.iter().find(|(_, known)| known.is_tunnel() && known.uuid == id).map(|(path, _)| path.as_str())
    }

    /// The active connection of a saved one, rather one that works than one that ends.
    pub fn active_for(&self, connection: &str) -> Option<&str> {
        let paths =
            self.objects.iter().filter(|(_, object)| object.contains_key(ACTIVE)).map(|(path, _)| path.as_str());
        paths
            .filter(|path| self.said(path, ACTIVE).word("Connection") == connection)
            .min_by_key(|path| !self.is_on(path))
    }
}

impl Heard {
    fn new(id: NetId) -> Self {
        let net = Net { name: readable(&id.name), id, step: 0, stand: Stand::Off, is_known: false };
        let (point, device, active) = Default::default();
        Self { net, point, device, known: Vec::new(), active, is_newest: false, is_veiled: false }
    }
}

fn kind_of(device: Said<'_>) -> u32 {
    match device.number("DeviceType") {
        VETH => CABLE,
        kind => kind,
    }
}

/// From percent to what the sign shows.
fn step(point: Said<'_>) -> u8 {
    match point.number("Strength") {
        0..25 => 0,
        25..50 => 1,
        50..70 => 2,
        _ => 3,
    }
}

fn guard(point: Said<'_>) -> Guard {
    const WITH_PASSWORD: u32 = 0x100 | 0x400;
    const WITH_ACCOUNT: u32 = 0x200 | 0x2000;
    let all = point.number("WpaFlags") | point.number("RsnFlags");
    if all & WITH_PASSWORD != 0 {
        Guard::Password
    } else if all & WITH_ACCOUNT != 0 {
        Guard::Company
    } else if all == 0 && point.number("Flags") & 1 != 0 {
        Guard::Old
    } else {
        Guard::Open
    }
}

#[cfg(test)]
#[path = "world_tests.rs"]
pub mod tests;
