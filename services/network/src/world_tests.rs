use std::collections::HashMap;

use plumora_link::{Guard, Hotspot, Network, Radio, Stand, Trouble, Way, Why};
use zbus::{ObjectPath, Variant};

use super::{ACTIVE, CABLE, DEVICE, HOTSPOT, MANAGER, MODEM, MOST, PLACE, POINT, VETH, WIFI, WIRELESS, World};
use crate::know::{Known, Values};

const RADIO: &str = "/radio";

fn values<const N: usize>(values: [(&str, Variant<'static>); N]) -> Values {
    values.into_iter().map(|(name, value)| (name.to_string(), value.try_into().unwrap())).collect()
}

fn path(path: &'static str) -> Variant<'static> {
    ObjectPath::try_from(path).unwrap().into()
}

fn put<const N: usize>(world: &mut World, path: &str, interface: &str, all: [(&str, Variant<'static>); N]) {
    world.come(path, HashMap::from([(interface.to_string(), values(all))]));
}

fn set(world: &mut World, path: &str, interface: &str, name: &str, value: Variant<'static>) {
    world.change(path, interface, values([(name, value)]));
}

pub fn known(name: &str, guard: Guard) -> Known {
    let (name, net) = (name.to_string(), name.as_bytes().to_vec());
    Known { name, kind: "802-11-wireless".into(), net, guard, ..Known::default() }
}

/// A computer with Wi-Fi, which is connected with the first sender of `Home`.
pub fn at_home() -> World {
    let mut world = World::default();
    let manager = [
        ("WirelessEnabled", true.into()),
        ("WirelessHardwareEnabled", true.into()),
        ("Connectivity", 4_u32.into()),
        ("PrimaryConnection", path("/active")),
    ];
    put(&mut world, PLACE, MANAGER, manager);
    let device = [("DeviceType", WIFI.into()), ("State", 100_u32.into()), ("ActiveConnection", path("/active"))];
    put(&mut world, RADIO, DEVICE, device);
    let senders: [(&[u8], u32, u8); 8] = [
        (b"Home", 0x100, 45),
        (b"Home", 0x100, 90),
        (b"Home", 0, 95),
        (b"Work", 0x200, 60),
        (b"Grandma", 0x400, 10),
        (b"", 0x100, 99),
        (&[0, 0], 0x100, 99),
        (b"Cafe", 0x800, 30),
    ];
    let mut paths = Vec::new();
    for (number, (name, flags, strength)) in senders.into_iter().enumerate() {
        let path = format!("/point/{}", number + 1);
        let point = [
            ("Ssid", name.to_vec().into()),
            ("Flags", u32::from(flags != 0).into()),
            ("RsnFlags", flags.into()),
            ("Mode", 2_u32.into()),
            ("Strength", strength.into()),
        ];
        put(&mut world, &path, POINT, point);
        paths.push(ObjectPath::try_from(path).unwrap());
    }
    put(&mut world, RADIO, WIRELESS, [("ActiveAccessPoint", path("/point/1")), ("AccessPoints", paths.into())]);
    world.learn("/known/1", known("Home", Guard::Password));
    world.learn("/known/2", known("Home", Guard::Password));
    world.learn("/known/3", known("Grandma", Guard::Password));
    put(&mut world, "/active", ACTIVE, [("Connection", path("/known/1")), ("State", 2_u32.into())]);
    world
}

pub fn can_share(world: &mut World) {
    set(world, RADIO, WIRELESS, "WirelessCapabilities", 0x40_u32.into());
}

#[test]
fn senders_of_one_name_are_one_network() {
    let told = at_home().told();
    let names: Vec<_> = told.nets.iter().map(|net| (net.name.as_str(), net.id.guard, net.step)).collect();
    // The one that is on, those that are known, and the others as they are heard. One of the same name without a password
    // is somebody else's.
    let wanted = [
        ("Home", Guard::Password, 3),
        ("Grandma", Guard::Password, 0),
        ("Home", Guard::Open, 3),
        ("Work", Guard::Company, 2),
        ("Cafe", Guard::Open, 1),
    ];
    assert_eq!(names, wanted);
    let known: Vec<_> = told.nets.iter().map(|net| (net.stand, net.is_known)).collect();
    assert_eq!(known[..3], [(Stand::On, true), (Stand::Off, true), (Stand::Off, false)]);
    assert_eq!(told.radio, Some(Radio { is_on: true, is_allowed: true }));
    assert_eq!(told.way, Some(Way::Radio { name: "Home".into(), step: 1 }));
}

#[test]
fn a_trouble_only_counts_where_something_is_connected() {
    let mut world = at_home();
    set(&mut world, PLACE, MANAGER, "Connectivity", 2_u32.into());
    assert_eq!(world.told().trouble, Some(Trouble::Portal));
    assert_eq!(world.told().login.as_deref(), Some("http://example.com/"));
    for (asked, opens) in [("http://check.example.org/a", true), ("file:///etc/passwd", false), ("http://a b", false)] {
        set(&mut world, PLACE, MANAGER, "ConnectivityCheckUri", asked.into());
        assert_eq!(world.told().login.as_deref() == Some(asked), opens, "{asked}");
    }
    set(&mut world, PLACE, MANAGER, "Connectivity", 1_u32.into());
    assert_eq!(world.told().trouble, Some(Trouble::NoInternet));
    set(&mut world, RADIO, DEVICE, "State", 50_u32.into());
    world.go("/active");
    let told = world.told();
    assert_eq!((told.way, told.begins, told.trouble), (None, true, None));
}

#[test]
fn what_is_used_counts_more_than_what_is_better() {
    let mut world = at_home();
    let cable = [("DeviceType", CABLE.into()), ("State", 100_u32.into()), ("ActiveConnection", path("/cable"))];
    put(&mut world, "/wire", DEVICE, cable);
    assert!(matches!(world.told().way, Some(Way::Radio { .. })));
    set(&mut world, PLACE, MANAGER, "PrimaryConnection", path("/cable"));
    assert_eq!(world.told().way, Some(Way::Cable));
    // While a VPN is the way, what is below it is told.
    set(&mut world, PLACE, MANAGER, "PrimaryConnection", path("/tunnel"));
    assert_eq!(world.told().way, Some(Way::Cable));
    world.go("/wire");
    put(&mut world, "/veth", DEVICE, [("DeviceType", VETH.into()), ("State", 100_u32.into())]);
    assert_eq!(world.told().way, Some(Way::Cable));
    // One that is left alone does not count.
    set(&mut world, "/veth", DEVICE, "State", 10_u32.into());
    assert!(matches!(world.told().way, Some(Way::Radio { .. })));
}

#[test]
fn a_bridge_is_a_cable_but_a_vpn_is_not() {
    let mut world = World::default();
    put(&mut world, PLACE, MANAGER, [("PrimaryConnection", path("/bridge"))]);
    put(&mut world, "/bridge", ACTIVE, [("Type", "bridge".into()), ("State", 2_u32.into())]);
    assert_eq!(world.told().way, Some(Way::Cable));
    set(&mut world, "/bridge", ACTIVE, "Type", "wireguard".into());
    assert_eq!(world.told(), Network { is_there: true, ..Network::default() });
}

#[test]
fn a_hidden_network_that_is_used_is_told() {
    let mut world = at_home();
    world.learn("/known/4", known("Cellar", Guard::Password));
    set(&mut world, "/active", ACTIVE, "Connection", path("/known/4"));
    set(&mut world, RADIO, WIRELESS, "ActiveAccessPoint", path("/point/6"));
    let told = world.told();
    assert_eq!((told.nets[0].name.as_str(), told.nets[0].stand), ("Cellar", Stand::On));
    assert_eq!(told.way, Some(Way::Radio { name: "Cellar".into(), step: 3 }));
}

#[test]
fn a_hotspot_is_told_where_there_can_be_one() {
    let mut world = at_home();
    assert_eq!(world.told().hotspot, None);
    can_share(&mut world);
    assert_eq!(world.told().hotspot, Some(Hotspot { name: None, stand: Stand::Off }));
    let own = Known { name: HOTSPOT.into(), is_hotspot: true, ..known("Mine", Guard::Password) };
    world.learn("/known/1", own.clone());
    let hotspot = |stand| Some(Hotspot { name: Some("Mine".into()), stand });
    assert_eq!(world.told().hotspot, hotspot(Stand::On));
    set(&mut world, RADIO, DEVICE, "State", 70_u32.into());
    let told = world.told();
    assert_eq!((told.hotspot, told.begins), (hotspot(Stand::Begins), false));
    world.learn("/known/1", known("Home", Guard::Password));
    world.learn("/known/8", own);
    assert_eq!(world.told().hotspot, hotspot(Stand::Off));
}

#[test]
fn a_hotspot_is_no_network_to_join() {
    let mut world = at_home();
    world.learn("/known/1", Known { is_hotspot: true, ..known("Mine", Guard::Password) });
    let told = world.told();
    assert!(told.nets.is_empty() && told.way.is_none() && told.radio.is_some());
}

#[test]
fn a_vpn_begins_and_works() {
    let mut world = at_home();
    world.learn("/known/5", Known { name: "Work".into(), kind: "vpn".into(), uuid: "u".into(), ..Known::default() });
    let stand = |world: &World| world.told().tunnels[0].stand;
    assert_eq!(stand(&world), Stand::Off);
    put(&mut world, "/tunnel", ACTIVE, [("Connection", path("/known/5")), ("State", 1_u32.into())]);
    assert_eq!(stand(&world), Stand::Begins);
    set(&mut world, "/tunnel", ACTIVE, "State", 2_u32.into());
    assert_eq!(stand(&world), Stand::On);
    assert_eq!(world.told().tunnels[0].id, "u");
}

#[test]
fn nonsense_changes_nothing() {
    let mut world = at_home();
    let before = world.told();
    set(&mut world, "/nowhere", DEVICE, "State", 100_u32.into());
    set(&mut world, PLACE, "org.example.Other", "Connectivity", 1_u32.into());
    assert_eq!(world.told(), before);
    let wrong = values([("Ssid", "text".into()), ("Strength", "x".into()), ("Mode", 1.5.into())]);
    world.change("/point/5", POINT, wrong);
    assert_eq!(world.told().nets.len(), before.nets.len() - 1);
    set(&mut world, RADIO, WIRELESS, "AccessPoints", "x".into());
    // Only the one that it uses is left.
    assert_eq!(world.told().nets.len(), 1);
}

#[test]
fn there_is_an_end_to_what_is_kept() {
    let mut world = World::default();
    for number in 0..MOST + 10 {
        let path = format!("/{number}");
        world.come(&path, HashMap::new());
        world.learn(&path, Known::default());
        world.device_is(&path, 120, 7);
    }
    assert_eq!([world.objects.len(), world.known.len(), world.failures.len()], [MOST; 3]);
}

#[test]
fn the_device_knows_best_why_it_failed() {
    let mut world = at_home();
    world.device_is(RADIO, 100, 0);
    assert_eq!(world.failure("/active", RADIO), None);
    world.active_is("/active", 4, 3);
    assert_eq!(world.failure("/active", RADIO), Some(Why::Other));
    world.device_is(RADIO, 120, 7);
    assert_eq!(world.failure("/active", RADIO), Some(Why::WrongPassword));
    world.forget_failures();
    assert_eq!(world.failure("/active", RADIO), None);
}

#[test]
fn only_a_modem_has_a_radio_for_mobile_networks() {
    let mut world = at_home();
    assert_eq!(world.told().mobile, None);
    put(&mut world, "/modem", DEVICE, [("DeviceType", MODEM.into()), ("State", 30_u32.into())]);
    assert_eq!(world.told().mobile, Some(false));
    set(&mut world, PLACE, MANAGER, "WwanEnabled", true.into());
    assert_eq!(world.told().mobile, Some(true));
}
