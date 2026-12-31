//! With a real bus, and stand-ins on it for UPower and for the service with the plans.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use plumora_bus::Trial;
use plumora_link::{Flow, Kind, Light, Plan, Power, PowerAct, State};
use zbus::object_server::SignalEmitter;
use zbus::{Connection, ObjectPath, Variant, connection, fdo};

const PLACE: &str = "/org/freedesktop/UPower";
const MOUSE: &str = "/org/freedesktop/UPower/devices/mouse";
const OWN: &str = "/org/freedesktop/UPower/devices/battery_BAT0";
const KEYS: &str = "/org/freedesktop/UPower/KbdBacklight";

struct Upower;

#[zbus::interface(name = "org.freedesktop.UPower")]
impl Upower {
    fn enumerate_devices(&self) -> Vec<ObjectPath<'static>> {
        // The last one has gone since.
        [OWN, MOUSE, "/gone"].map(|path| ObjectPath::try_from(path).unwrap()).to_vec()
    }

    #[zbus(property)]
    fn on_battery(&self) -> bool {
        true
    }
}

struct Device {
    kind: u32,
    level: f64,
}

#[zbus::interface(name = "org.freedesktop.UPower.Device")]
impl Device {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> u32 {
        self.kind
    }

    #[zbus(property)]
    fn model(&self) -> &str {
        "One"
    }

    #[zbus(property)]
    fn percentage(&self) -> f64 {
        self.level
    }

    #[zbus(property)]
    fn state(&self) -> u32 {
        2
    }

    #[zbus(property)]
    fn power_supply(&self) -> bool {
        self.kind == 2
    }
}

struct Keys(i32);

#[zbus::interface(name = "org.freedesktop.UPower.KbdBacklight")]
impl Keys {
    fn get_max_brightness(&self) -> i32 {
        3
    }

    fn get_brightness(&self) -> i32 {
        self.0
    }

    async fn set_brightness(&mut self, now: i32, #[zbus(signal_emitter)] all: SignalEmitter<'_>) -> fdo::Result<()> {
        self.0 = now;
        Ok(Self::brightness_changed(&all, now).await?)
    }

    #[zbus(signal)]
    async fn brightness_changed(all: &SignalEmitter<'_>, now: i32) -> zbus::Result<()>;
}

struct Plans(String);

#[zbus::interface(name = "net.hadess.PowerProfiles")]
impl Plans {
    #[zbus(property)]
    fn active_profile(&self) -> &str {
        &self.0
    }

    #[zbus(property)]
    fn set_active_profile(&mut self, word: String) {
        self.0 = word;
    }

    #[zbus(property)]
    fn profiles(&self) -> Vec<HashMap<String, Variant<'static>>> {
        let plan = |word| HashMap::from([("Profile".to_string(), Variant::from(word))]);
        ["performance", "power-saver", "something-new", "balanced"].map(plan).to_vec()
    }
}

fn upower(bus: &Trial) -> Connection {
    let builder = connection::Builder::address(bus.address.as_str())
        .serve_at(PLACE, Upower)
        .serve_at(OWN, Device { kind: 2, level: 82.0 })
        .serve_at(MOUSE, Device { kind: 5, level: 9.0 })
        .serve_at(KEYS, Keys(1))
        .name("org.freedesktop.UPower");
    zbus::block_on(builder.build()).unwrap()
}

fn plans(bus: &Trial) -> Connection {
    let builder = connection::Builder::address(bus.address.as_str())
        .serve_at("/net/hadess/PowerProfiles", Plans("balanced".into()))
        .name("net.hadess.PowerProfiles");
    zbus::block_on(builder.build()).unwrap()
}

fn start(bus: &Trial) -> (plumora_power::Power, Receiver<State>) {
    let (teller, told) = channel();
    let tell = move |state| {
        // The test may be over.
        let _ = teller.send(state);
    };
    (plumora_power::Power::start(Some(bus.address.clone()), tell), told)
}

fn wait(told: &Receiver<State>, wanted: impl Fn(&Power) -> bool) -> Power {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = told.recv_timeout(until.saturating_duration_since(Instant::now())).expect("it is not told");
        if let State::Power(power) = state
            && wanted(&power)
        {
            return power;
        }
    }
}

#[test]
fn everything_is_told_and_follows_each_change() {
    let bus = Trial::new();
    let (_upower, _plans) = (upower(&bus), plans(&bus));
    let (service, told) = start(&bus);
    let power = wait(&told, |power| power.battery.is_some());
    let battery = power.battery.unwrap();
    assert_eq!((battery.level, battery.flow, battery.minutes), (82, Flow::Drains, None));
    let thing = &power.things[0];
    assert_eq!((power.things.len(), thing.kind, thing.level, thing.name.as_str()), (1, Kind::Mouse, 9, "One"));
    assert_eq!(power.keys, Some(Light { now: 1, most: 3 }));
    assert_eq!((power.plan, power.plans), (Some(Plan::Balanced), vec![Plan::Saver, Plan::Balanced, Plan::Fast]));

    // More than there is.
    service.act(PowerAct::Keys(9)).unwrap();
    wait(&told, |power| power.keys == Some(Light { now: 3, most: 3 }));
    service.act(PowerAct::Plan(Plan::Fast)).unwrap();
    wait(&told, |power| power.plan == Some(Plan::Fast));
}

#[test]
fn a_service_may_come_later_and_go() {
    let bus = Trial::new();
    let (service, told) = start(&bus);
    // Nobody can do it, and nothing comes of it.
    service.act(PowerAct::Plan(Plan::Fast)).unwrap();
    wait(&told, |power| *power == Power::default());
    let upower = upower(&bus);
    let power = wait(&told, |power| power.battery.is_some());
    assert!(power.plans.is_empty());
    let plans = plans(&bus);
    wait(&told, |power| power.battery.is_some() && power.plan == Some(Plan::Balanced));
    zbus::block_on(upower.close()).unwrap();
    wait(&told, |power| power.battery.is_none() && power.keys.is_none() && power.plan.is_some());
    zbus::block_on(plans.close()).unwrap();
    wait(&told, |power| *power == Power::default());
}
