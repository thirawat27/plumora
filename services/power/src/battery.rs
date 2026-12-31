//! What UPower says about batteries.

use std::collections::HashMap;

use plumora_base::clean;
use plumora_bus::is_refused;
use plumora_link::{Battery, Flow, Kind, Thing};
use zbus::{Connection, OwnedObjectPath, Variant};

pub const UPOWER: &str = "org.freedesktop.UPower";
pub const PLACE: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
/// Nobody has more devices, and nobody reads a longer name.
pub const MOST: usize = 24;
const LONGEST: usize = 40;

type Values<'a> = HashMap<String, Variant<'a>>;

#[derive(Default)]
pub struct Batteries {
    pub battery: Option<Battery>,
    pub things: Vec<Thing>,
}

/// One as UPower describes it.
#[derive(Debug, PartialEq)]
struct Entry {
    thing: Thing,
    /// Whether the computer lives from it, and whether it is one of its own and not a UPS.
    supplies: bool,
    is_own: bool,
    flow: Flow,
    /// What it holds now and at most, and how much goes in or out in an hour. Nothing where that is not said.
    now: f64,
    full: f64,
    rate: f64,
}

/// An error is that UPower is not there, or that something does not answer.
pub fn ask(connection: &Connection) -> zbus::Result<Batteries> {
    let paths: Vec<OwnedObjectPath> = question(connection, PLACE, UPOWER, "EnumerateDevices")?;
    let mut entries = Vec::new();
    for path in paths.iter().take(MOST) {
        match values(connection, path.as_str(), DEVICE, read) {
            Ok(entry) => entries.extend(entry),
            // It has gone meanwhile.
            Err(error) if is_refused(&error) => {}
            // One that is silent would let every other one wait as long.
            Err(error) => return Err(error),
        }
    }
    let on_battery = values(connection, PLACE, UPOWER, |values| flag(values, "OnBattery")).ok().flatten();
    Ok(together(entries, on_battery))
}

/// Asks UPower something without any words beside it.
pub fn question<T>(connection: &Connection, path: &str, interface: &str, what: &str) -> zbus::Result<T>
where
    T: for<'a> zbus::wire::DynamicDeserialize<'a>,
{
    zbus::block_on(connection.call_method(Some(UPOWER), path, Some(interface), what, &()))?.body().deserialize()
}

fn values<T>(connection: &Connection, path: &str, interface: &str, read: impl Fn(&Values<'_>) -> T) -> zbus::Result<T> {
    let properties = Some("org.freedesktop.DBus.Properties");
    let answer = zbus::block_on(connection.call_method(Some(UPOWER), path, properties, "GetAll", &(interface,)))?;
    let body = answer.body();
    Ok(read(&body.deserialize()?))
}

fn flag(values: &Values<'_>, name: &str) -> Option<bool> {
    if let Some(Variant::Bool(is)) = values.get(name) { Some(*is) } else { None }
}

fn number(values: &Values<'_>, name: &str) -> Option<u32> {
    if let Some(Variant::U32(number)) = values.get(name) { Some(*number) } else { None }
}

fn real(values: &Values<'_>, name: &str) -> Option<f64> {
    let Some(Variant::F64(number)) = values.get(name) else { return None };
    Some(*number).filter(|number| number.is_finite())
}

/// Nothing for a cable, for what is not there, and for what does not say how full it is.
fn read(values: &Values<'_>) -> Option<Entry> {
    let number_of_kind = number(values, "Type")?;
    let kind = match number_of_kind {
        // Unknown, and a cable.
        0 | 1 => return None,
        3 => Kind::Ups,
        5 | 14 => Kind::Mouse,
        6 => Kind::Keyboard,
        7 | 8 => Kind::Phone,
        10 => Kind::Tablet,
        12 => Kind::Game,
        13 => Kind::Pen,
        17 | 19 => Kind::Headset,
        18 | 21 => Kind::Speaker,
        _ => Kind::Other,
    };
    let level = real(values, "Percentage")?.clamp(0.0, 100.0).round() as u8;
    let state = number(values, "State").unwrap_or(0);
    // A mouse that is asleep says that it has nothing, and that it does not know.
    if flag(values, "IsPresent") == Some(false) || (level == 0 && state == 0) {
        return None;
    }
    let flow = match state {
        1 => Flow::Fills,
        2 | 3 | 6 => Flow::Drains,
        _ => Flow::Rests,
    };
    let name = if let Some(Variant::Str(name)) = values.get("Model") { clean(name.as_str()) } else { String::new() };
    let is_own = number_of_kind == 2;
    let amount = |name: &str| real(values, name).unwrap_or(0.0).max(0.0);
    Some(Entry {
        thing: Thing { kind, name: name.chars().take(LONGEST).collect(), level, fills: flow == Flow::Fills },
        // Some systems say of the battery of a mouse that it is one like that of the computer, but never this.
        supplies: flag(values, "PowerSupply") == Some(true) && (is_own || kind == Kind::Ups),
        is_own,
        flow,
        now: amount("Energy"),
        full: amount("EnergyFull"),
        rate: amount("EnergyRate"),
    })
}

/// Several batteries of the computer count as one, each for as much as it can hold.
fn together(entries: Vec<Entry>, on_battery: Option<bool>) -> Batteries {
    let (supplies, others): (Vec<_>, Vec<_>) = entries.into_iter().partition(|entry| entry.supplies);
    let (own, ups): (Vec<_>, Vec<_>) = supplies.into_iter().partition(|entry| entry.is_own);
    let is_ups = own.is_empty() && !ups.is_empty();
    let (main, rest) = if own.is_empty() { (ups, Vec::new()) } else { (own, ups) };
    Batteries {
        battery: (!main.is_empty()).then(|| as_one(&main, is_ups, on_battery)),
        things: rest.into_iter().chain(others).map(|entry| entry.thing).collect(),
    }
}

fn as_one(all: &[Entry], is_ups: bool, on_battery: Option<bool>) -> Battery {
    let knows_all = all.iter().all(|entry| entry.full > 0.0);
    let weight = |entry: &Entry| if knows_all { entry.full } else { 1.0 };
    let sum = |of: &dyn Fn(&Entry) -> f64| all.iter().map(of).sum::<f64>();
    let level = sum(&|entry| f64::from(entry.thing.level) * weight(entry)) / sum(&weight);
    let is = |flow: Flow| all.iter().any(|entry| entry.flow == flow);
    let flow = match () {
        () if is(Flow::Fills) => Flow::Fills,
        // One that only waits says sometimes that it drains.
        () if is(Flow::Drains) && on_battery != Some(false) => Flow::Drains,
        () => Flow::Rests,
    };
    let left = match flow {
        Flow::Fills => sum(&|entry| (entry.full - entry.now).max(0.0)),
        Flow::Drains => sum(&|entry| entry.now),
        Flow::Rests => 0.0,
    };
    let minutes = left / sum(&|entry| entry.rate) * 60.0;
    // More than two days is no use for anybody, and comes from a rate that is not right yet.
    let is_possible = knows_all && minutes.is_finite() && (1.0..=2880.0).contains(&minutes);
    Battery {
        level: level.round().clamp(0.0, 100.0) as u8,
        flow,
        minutes: is_possible.then(|| minutes.round() as u32),
        is_ups,
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::{Battery, Flow, Kind};
    use zbus::Variant;

    use super::{Entry, Values, read, together};

    fn values<'a>(all: &[(&str, Variant<'a>)]) -> Values<'a> {
        all.iter().map(|(name, value)| (name.to_string(), value.try_clone().unwrap())).collect()
    }

    /// Of 10, 50 or another size, with a rate of 10.
    fn battery(kind: u32, level: f64, state: u32, full: f64) -> Entry {
        let all = [
            ("Type", Variant::U32(kind)),
            ("Percentage", Variant::F64(level)),
            ("State", Variant::U32(state)),
            ("PowerSupply", Variant::Bool(kind < 4)),
            ("Energy", Variant::F64(full * level / 100.0)),
            ("EnergyFull", Variant::F64(full)),
            ("EnergyRate", Variant::F64(10.0)),
        ];
        read(&values(&all)).unwrap()
    }

    fn one(entries: Vec<Entry>, on_battery: Option<bool>) -> Battery {
        together(entries, on_battery).battery.unwrap()
    }

    #[test]
    fn two_batteries_count_for_what_they_hold() {
        let mut waits = battery(2, 100.0, 4, 10.0);
        waits.rate = 0.0;
        let both = one(vec![waits, battery(2, 50.0, 2, 40.0)], Some(true));
        assert_eq!(both, Battery { level: 60, flow: Flow::Drains, minutes: Some(180), is_ups: false });
        // Where one does not say how much that is, all are alike.
        let both = one(vec![battery(2, 100.0, 1, 0.0), battery(2, 50.0, 2, 40.0)], None);
        assert_eq!(both, Battery { level: 75, flow: Flow::Fills, minutes: None, is_ups: false });
        assert_eq!(together(Vec::new(), None).battery, None);
    }

    #[test]
    fn the_time_is_only_said_when_it_is_known() {
        assert_eq!(one(vec![battery(2, 75.0, 1, 40.0)], Some(false)).minutes, Some(60));
        let mut new = battery(2, 75.0, 2, 40.0);
        for rate in [0.0, 0.001] {
            new.rate = rate;
            assert_eq!(one(vec![Entry { thing: new.thing.clone(), ..new }], Some(true)).minutes, None);
            new = battery(2, 75.0, 2, 40.0);
        }
        // With the cable in it, it does not drain, whatever it says.
        let rests = one(vec![battery(2, 80.0, 2, 40.0)], Some(false));
        assert_eq!((rests.flow, rests.minutes), (Flow::Rests, None));
    }

    #[test]
    fn a_ups_counts_where_there_is_no_other_battery() {
        let kinds = |all: &[plumora_link::Thing]| all.iter().map(|thing| thing.kind).collect::<Vec<_>>();
        let found = together(vec![battery(3, 30.0, 2, 0.0), battery(5, 8.0, 2, 0.0)], None);
        assert!(found.battery.unwrap().is_ups);
        assert_eq!(kinds(&found.things), [Kind::Mouse]);
        let found = together(vec![battery(3, 30.0, 2, 0.0), battery(2, 80.0, 1, 0.0)], None);
        let battery = found.battery.unwrap();
        assert_eq!((battery.level, battery.flow, battery.is_ups), (80, Flow::Fills, false));
        assert_eq!(kinds(&found.things), [Kind::Ups]);
    }

    #[test]
    fn nonsense_does_no_harm() {
        let with = |name: &str, value: Variant<'static>| {
            let mut all = values(&[
                ("Type", Variant::U32(5)),
                ("Percentage", Variant::F64(40.0)),
                ("State", Variant::U32(2)),
                ("Model", Variant::from("Mouse")),
            ]);
            all.insert(name.to_string(), value);
            read(&all).map(|entry| entry.thing)
        };
        let level = |value: f64| with("Percentage", Variant::F64(value)).map(|thing| thing.level);
        assert_eq!([level(-5.0), level(1e300), level(40.4)], [Some(0), Some(100), Some(40)]);
        assert_eq!([level(f64::NAN), level(f64::INFINITY)], [None, None]);
        assert_eq!(with("Percentage", Variant::from("full")), None);
        assert_eq!([with("Type", Variant::from("mouse")), with("Type", Variant::U32(1))], [None, None]);
        assert_eq!(with("Type", Variant::U32(u32::MAX)).unwrap().kind, Kind::Other);
        assert_eq!(with("IsPresent", Variant::Bool(false)), None);
        assert_eq!(with("Model", Variant::U32(7)).unwrap().name, "");
        assert_eq!(with("Model", Variant::from("a\nb ".repeat(99))).unwrap().name.chars().count(), 40);
        assert_eq!(read(&Values::new()), None);
    }

    #[test]
    fn a_mouse_that_sleeps_is_not_empty() {
        let all = [("Type", Variant::U32(5)), ("Percentage", Variant::F64(0.0)), ("State", Variant::U32(0))];
        assert_eq!(read(&values(&all)), None);
    }
}
