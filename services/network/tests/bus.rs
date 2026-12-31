//! With a real bus, and a stand-in on it for NetworkManager, which knows one network and its password.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use plumora_bus::Trial;
use plumora_link::{Failed, Guard, NetId, Network, NetworkAct, Secret, Stand, State, Target, Way, Why};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{Connection, ObjectPath, ObjectServer, OwnedObjectPath, OwnedVariant, Variant, connection, fdo};

const PLACE: &str = "/org/freedesktop/NetworkManager";
const RADIO: &str = "/org/freedesktop/NetworkManager/Devices/1";
const POINT: &str = "/org/freedesktop/NetworkManager/AccessPoint/1";
const SAVED: &str = "/org/freedesktop/NetworkManager/Settings/1";
const ACTIVE: &str = "/org/freedesktop/NetworkManager/ActiveConnection/1";
const RIGHT: &str = "correct horse";

type Settings = HashMap<String, HashMap<String, OwnedVariant>>;

fn path(path: &'static str) -> ObjectPath<'static> {
    ObjectPath::try_from(path).unwrap()
}

struct Manager {
    is_on: bool,
}

#[zbus::interface(name = "org.freedesktop.NetworkManager")]
impl Manager {
    #[zbus(property)]
    fn wireless_enabled(&self) -> bool {
        self.is_on
    }

    #[zbus(property)]
    fn set_wireless_enabled(&mut self, on: bool) {
        self.is_on = on;
    }

    #[zbus(property)]
    fn wireless_hardware_enabled(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn connectivity(&self) -> u32 {
        4
    }

    #[zbus(property)]
    fn primary_connection(&self) -> ObjectPath<'static> {
        path(ACTIVE)
    }

    async fn add_and_activate_connection(
        &self,
        settings: Settings,
        _device: OwnedObjectPath,
        _point: OwnedObjectPath,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(connection)] bus: &Connection,
    ) -> fdo::Result<(ObjectPath<'static>, ObjectPath<'static>)> {
        let Variant::Str(password) = &*settings["802-11-wireless-security"]["psk"] else { panic!("it is a text") };
        let is_right = password.as_str() == RIGHT;
        server.at(SAVED, Saved(settings.clone())).await?;
        server.at(ACTIVE, Active(if is_right { 2 } else { 4 })).await?;
        let radio = server.interface::<_, Device>(RADIO).await?;
        let (state, reason) = if is_right { (100, 0) } else { (120, 7) };
        radio.get_mut().await.0 = state;
        radio.get().await.state_changed(radio.signal_emitter()).await?;
        // After it has answered, as the real one.
        let bus = bus.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let to = SignalEmitter::new(&bus, RADIO).unwrap();
            zbus::block_on(Device::moved(&to, state, 50, reason)).unwrap();
        });
        Ok((path(SAVED), path(ACTIVE)))
    }
}

struct Device(u32);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Device")]
impl Device {
    #[zbus(property)]
    fn device_type(&self) -> u32 {
        2
    }

    #[zbus(property)]
    fn state(&self) -> u32 {
        self.0
    }

    #[zbus(property)]
    fn active_connection(&self) -> ObjectPath<'static> {
        path(ACTIVE)
    }

    #[zbus(signal, name = "StateChanged")]
    async fn moved(to: &SignalEmitter<'_>, new: u32, old: u32, reason: u32) -> zbus::Result<()>;
}

struct Wireless;

#[zbus::interface(name = "org.freedesktop.NetworkManager.Device.Wireless")]
impl Wireless {
    #[zbus(property)]
    fn access_points(&self) -> Vec<ObjectPath<'static>> {
        vec![path(POINT)]
    }
}

struct Point;

#[zbus::interface(name = "org.freedesktop.NetworkManager.AccessPoint")]
impl Point {
    #[zbus(property)]
    fn ssid(&self) -> &[u8] {
        b"Home"
    }

    #[zbus(property)]
    fn strength(&self) -> u8 {
        80
    }

    #[zbus(property)]
    fn rsn_flags(&self) -> u32 {
        0x100
    }
}

struct Active(u32);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Connection.Active")]
impl Active {
    #[zbus(property)]
    fn connection(&self) -> ObjectPath<'static> {
        path(SAVED)
    }

    #[zbus(property)]
    fn state(&self) -> u32 {
        self.0
    }
}

struct Saved(Settings);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Settings.Connection")]
impl Saved {
    /// Without the password.
    fn get_settings(&self) -> Settings {
        let mut settings = self.0.clone();
        settings.get_mut("802-11-wireless-security").unwrap().remove("psk");
        settings
    }

    async fn delete(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        assert_eq!(header.path().unwrap().as_str(), SAVED);
        server.remove::<Active, _>(ACTIVE).await?;
        server.remove::<Self, _>(SAVED).await?;
        Ok(())
    }
}

fn manager(bus: &Trial) -> Connection {
    let builder = connection::Builder::address(bus.address.as_str())
        .serve_at("/org/freedesktop", fdo::ObjectManager)
        .serve_at(PLACE, Manager { is_on: true })
        .serve_at(RADIO, Device(30))
        .serve_at(RADIO, Wireless)
        .serve_at(POINT, Point)
        .name("org.freedesktop.NetworkManager");
    zbus::block_on(builder.build()).unwrap()
}

fn start(bus: &Trial) -> (plumora_network::Network, Receiver<State>) {
    let (teller, told) = channel();
    let tell = move |state| {
        // The test may be over.
        let _ = teller.send(state);
    };
    (plumora_network::Network::start(Some(bus.address.clone()), tell), told)
}

fn wait(told: &Receiver<State>, wanted: impl Fn(&Network) -> bool) -> Network {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = told.recv_timeout(until.saturating_duration_since(Instant::now())).expect("it is not told");
        if let State::Network(network) = state
            && wanted(&network)
        {
            return network;
        }
    }
}

#[test]
fn a_network_is_joined_and_forgotten() {
    let bus = Trial::new();
    let _manager = manager(&bus);
    let (service, told) = start(&bus);
    let network = wait(&told, |network| !network.nets.is_empty());
    let home = &network.nets[0];
    assert_eq!((home.name.as_str(), home.step, home.stand, home.is_known), ("Home", 3, Stand::Off, false));
    assert_eq!((network.way, network.failed), (None, None));

    let net = NetId { name: b"Home".to_vec(), guard: Guard::Password };
    let join = |password: &str| {
        service.act(NetworkAct::Join { net: net.clone(), password: Some(Secret(password.into())) }).unwrap();
    };
    join("wrong horse");
    let failed = Some(Failed { what: Target::Net(net.clone()), why: Why::WrongPassword });
    wait(&told, |network| network.failed == failed);
    // Nothing is left of it.
    wait(&told, |network| network.failed == failed && !network.nets[0].is_known);
    join(RIGHT);
    let network = wait(&told, |network| network.way.is_some() && network.nets[0].is_known);
    assert_eq!(network.way, Some(Way::Radio { name: "Home".into(), step: 3 }));
    assert_eq!((network.nets[0].stand, network.failed), (Stand::On, None));

    service.act(NetworkAct::Forget(net)).unwrap();
    wait(&told, |network| !network.nets[0].is_known);
    service.act(NetworkAct::Radio(false)).unwrap();
    wait(&told, |network| network.radio.is_some_and(|radio| !radio.is_on));
}

#[test]
fn it_may_come_later_and_go() {
    let bus = Trial::new();
    let (service, told) = start(&bus);
    // Nobody can do it, and nothing comes of it.
    service.act(NetworkAct::Search).unwrap();
    wait(&told, |network| *network == Network::default());
    let manager = manager(&bus);
    wait(&told, |network| !network.nets.is_empty());
    zbus::block_on(manager.close()).unwrap();
    wait(&told, |network| *network == Network::default());
}
