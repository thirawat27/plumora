//! What the services of the system say on its bus.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy, connection, proxy};
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::zvariant::export::serde::Serialize;
use zbus::zvariant::{DynamicDeserialize, DynamicType, OwnedValue, Value};

/// A service: its name, its place and its interface.
pub type Service<'a> = [&'a str; 3];

/// The properties of something on the bus.
pub type Facts = HashMap<String, OwnedValue>;

const BUS: Service = ["org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus"];

/// One for everybody: a service gives a sensor to a connection, and takes it back when that ends.
pub fn system_bus() -> Option<&'static Connection> {
    static CONNECTION: LazyLock<Option<Connection>> = LazyLock::new(|| {
        let bus = connection::Builder::system().map(|bus| bus.method_timeout(Duration::from_secs(10)));
        bus.and_then(|bus| bus.build()).ok()
    });
    CONNECTION.as_ref()
}

/// The same for questions that wait for a password.
pub fn patient_bus() -> zbus::Result<Connection> {
    connection::Builder::system()?.method_timeout(Duration::from_secs(150)).build()
}

/// Calls a service that is there, and starts none.
pub fn call<B, R>(bus: &Connection, service: Service, method: &str, body: &B) -> zbus::Result<R>
where
    B: Serialize + DynamicType,
    R: for<'d> DynamicDeserialize<'d>,
{
    call_with(bus, service, method, MethodFlags::NoAutoStart, body)
}

pub fn call_with<B, R>(
    bus: &Connection,
    [name, path, interface]: Service,
    method: &str,
    flag: MethodFlags,
    body: &B,
) -> zbus::Result<R>
where
    B: Serialize + DynamicType,
    R: for<'d> DynamicDeserialize<'d>,
{
    let proxy: Proxy = proxy::Builder::new(bus)
        .destination(name)?
        .path(path)?
        .interface(interface)?
        .cache_properties(CacheProperties::No)
        .build()?;
    let answer = proxy.call_with_flags(method, flag.into(), body)?;
    answer.ok_or(zbus::Error::InvalidReply)
}

/// Who has a name now.
pub fn owner(bus: &Connection, name: &str) -> Option<String> {
    call(bus, BUS, "GetNameOwner", &(name,)).ok()
}

/// Tells the bus which signals are wanted here.
pub fn listen_to(bus: &Connection, rule: &str) {
    if let Err(error) = call::<_, ()>(bus, BUS, "AddMatch", &(rule,)) {
        eprintln!("the bus of the system does not tell {rule}: {error}");
    }
}

pub fn facts(bus: &Connection, [name, path, interface]: Service) -> Option<Facts> {
    call(bus, [name, path, "org.freedesktop.DBus.Properties"], "GetAll", &(interface,)).ok()
}

pub fn word(facts: &Facts, name: &str) -> String {
    let word = facts.get(name).and_then(|value| value.downcast_ref::<&str>().ok());
    // Such words come from devices. Nobody has a name of a page.
    word.unwrap_or_default().chars().filter(|c| !c.is_control()).take(120).collect()
}

pub fn is_so(facts: &Facts, name: &str) -> bool {
    facts.get(name).and_then(|value| value.downcast_ref::<bool>().ok()) == Some(true)
}

pub fn number(facts: &Facts, name: &str) -> Option<f64> {
    match &**facts.get(name)? {
        Value::F64(number) => Some(*number).filter(|number| number.is_finite()),
        Value::U64(number) => Some(*number as f64),
        Value::U32(number) => Some(f64::from(*number)),
        Value::I32(number) => Some(f64::from(*number)),
        _ => None,
    }
}
