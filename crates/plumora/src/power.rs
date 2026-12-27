//! What UPower and logind say about the energy: the batteries, also those of a mouse or a headset, the light
//! below the keys, and in which ways the computer can sleep. UPower tells by itself when something changes.

use crate::worker::Teller;
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::sync_channel;
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator, connection, fdo::DBusProxy};
use zbus::zvariant::{DynamicDeserialize, OwnedObjectPath, OwnedValue};
use zbus::{MatchRule, Message, message::Type};

const UPOWER: &str = "org.freedesktop.UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const LIGHT: &str = "org.freedesktop.UPower.KbdBacklight";
const LIGHT_PATH: &str = "/org/freedesktop/UPower/KbdBacklight";

/// A service that hangs is not waited for any longer.
const PATIENCE: Duration = Duration::from_secs(2);
/// One change comes as several signals.
const TOGETHER: Duration = Duration::from_millis(200);
/// Nobody has more devices, and nobody reads a longer name.
const MOST: usize = 24;
const LONGEST: usize = 40;

/// Below this a device is almost empty, and above the other one it is charged again.
pub const LOW: u32 = 10;
pub const CHARGED: u32 = 20;

/// What a battery belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Computer,
    Ups,
    Mouse,
    Keyboard,
    Phone,
    Tablet,
    Game,
    Pen,
    Headset,
    Speaker,
    Other,
}

impl Kind {
    /// From the numbers of UPower. A cable has no battery.
    fn of(number: u32) -> Option<Self> {
        Some(match number {
            0 | 1 => return None,
            2 => Self::Computer,
            3 => Self::Ups,
            5 | 14 => Self::Mouse,
            6 => Self::Keyboard,
            7 | 8 => Self::Phone,
            10 => Self::Tablet,
            12 => Self::Game,
            13 => Self::Pen,
            17 | 19 => Self::Headset,
            18 | 21 => Self::Speaker,
            _ => Self::Other,
        })
    }
}

/// Something with a battery of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// The path of UPower, by which it is known again.
    pub place: String,
    pub kind: Kind,
    /// What it calls itself, which can be nothing.
    pub name: String,
    /// In percent.
    pub level: u32,
    pub charging: bool,
}

/// How much light the keys have, and the most that they can have.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Light {
    pub now: u32,
    pub most: u32,
}

/// Everything that UPower says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Supply {
    /// Of the computer, or of the UPS where that is all there is.
    pub battery: Option<(u32, bool)>,
    /// Whether that is a UPS, with which the computer goes off at once when it is empty, also asleep.
    pub is_ups: bool,
    /// Whether the computer lives from it now.
    pub drains: bool,
    pub devices: Vec<Device>,
    pub light: Option<Light>,
}

/// A device as UPower describes it, with how much it can hold.
struct Entry {
    device: Device,
    /// Whether the computer itself lives from it.
    supplies: bool,
    drains: bool,
    full: f64,
}

type Facts = HashMap<String, OwnedValue>;

fn number(facts: &Facts, name: &str) -> Option<u32> {
    facts.get(name).and_then(|value| u32::try_from(value).ok())
}

fn real(facts: &Facts, name: &str) -> Option<f64> {
    facts.get(name).and_then(|value| f64::try_from(value).ok()).filter(|value| value.is_finite())
}

fn is(facts: &Facts, name: &str) -> Option<bool> {
    facts.get(name).and_then(|value| bool::try_from(value).ok())
}

/// A text of another program for one line: no signs that change it, and no end that nobody reads.
pub fn line(text: &str, most: usize) -> String {
    let is_strange =
        |c: char| c.is_control() || matches!(c, '\u{200E}'..='\u{202E}' | '\u{2060}'..='\u{2069}');
    // What is far too long is not even looked at.
    let start = text.chars().take(most * 8).map(|c| if is_strange(c) { ' ' } else { c }).collect::<String>();
    let mut line = start.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > most {
        line = line.chars().take(most - 1).chain(['…']).collect();
    }
    line
}

/// Nothing for a cable, for what is not there, and for what does not say how full it is.
fn read(place: &str, facts: &Facts) -> Option<Entry> {
    const CHARGING: u32 = 1;
    const DRAINING: [u32; 3] = [2, 3, 6];
    let kind = Kind::of(number(facts, "Type")?)?;
    let level = real(facts, "Percentage")?.clamp(0.0, 100.0).round() as u32;
    let state = number(facts, "State").unwrap_or(0);
    // A mouse that is asleep says that it has nothing, and that it does not know.
    if is(facts, "IsPresent") == Some(false) || (level == 0 && state == 0) {
        return None;
    }
    let name = facts.get("Model").and_then(|value| <&str>::try_from(value).ok()).unwrap_or_default();
    let device = Device {
        place: place.to_string(),
        kind,
        name: line(name, LONGEST),
        level,
        charging: state == CHARGING,
    };
    // Some systems say of the battery of a mouse that it is one like that of the computer, but never this.
    let supplies = is(facts, "PowerSupply") == Some(true) && matches!(kind, Kind::Computer | Kind::Ups);
    let full = real(facts, "EnergyFull").filter(|full| *full > 0.0).unwrap_or(0.0);
    Some(Entry { device, supplies, drains: DRAINING.contains(&state), full })
}

/// Several batteries of the computer count as one, each for as much as it can hold.
fn together(entries: Vec<Entry>) -> Supply {
    let (own, others): (Vec<Entry>, Vec<Entry>) = entries.into_iter().partition(|entry| entry.supplies);
    let (own, ups): (Vec<Entry>, Vec<Entry>) =
        own.into_iter().partition(|entry| entry.device.kind == Kind::Computer);
    let is_ups = own.is_empty() && !ups.is_empty();
    let (main, rest) = if own.is_empty() { (ups, Vec::new()) } else { (own, ups) };
    let knows_all = main.iter().all(|entry| entry.full > 0.0);
    let weight = |entry: &Entry| if knows_all { entry.full } else { 1.0 };
    let all: f64 = main.iter().map(weight).sum();
    let level = main.iter().map(|entry| f64::from(entry.device.level) * weight(entry) / all).sum::<f64>();
    let charging = main.iter().any(|entry| entry.device.charging);
    Supply {
        battery: (!main.is_empty()).then(|| (level.round().clamp(0.0, 100.0) as u32, charging)),
        is_ups,
        drains: !charging && main.iter().any(|entry| entry.drains),
        devices: rest.into_iter().chain(others).map(|entry| entry.device).collect(),
        light: None,
    }
}

/// The bus of the system for a few questions.
fn system() -> zbus::Result<Connection> {
    connection::Builder::system()?.method_timeout(PATIENCE).build()
}

/// An answer, if it has the right form.
fn taken<T: for<'a> DynamicDeserialize<'a>>(answer: zbus::Result<Message>) -> zbus::Result<T> {
    answer?.body().deserialize()
}

fn ask<T: for<'a> DynamicDeserialize<'a>>(
    bus: &Connection,
    path: &str,
    interface: &str,
    method: &str,
) -> zbus::Result<T> {
    taken(bus.call_method(Some(UPOWER), path, Some(interface), method, &()))
}

fn facts(bus: &Connection, path: &str, interface: &str) -> zbus::Result<Facts> {
    let properties = Some("org.freedesktop.DBus.Properties");
    taken(bus.call_method(Some(UPOWER), path, properties, "GetAll", &(interface,)))
}

/// Everything at once. An error is that UPower is not there or does not answer.
fn supply(bus: &Connection) -> zbus::Result<Supply> {
    let main = "/org/freedesktop/UPower";
    let devices: Vec<OwnedObjectPath> = ask(bus, main, UPOWER, "EnumerateDevices")?;
    let mut entries = Vec::new();
    for device in devices.iter().take(MOST) {
        match facts(bus, device.as_str(), DEVICE) {
            Ok(facts) => entries.extend(read(device.as_str(), &facts)),
            // One that hangs would make every other one wait as long.
            Err(error @ zbus::Error::InputOutput(_)) => return Err(error),
            // It has gone meanwhile, or says nonsense.
            Err(_) => {}
        }
    }
    let mut supply = together(entries);
    if let Ok(facts) = facts(bus, main, UPOWER) {
        // A battery that only waits is not in use.
        supply.drains &= is(&facts, "OnBattery") != Some(false);
    }
    supply.light = light_on(bus).map(|(_, light)| light);
    Ok(supply)
}

/// For whoever asks without the desktop.
pub fn has_only_ups() -> bool {
    system().and_then(|bus| supply(&bus)).is_ok_and(|supply| supply.is_ups)
}

/// The light below the keys, and its path. Newer versions of UPower have one for each keyboard, and not all
/// of them have one for all together.
fn light_on(bus: &Connection) -> Option<(String, Light)> {
    let look = |path: &str| {
        let number = |method: &str| ask::<i32>(bus, path, LIGHT, method).ok()?.try_into().ok();
        let most: u32 = number("GetMaxBrightness").filter(|most| *most > 0)?;
        let now: u32 = number("GetBrightness")?;
        Some((path.to_string(), Light { now: now.min(most), most }))
    };
    look(LIGHT_PATH).or_else(|| {
        let all: Vec<OwnedObjectPath> =
            ask(bus, "/org/freedesktop/UPower", UPOWER, "EnumerateKbdBacklights").ok()?;
        all.iter().take(MOST).find_map(|path| look(path.as_str()))
    })
}

/// Gives the keys so much light.
pub fn set_light(now: u32) {
    let done = system().and_then(|bus| {
        let Some((path, light)) = light_on(&bus) else { return Ok(()) };
        let now = now.min(light.most) as i32;
        bus.call_method(Some(UPOWER), path.as_str(), Some(LIGHT), "SetBrightness", &(now,)).map(|_| ())
    });
    if let Err(error) = done {
        eprintln!("the light of the keys stays as it is: {error}");
    }
}

/// What a key for the light of the keys does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    More,
    Less,
    /// Off, and all of it when it was off.
    Turn,
}

impl Light {
    pub fn part(self) -> f32 {
        self.now as f32 / self.most.max(1) as f32
    }

    /// The light for a place on a slider.
    pub fn at(self, part: f32) -> u32 {
        (part.clamp(0.0, 1.0) * self.most as f32).round() as u32
    }

    /// Many keyboards have only two or three steps, others have hundreds.
    fn after(self, step: Step) -> u32 {
        let one = (self.most / 10).max(1);
        match step {
            Step::More => self.now.saturating_add(one).min(self.most),
            Step::Less => self.now.saturating_sub(one),
            Step::Turn if self.now > 0 => 0,
            Step::Turn => self.most,
        }
    }
}

/// Does what a key means, and tells how much light there is then.
pub fn step_light(step: Step) -> Option<Light> {
    let bus = system().ok()?;
    let (path, light) = light_on(&bus)?;
    let now = light.after(step);
    let words = (now as i32,);
    bus.call_method(Some(UPOWER), path.as_str(), Some(LIGHT), "SetBrightness", &words).ok()?;
    Some(Light { now, ..light })
}

/// The ways to sleep in which the memory goes to the disk. Only some computers have them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Ways {
    pub hibernate: bool,
    /// First as usual, and after some time on the disk.
    pub later: bool,
}

/// Asks logind, which knows whether there is room for the memory.
pub fn ways() -> Ways {
    let Ok(bus) = system() else { return Ways::default() };
    let can = |method: &str| {
        let (path, manager) = ("/org/freedesktop/login1", Some("org.freedesktop.login1.Manager"));
        let answer = bus.call_method(Some("org.freedesktop.login1"), path, manager, method, &());
        // `challenge` asks for a password, which is no way for a battery that is empty.
        taken::<String>(answer).is_ok_and(|answer| answer == "yes")
    };
    Ways { hibernate: can("CanHibernate"), later: can("CanSuspendThenHibernate") }
}

/// Whether something may be different after this signal. Another one is no reason to ask for everything.
fn says_something(signal: &Message) -> bool {
    signal.header().member().is_some_and(|name| {
        matches!(
            name.as_str(),
            "NameOwnerChanged"
                | "PropertiesChanged"
                | "DeviceAdded"
                | "DeviceRemoved"
                | "BrightnessChanged"
                | "BrightnessChangedWithSource"
        )
    })
}

/// Tells the shell what UPower says, now and after every change, for as long as the desktop runs. Without
/// UPower it tells nothing, and waits until there is one.
pub fn watch(teller: Teller) {
    let (bell, rung) = sync_channel::<bool>(1);
    let listen = move || -> zbus::Result<()> {
        // A connection of its own: signals that wait to be read would keep answers away.
        let bus = Connection::system()?;
        let signals = MessageIterator::from(&bus);
        let service = DBusProxy::new(&bus)?;
        let all = || MatchRule::builder().msg_type(Type::Signal);
        service.add_match_rule(all().sender(UPOWER)?.build())?;
        let owner = all().sender("org.freedesktop.DBus")?.member("NameOwnerChanged")?;
        service.add_match_rule(owner.add_arg(UPOWER)?.build())?;
        // Now nothing is missed any more.
        _ = bell.try_send(true);
        for signal in signals {
            let signal = signal?;
            if signal.message_type() != Type::Signal {
                continue;
            }
            if !says_something(&signal) {
                continue;
            }
            let names = signal.body();
            // Asking one that has just ended would start it again, and if it always ends, for ever.
            let has_ended = signal.header().member().is_some_and(|name| name == "NameOwnerChanged")
                && names
                    .deserialize::<(&str, &str, &str)>()
                    .is_ok_and(|(name, _, new)| name == UPOWER && new.is_empty());
            _ = bell.try_send(!has_ended);
        }
        Ok(())
    };
    std::thread::spawn(move || {
        if let Err(error) = listen() {
            eprintln!("the battery is only seen once in a minute: {error}");
        }
    });
    std::thread::spawn(move || {
        let mut last = None;
        while let Ok(first) = rung.recv() {
            std::thread::sleep(TOGETHER);
            let is_there = rung.try_iter().last().unwrap_or(first);
            let now = if is_there { system().and_then(|bus| supply(&bus)).ok() } else { None };
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                teller.tell(move |shell| shell.take_supply(now));
            }
        }
    });
}

/// Whether the computer lives from its battery, as the kernel says it, for a system without UPower.
pub fn is_draining() -> bool {
    is_draining_in(Path::new("/sys/class/power_supply"))
}

fn is_draining_in(folder: &Path) -> bool {
    let supplies = folder.read_dir().into_iter().flatten().flatten().map(|supply| supply.path());
    let is_so = |supply: &Path| {
        let is = |name: &str, value: &str| {
            std::fs::read_to_string(supply.join(name)).is_ok_and(|text| text.trim() == value)
        };
        is("type", "Battery") && !is("scope", "Device") && is("status", "Discharging")
    };
    supplies.into_iter().any(|supply| is_so(&supply))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn facts(all: &[(&str, Value)]) -> Facts {
        let owned = |value: &Value| value.try_to_owned().unwrap();
        all.iter().map(|(name, value)| (name.to_string(), owned(value))).collect()
    }

    fn battery(kind: u32, level: f64, state: u32, supplies: bool, full: f64) -> Entry {
        let all = [
            ("Type", Value::U32(kind)),
            ("Percentage", Value::F64(level)),
            ("State", Value::U32(state)),
            ("PowerSupply", Value::Bool(supplies)),
            ("EnergyFull", Value::F64(full)),
        ];
        read("/a", &facts(&all)).unwrap()
    }

    #[test]
    fn only_a_change_is_a_reason_to_ask() {
        let is_one = |interface: &str, member: &str| {
            says_something(&Message::signal("/a", interface, member).unwrap().build(&()).unwrap())
        };
        assert!(is_one("org.freedesktop.DBus.Properties", "PropertiesChanged"));
        assert!(is_one(UPOWER, "DeviceAdded") && is_one(LIGHT, "BrightnessChanged"));
        assert!(!is_one("org.freedesktop.DBus.Mock", "MethodCalled"));
    }

    #[test]
    fn two_batteries_count_for_what_they_hold() {
        let supply = together(vec![battery(2, 100.0, 4, true, 10.0), battery(2, 50.0, 2, true, 40.0)]);
        assert_eq!((supply.battery, supply.drains), (Some((60, false)), true));
        // Where one does not say how much that is, all are alike.
        let supply = together(vec![battery(2, 100.0, 1, true, 0.0), battery(2, 50.0, 2, true, 40.0)]);
        assert_eq!((supply.battery, supply.drains), (Some((75, true)), false));
        assert_eq!(together(Vec::new()), Supply::default());
    }

    #[test]
    fn a_ups_counts_where_there_is_no_other_battery() {
        let supply = together(vec![battery(3, 30.0, 2, true, 0.0), battery(5, 8.0, 2, false, 0.0)]);
        assert_eq!((supply.battery, supply.drains), (Some((30, false)), true));
        assert!(supply.is_ups);
        assert_eq!(supply.devices.iter().map(|device| device.kind).collect::<Vec<_>>(), [Kind::Mouse]);
        let supply = together(vec![battery(3, 30.0, 2, true, 0.0), battery(2, 80.0, 1, true, 0.0)]);
        assert_eq!((supply.battery, supply.drains), (Some((80, true)), false));
        assert!(!supply.is_ups);
        assert_eq!(supply.devices.iter().map(|device| device.kind).collect::<Vec<_>>(), [Kind::Ups]);
    }

    #[test]
    fn nonsense_of_a_device_does_no_harm() {
        let with = |name: &'static str, value: Value<'static>| {
            let mut all = facts(&[
                ("Type", Value::U32(5)),
                ("Percentage", Value::F64(40.0)),
                ("State", Value::U32(2)),
                ("Model", Value::from("Mouse")),
            ]);
            all.insert(name.to_string(), value.try_to_owned().unwrap());
            read("/a", &all).map(|entry| entry.device)
        };
        let level = |value: f64| with("Percentage", Value::F64(value)).map(|device| device.level);
        assert_eq!([level(-5.0), level(1e300), level(40.4)], [Some(0), Some(100), Some(40)]);
        assert_eq!([level(f64::NAN), level(f64::INFINITY)], [None, None]);
        assert_eq!(with("Percentage", Value::from("full")), None);
        assert_eq!(with("Type", Value::from("mouse")), None);
        assert_eq!(with("Type", Value::U32(1)), None);
        assert_eq!(with("Type", Value::U32(u32::MAX)).unwrap().kind, Kind::Other);
        assert_eq!(with("IsPresent", Value::Bool(false)), None);
        assert_eq!(with("Model", Value::U32(7)).unwrap().name, "");
        let name = with("Model", Value::from("a\nb\u{202E}c ".repeat(9999))).unwrap().name;
        assert!(name.starts_with("a b c a b") && name.chars().count() == LONGEST && name.ends_with('…'));
        assert!(read("/a", &Facts::new()).is_none());
    }

    #[test]
    fn a_mouse_that_sleeps_is_not_empty() {
        let all = [("Type", Value::U32(5)), ("Percentage", Value::F64(0.0)), ("State", Value::U32(0))];
        assert!(read("/a", &facts(&all)).is_none());
    }

    #[test]
    fn the_light_of_the_keys_has_few_steps_or_many() {
        let few = Light { now: 1, most: 2 };
        assert_eq!([few.after(Step::More), few.after(Step::Less), few.after(Step::Turn)], [2, 0, 0]);
        let many = Light { now: 250, most: 255 };
        assert_eq!([many.after(Step::More), many.after(Step::Less)], [255, 225]);
        assert_eq!(Light { now: 0, most: 3 }.after(Step::Turn), 3);
        assert_eq!([few.at(0.0), few.at(0.6), few.at(9.0)], [0, 1, 2]);
    }

    #[test]
    fn the_kernel_knows_what_drains() {
        let folder = std::env::temp_dir().join(format!("undora-drain-{}", std::process::id()));
        let add = |name: &str, files: &[(&str, &str)]| {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            files.iter().for_each(|(file, text)| std::fs::write(folder.join(name).join(file), text).unwrap());
        };
        assert!(!is_draining_in(&folder));
        add("mouse", &[("type", "Battery\n"), ("scope", "Device\n"), ("status", "Discharging\n")]);
        assert!(!is_draining_in(&folder));
        add("BAT0", &[("type", "Battery\n"), ("status", "Discharging\n")]);
        assert!(is_draining_in(&folder));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
