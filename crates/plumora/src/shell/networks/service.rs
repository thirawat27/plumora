//! Talks to NetworkManager on the bus of the system. One thread hears what changes, so that nobody has to
//! ask again and again; what the person wants is done by others, which may wait.
//!
//! The password of a Wi-Fi network goes into its saved connection, which NetworkManager keeps in a file that
//! only the administrator reads. This works also where no other program asks for passwords. For what is never
//! saved, such as the password of many a VPN, NetworkManager asks the programs that have registered for that,
//! and this one is one of them.

use super::super::media::clean;
use super::world::{Interfaces, Known, Link, MANAGER, Values, World, text};
use super::*;
use crate::dbus::{Builder, Connection, MessageIterator, refusal};
use crate::worker::Teller;
use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use zbus::export::serde::Serialize;
use zbus::message::{Flags, Message, Type};
use zbus::{DynamicType, OwnedObjectPath, Variant};

const BUS: &str = "org.freedesktop.DBus";
const ROOT: &str = "/org/freedesktop";
pub(super) const PLACE: &str = "/org/freedesktop/NetworkManager";
const SAVED: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const AGENT: &str = "org.freedesktop.NetworkManager.SecretAgent";
const AGENTS: &str = "org.freedesktop.NetworkManager.AgentManager";
const NO_SECRETS: &str = "org.freedesktop.NetworkManager.SecretAgent.NoSecrets";
const CANCELED: &str = "org.freedesktop.NetworkManager.SecretAgent.UserCanceled";

/// How long NetworkManager may take to do something. It can ask for the password of the administrator
/// meanwhile.
const PATIENCE: Duration = Duration::from_secs(40);
/// So many messages can wait to be heard.
const QUEUE: NonZeroUsize = NonZeroUsize::new(1024).unwrap();

/// Text that nobody needs any more after its use, so that it does not stay in the memory.
#[derive(Clone, Default)]
pub(super) struct Secret(pub String);

impl Secret {
    /// With room from the start: a text that grows would leave copies behind.
    pub fn new() -> Self {
        Self(String::with_capacity(512))
    }

    pub fn wipe(&mut self) {
        // SAFETY: zeros are text too.
        for byte in unsafe { self.0.as_bytes_mut() } {
            // SAFETY: it is a byte of ours. The compiler would leave out a usual write that nobody reads.
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
        self.0.clear();
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// Why something was not done.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Failure {
    WrongPassword,
    /// The password may be wrong, but it may also be too far away.
    Refused,
    NoAddress,
    TooFar,
    NotAllowed,
    Silent,
    /// Its question cannot be shown here.
    OwnDialog,
    /// So short a password is none.
    Short,
    Other,
}

impl Failure {
    fn of(error: &zbus::Error) -> Self {
        let name = match (refusal(error), error) {
            (Some((name, _)), _) => name,
            (_, zbus::Error::InputOutput(_)) => return Self::Silent,
            _ => return Self::Other,
        };
        match name.rsplit('.').next().unwrap_or_default() {
            "PermissionDenied" | "AccessDenied" | "NotAuthorized" | "AuthFailed" => Self::NotAllowed,
            "ServiceUnknown" | "NameHasNoOwner" | "NoReply" | "Timeout" | "TimedOut" | "Disconnected" => {
                Self::Silent
            }
            _ => Self::Other,
        }
    }

    /// From the number of the reason that a device or an active connection gives.
    pub fn read(reason: u32, of_device: bool) -> Self {
        match (of_device, reason) {
            (true, 7) | (false, 9 | 10) => Self::WrongPassword,
            (true, 8 | 10 | 11) => Self::Refused,
            (true, 5 | 6 | 15 | 16 | 17) => Self::NoAddress,
            (true, 53) => Self::TooFar,
            _ => Self::Other,
        }
    }
}

/// How well NetworkManager is known.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Phase {
    /// It is not there.
    #[default]
    Missing,
    /// It was asked at this time, and has not said anything yet.
    Asked(Instant),
    Ready,
    /// What it says makes no sense.
    Strange,
}

/// A question of NetworkManager for passwords.
pub(super) struct Question {
    call: Message,
    /// The connection for which it is, its name, and a text of whoever wants to know.
    pub connection: String,
    pub name: String,
    pub text: String,
    part: String,
    pub fields: Vec<String>,
}

#[derive(Default)]
pub(super) struct Inside {
    pub world: World,
    pub phase: Phase,
    pub link: Link,
    /// Changes with everything that a list shows.
    pub turn: u64,
    pub question: Option<Arc<Question>>,
    /// The connection whose question cannot be shown here.
    pub refused: Option<String>,
}

#[derive(Default)]
pub(super) struct Service {
    inside: Mutex<Inside>,
    /// Whether somebody looks at the lists. Whoever hears of a change has to say it again.
    wanted: AtomicBool,
    bus: Mutex<Option<Connection>>,
}

fn open<T>(place: &Mutex<T>) -> MutexGuard<'_, T> {
    place.lock().unwrap_or_else(|error| error.into_inner())
}

/// Begins to listen.
pub(super) fn start(teller: Teller) -> Arc<Service> {
    let service = Arc::new(Service::default());
    open(&service.inside).phase = Phase::Asked(Instant::now());
    let listener = service.clone();
    std::thread::spawn(move || {
        if let Err(error) = listen(&listener, &teller) {
            eprintln!("the networks are not followed: {error}");
        }
        let turn = open(&listener.inside).turn + 1;
        *open(&listener.inside) = Inside { turn, ..Inside::default() };
        *open(&listener.bus) = None;
        teller.tell(Shell::follow_networks);
    });
    service
}

/// What NetworkManager was asked by the thread that listens.
enum Asked {
    Owner,
    Everything,
    /// About the saved connection with this path.
    Saved(String),
    Agent,
}

struct Listener<'a> {
    service: &'a Service,
    teller: &'a Teller,
    bus: Connection,
    /// The name that only NetworkManager has on the bus.
    owner: Option<String>,
    asked: HashMap<NonZeroU32, Asked>,
}

/// Until the bus has ended.
fn listen(service: &Service, teller: &Teller) -> zbus::Result<()> {
    let bus = Builder::system().max_queued(QUEUE).method_timeout(PATIENCE).build()?;
    let messages = MessageIterator::from(&bus);
    let properties = |part: &str| {
        format!("type='signal',sender='{MANAGER}',interface='{BUS}.Properties',arg0='{MANAGER}{part}'")
    };
    let member = |interface: &str, member: &str| {
        format!("type='signal',sender='{MANAGER}',interface='{interface}',member='{member}'")
    };
    let rules = [
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{MANAGER}'"),
        format!("type='signal',sender='{MANAGER}',interface='{BUS}.ObjectManager'"),
        properties(""),
        properties(".Device"),
        properties(".Device.Wireless"),
        properties(".AccessPoint"),
        properties(".Connection.Active"),
        member(DEVICE, "StateChanged"),
        member(ACTIVE, "StateChanged"),
        member(SAVED, "Updated"),
    ];
    for rule in rules {
        bus.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), "AddMatch", &rule)?;
    }
    *open(&service.bus) = Some(bus.clone());
    let mut listener = Listener { service, teller, bus, owner: None, asked: HashMap::new() };
    listener.ask([BUS, "/org/freedesktop/DBus", BUS, "GetNameOwner"], &MANAGER, Asked::Owner);
    for message in messages {
        listener.hear(&message?);
    }
    Ok(())
}

impl Listener<'_> {
    /// Asks something. The answer comes like everything else that is heard.
    fn ask(&mut self, place: [&str; 4], body: &(impl Serialize + DynamicType), what: Asked) {
        let [service, path, interface, method] = place;
        let send = || {
            let call = Message::method_call(path, method).destination(service).interface(interface);
            // Whoever has no NetworkManager running wants it so.
            let call = call.with_flags(Flags::NO_AUTO_START).build(body)?;
            self.bus.send(&call)?;
            Ok::<_, zbus::Error>(call.primary_header().serial_num())
        };
        match send() {
            Ok(number) => _ = self.asked.insert(number, what),
            Err(error) => eprintln!("{method} was not asked: {error}"),
        }
    }

    fn hear(&mut self, message: &Message) {
        let header = message.header();
        let sender = header.sender().map(|name| name.as_str());
        match message.message_type() {
            Type::MethodReturn | Type::Error => {
                let asked = header.reply_serial().and_then(|number| self.asked.remove(&number));
                if let Some(asked) = asked {
                    self.answered(asked, message);
                }
            }
            Type::Signal => {
                let (Some(interface), Some(member)) = (header.interface(), header.member()) else { return };
                let path = header.path().map(|path| path.as_str()).unwrap_or_default();
                if sender == Some(BUS) && member.as_str() == "NameOwnerChanged" {
                    if let Ok((name, _, new)) = message.body().deserialize::<(String, String, String)>()
                        && name == MANAGER
                    {
                        self.meet(Some(new).filter(|new| !new.is_empty()));
                    }
                } else if sender.is_some() && sender == self.owner.as_deref() {
                    self.changed(path, interface.as_str(), member.as_str(), message);
                }
            }
            Type::MethodCall if header.interface().is_some_and(|name| name.as_str() == AGENT) => {
                // Only NetworkManager gets passwords.
                if sender.is_some() && sender == self.owner.as_deref() {
                    self.questioned(message);
                } else {
                    let error = "org.freedesktop.DBus.Error.AccessDenied";
                    _ = self.bus.reply_error(&header, error, &"only NetworkManager may ask");
                }
            }
            Type::MethodCall => {
                let error = "org.freedesktop.DBus.Error.UnknownMethod";
                _ = self.bus.reply_error(&header, error, &"nobody does this here");
            }
        }
    }

    /// NetworkManager has come, or gone.
    fn meet(&mut self, owner: Option<String>) {
        self.asked.clear();
        self.owner = owner;
        let phase = if self.owner.is_some() { Phase::Asked(Instant::now()) } else { Phase::Missing };
        let mut inside = open(&self.service.inside);
        *inside = Inside { turn: inside.turn + 1, phase, ..Inside::default() };
        drop(inside);
        if self.owner.is_some() {
            let objects = "org.freedesktop.DBus.ObjectManager";
            self.ask([MANAGER, ROOT, objects, "GetManagedObjects"], &(), Asked::Everything);
            let place = "/org/freedesktop/NetworkManager/AgentManager";
            // It can take the texts that a VPN has for its question.
            let about = ("io.github.thirawat27.plumora", 1_u32);
            self.ask([MANAGER, place, AGENTS, "RegisterWithCapabilities"], &about, Asked::Agent);
        }
        self.teller.tell(Shell::follow_networks);
    }

    fn answered(&mut self, asked: Asked, message: &Message) {
        let is_error = message.message_type() == Type::Error;
        match asked {
            Asked::Owner => self.meet(message.body().deserialize::<String>().ok().filter(|_| !is_error)),
            Asked::Everything => {
                let body = message.body();
                let objects = body.deserialize::<HashMap<OwnedObjectPath, Interfaces>>();
                let phase = match objects {
                    Ok(objects) if !is_error => {
                        for (path, interfaces) in &objects {
                            self.came(path.as_str(), interfaces);
                        }
                        Phase::Ready
                    }
                    _ => Phase::Strange,
                };
                open(&self.service.inside).phase = phase;
                self.tell(true, true);
            }
            Asked::Saved(path) => {
                if let Ok(settings) = message.body().deserialize::<Interfaces>()
                    && !is_error
                {
                    let is_new = open(&self.service.inside).world.learn(&path, Known::read(&settings));
                    self.tell(is_new, false);
                }
            }
            Asked::Agent if is_error => {
                let error = zbus::Error::from(message.clone());
                eprintln!("passwords that are not saved cannot be asked for: {error}");
            }
            Asked::Agent => {}
        }
    }

    /// An object is there now. Whether that is of interest here.
    fn came(&mut self, path: &str, interfaces: &Interfaces) -> bool {
        if interfaces.contains_key(SAVED) {
            self.ask([MANAGER, path, SAVED, "GetSettings"], &(), Asked::Saved(path.to_string()));
        }
        let world = &mut open(&self.service.inside).world;
        interfaces.iter().fold(false, |is_new, (name, values)| world.apply(path, name, values) | is_new)
    }

    fn changed(&mut self, path: &str, interface: &str, member: &str, message: &Message) {
        let body = message.body();
        let world = || open(&self.service.inside);
        let is_new = match (interface, member) {
            ("org.freedesktop.DBus.Properties", "PropertiesChanged") => {
                let Ok((name, values, _)) = body.deserialize::<(String, Values, Vec<String>)>() else {
                    return;
                };
                world().world.apply(path, &name, &values)
            }
            ("org.freedesktop.DBus.ObjectManager", "InterfacesAdded") => {
                let Ok((path, interfaces)) = body.deserialize::<(OwnedObjectPath, Interfaces)>() else {
                    return;
                };
                self.came(path.as_str(), &interfaces)
            }
            ("org.freedesktop.DBus.ObjectManager", "InterfacesRemoved") => {
                let Ok((path, _)) = body.deserialize::<(OwnedObjectPath, Vec<String>)>() else { return };
                world().world.remove(path.as_str())
            }
            (SAVED, "Updated") => {
                self.ask([MANAGER, path, SAVED, "GetSettings"], &(), Asked::Saved(path.to_string()));
                false
            }
            // The state itself comes with the values. Only here is the reason, before the next state hides it.
            (DEVICE, "StateChanged") => {
                const FAILED: u32 = 120;
                let Ok((new, _, reason)) = body.deserialize::<(u32, u32, u32)>() else { return };
                if new == FAILED {
                    world().world.fail(path, reason);
                }
                new == FAILED
            }
            (ACTIVE, "StateChanged") => {
                const ENDED: u32 = 4;
                let Ok((new, reason)) = body.deserialize::<(u32, u32)>() else { return };
                if new == ENDED {
                    world().world.fail(path, reason);
                }
                new == ENDED
            }
            _ => false,
        };
        self.tell(is_new, false);
    }

    /// Tells the shell, if it shows what has changed.
    fn tell(&self, is_new: bool, always: bool) {
        if !is_new {
            return;
        }
        let mut inside = open(&self.service.inside);
        inside.turn += 1;
        let link = inside.world.link();
        let is_seen = link != inside.link;
        inside.link = link;
        drop(inside);
        if self.service.wanted.swap(false, Ordering::AcqRel) | is_seen | always {
            self.teller.tell(Shell::follow_networks);
        }
    }

    /// NetworkManager wants something from the one who knows the passwords.
    fn questioned(&mut self, message: &Message) {
        let header = message.header();
        match header.member().map(|name| name.as_str()).unwrap_or_default() {
            "GetSecrets" => match question(message) {
                Ok(question) => {
                    let mut inside = open(&self.service.inside);
                    if inside.question.is_some() {
                        drop(inside);
                        _ = self.bus.reply_error(&header, NO_SECRETS, &"another question is open");
                        return;
                    }
                    inside.question = Some(Arc::new(question));
                    drop(inside);
                    self.teller.tell(Shell::be_asked_for_network);
                }
                Err(refused) => {
                    if refused.is_some() {
                        open(&self.service.inside).refused = refused;
                    }
                    _ = self.bus.reply_error(&header, NO_SECRETS, &"nothing is known here");
                }
            },
            "CancelGetSecrets" => {
                open(&self.service.inside).question = None;
                _ = self.bus.reply(&header, &());
                self.teller.tell(Shell::follow_networks);
            }
            // Nothing is kept here, so that there is nothing to save or to delete.
            "SaveSecrets" | "DeleteSecrets" => _ = self.bus.reply(&header, &()),
            _ => {
                let error = "org.freedesktop.DBus.Error.UnknownMethod";
                _ = self.bus.reply_error(&header, error, &"nobody does this here");
            }
        }
    }
}

/// What NetworkManager wants to know. An error is a question that is not asked here, with the connection if
/// the person has to hear of that.
fn question(message: &Message) -> Result<Question, Option<String>> {
    /// The person may be asked.
    const MAY_ASK: u32 = 1;
    let body = message.body();
    let asked = body.deserialize::<(Interfaces, OwnedObjectPath, String, Vec<String>, u32)>();
    let Ok((settings, connection, part, hints, flags)) = asked else { return Err(None) };
    // The passwords of Wi-Fi networks are saved with them, and a wrong one is asked for in the list.
    if flags & MAY_ASK == 0 || part == "802-11-wireless-security" {
        return Err(None);
    }
    let known = Known::read(&settings);
    let connection = connection.as_str().to_string();
    let fields = fields(&settings, &known.service, &part, &hints);
    if fields.is_empty() {
        return Err(Some(connection));
    }
    let hint = hints.iter().find_map(|hint| hint.strip_prefix("x-vpn-message:"));
    let text = hint.map(clean).unwrap_or_default();
    Ok(Question { call: message.clone(), connection, name: known.name, text, part, fields })
}

/// The names of the passwords that a connection needs. None are those that only its own dialog knows.
fn fields(settings: &Interfaces, service: &str, part: &str, hints: &[String]) -> Vec<String> {
    const MOST: usize = 4;
    let is_plain = |name: &str| {
        !name.is_empty()
            && name.len() < 64
            && name.chars().all(|sign| sign.is_ascii_alphanumeric() || "-_ ".contains(sign))
    };
    // It wants a cookie from a web page.
    if service.ends_with(".openconnect") {
        return Vec::new();
    }
    let hinted: Vec<String> = hints.iter().filter(|hint| !hint.starts_with("x-")).cloned().collect();
    if !hinted.is_empty() {
        // Such as the shared key of one of the others in a WireGuard network, which has no plain name.
        let all_plain = hinted.len() <= MOST && hinted.iter().all(|name| is_plain(name));
        return if all_plain { hinted } else { Vec::new() };
    }
    let usual = match part {
        "wireguard" => "private-key",
        "gsm" => "pin",
        _ => "password",
    };
    let data = settings.get("vpn").and_then(|vpn| vpn.get("data"));
    let Some(Variant::Dict(data)) = data.map(|value| &**value) else { return vec![usual.to_string()] };
    // The one who made the connection has said of each password that it is asked for: 1 or 2.
    let asked = data.iter().filter_map(|(key, value)| {
        let (key, value) = (text(key)?, text(value)?);
        let name = key.strip_suffix("-flags").filter(|name| is_plain(name))?;
        matches!(value.as_str(), "1" | "2" | "3").then(|| name.to_string())
    });
    let mut asked: Vec<String> = asked.take(MOST).collect();
    asked.sort();
    if asked.is_empty() { vec![usual.to_string()] } else { asked }
}

/// What the person wants to be connected with.
pub(super) enum Wanted {
    /// A Wi-Fi network that is new here.
    New { ssid: Vec<u8>, way: Way, is_hidden: bool },
    /// A saved connection, and its new password.
    Saved { connection: String, secret: Option<Secret> },
    /// Whatever fits the device best.
    Any,
    /// Others go online through this computer.
    Hotspot { name: String },
}

/// How a new network protects what is sent.
pub(super) enum Way {
    Nothing,
    /// Without a password, but nobody can read it.
    Veiled,
    Password {
        secret: Secret,
        is_newest: bool,
    },
}

/// What has begun: the active connection, and the saved one that was made for it.
#[derive(Default)]
pub(super) struct Begun {
    pub active: String,
    pub made: Option<String>,
}

type Part<'a> = HashMap<&'a str, Variant<'a>>;

impl Service {
    pub fn look(&self) -> MutexGuard<'_, Inside> {
        open(&self.inside)
    }

    /// Somebody looks at the lists, and wants to hear of the next change.
    pub fn want(&self) {
        self.wanted.store(true, Ordering::Release);
    }

    fn call(
        &self,
        path: &str,
        interface: &str,
        method: &str,
        body: &(impl Serialize + DynamicType),
    ) -> Result<Message, Failure> {
        let bus = open(&self.bus).clone().ok_or(Failure::Silent)?;
        bus.call_method(Some(MANAGER), path, Some(interface), method, body).map_err(|error| {
            // Its words can have the name of a network in them, but never a password.
            if let Some((name, _)) = refusal(&error) {
                eprintln!("{method}: {name}");
            } else {
                eprintln!("{method}: no answer");
            }
            Failure::of(&error)
        })
    }

    fn set(&self, path: &str, interface: &str, name: &str, value: bool) -> Result<(), Failure> {
        let body = (interface, name, Variant::from(value));
        self.call(path, "org.freedesktop.DBus.Properties", "Set", &body).map(drop)
    }

    pub fn set_wifi(&self, on: bool) -> Result<(), Failure> {
        self.set(PLACE, MANAGER, "WirelessEnabled", on)
    }

    /// Lets a device search. It refuses if it has just done that.
    pub fn search(&self, device: &str) {
        let Some(bus) = open(&self.bus).clone() else { return };
        let (radio, body) =
            ("org.freedesktop.NetworkManager.Device.Wireless", (HashMap::<&str, Variant>::new(),));
        _ = bus.call_method(Some(MANAGER), device, Some(radio), "RequestScan", &body);
    }

    /// Whether new connections are for everybody at this computer. Who may not do that can still have some
    /// of their own.
    fn is_for_all(&self) -> bool {
        let answer = self.call(PLACE, MANAGER, "GetPermissions", &());
        let rights =
            answer.ok().and_then(|answer| answer.body().deserialize::<HashMap<String, String>>().ok());
        let right = |name: &str| {
            let name = format!("org.freedesktop.NetworkManager.settings.modify.{name}");
            rights.as_ref()?.get(&name).map(String::as_str)
        };
        !matches!((right("system"), right("own")), (Some("auth" | "no"), Some("yes")))
    }

    /// Makes a saved connection and uses it at once.
    fn add(&self, mut parts: HashMap<&str, Part>, device: &str, point: &str) -> Result<Begun, Failure> {
        let name = std::env::var("USER").unwrap_or_default();
        if !name.is_empty()
            && !self.is_for_all()
            && let Some(connection) = parts.get_mut("connection")
        {
            connection.insert("permissions", Variant::from(vec![format!("user:{name}:")]));
        }
        let body = (parts, path(device)?, path(point)?);
        let answer = self.call(PLACE, MANAGER, "AddAndActivateConnection", &body)?;
        let (made, active) =
            answer.body().deserialize::<(OwnedObjectPath, OwnedObjectPath)>().map_err(|_| Failure::Silent)?;
        Ok(Begun { active: active.as_str().to_string(), made: Some(made.as_str().to_string()) })
    }

    fn activate(&self, connection: &str, device: &str) -> Result<Begun, Failure> {
        let body = (path(connection)?, path(device)?, path("/")?);
        let answer = self.call(PLACE, MANAGER, "ActivateConnection", &body)?;
        let active = answer.body().deserialize::<OwnedObjectPath>().map_err(|_| Failure::Silent)?;
        Ok(Begun { active: active.as_str().to_string(), made: None })
    }

    /// Begins a connection. That it works is heard later.
    pub fn connect(&self, wanted: Wanted, device: &str, point: &str) -> Result<Begun, Failure> {
        match wanted {
            Wanted::New { ssid, way, is_hidden } => {
                self.add(new_network(&ssid, &way, is_hidden), device, if is_hidden { "/" } else { point })
            }
            Wanted::Saved { connection, secret } => {
                if let Some(secret) = secret {
                    self.change_password(&connection, &secret)?;
                }
                self.activate(&connection, device)
            }
            Wanted::Any => self.activate("/", device),
            Wanted::Hotspot { name } => {
                let secret = new_password().ok_or(Failure::Other)?;
                self.add(new_hotspot(&name, &secret), device, "/")
            }
        }
    }

    /// Everything else about the connection stays as it is.
    fn change_password(&self, connection: &str, secret: &Secret) -> Result<(), Failure> {
        const PART: &str = "802-11-wireless-security";
        let answer = self.call(connection, SAVED, "GetSettings", &())?;
        let settings = answer.body().deserialize::<Interfaces>().map_err(|_| Failure::Silent)?;
        let (new, kept) = (Variant::from(secret.0.as_str()), Variant::from(0_u32));
        let mut parts: HashMap<&str, HashMap<&str, &Variant>> = settings
            .iter()
            .map(|(name, values)| {
                (name.as_str(), values.iter().map(|(key, value)| (key.as_str(), &**value)).collect())
            })
            .collect();
        let part = parts.entry(PART).or_default();
        part.insert("psk", &new);
        // Another desktop may have kept it for itself.
        part.insert("psk-flags", &kept);
        self.call(connection, SAVED, "Update", &(parts,)).map(drop)
    }

    pub fn disconnect(&self, active: &str) -> Result<(), Failure> {
        self.call(PLACE, MANAGER, "DeactivateConnection", &(path(active)?,)).map(drop)
    }

    pub fn forget(&self, connections: &[String]) -> Result<(), Failure> {
        connections.iter().try_for_each(|path| self.call(path, SAVED, "Delete", &()).map(drop))
    }

    /// Ends what has begun, as if nobody had wanted it.
    pub fn undo(&self, begun: &Begun) {
        _ = self.disconnect(&begun.active);
        if let Some(made) = &begun.made {
            _ = self.forget(std::slice::from_ref(made));
        }
    }

    /// The password of a hotspot, for those who come.
    pub fn password_of(&self, connection: &str) -> Result<Secret, Failure> {
        const PART: &str = "802-11-wireless-security";
        let answer = self.call(connection, SAVED, "GetSecrets", &(PART,))?;
        let settings = answer.body().deserialize::<Interfaces>().map_err(|_| Failure::Silent)?;
        let value = settings.get(PART).and_then(|part| part.get("psk")).and_then(|value| text(value));
        value.map(Secret).ok_or(Failure::Other)
    }

    /// Answers a question of NetworkManager, or says that the person does not want to.
    pub fn answer(&self, question: &Question, secrets: Option<Vec<Secret>>) {
        let Some(bus) = open(&self.bus).clone() else { return };
        let header = question.call.header();
        let done = match secrets {
            None => bus.reply_error(&header, CANCELED, &"the person does not want to"),
            Some(secrets) => {
                let words = question.fields.iter().map(String::as_str);
                let words = words.zip(secrets.iter().map(|secret| secret.0.as_str()));
                let part: Part = if question.part == "vpn" {
                    HashMap::from([("secrets", Variant::from(words.collect::<HashMap<_, _>>()))])
                } else {
                    words.map(|(name, secret)| (name, Variant::from(secret))).collect()
                };
                bus.reply(&header, &(HashMap::from([(question.part.as_str(), part)]),))
            }
        };
        if done.is_err() {
            eprintln!("NetworkManager did not hear the answer");
        }
    }
}

fn path(text: &str) -> Result<OwnedObjectPath, Failure> {
    OwnedObjectPath::try_from(text).map_err(|_| Failure::Other)
}

/// What NetworkManager has to know about a new network. It finds out the rest.
fn new_network<'a>(ssid: &'a [u8], way: &'a Way, is_hidden: bool) -> HashMap<&'a str, Part<'a>> {
    let mut wifi = HashMap::from([("ssid", Variant::from(ssid)), ("mode", "infrastructure".into())]);
    if is_hidden {
        wifi.insert("hidden", true.into());
    }
    let connection = HashMap::from([
        ("id", Variant::from(super::world::readable(ssid))),
        ("type", "802-11-wireless".into()),
    ]);
    let mut parts = HashMap::from([("connection", connection), ("802-11-wireless", wifi)]);
    let guard = match way {
        Way::Nothing => return parts,
        Way::Veiled => HashMap::from([("key-mgmt", Variant::from("owe"))]),
        // The first one takes WPA3 too, where the network has both.
        Way::Password { secret, is_newest } => HashMap::from([
            ("key-mgmt", Variant::from(if *is_newest { "sae" } else { "wpa-psk" })),
            ("psk", secret.0.as_str().into()),
        ]),
    };
    parts.insert("802-11-wireless-security", guard);
    parts
}

fn new_hotspot<'a>(name: &'a str, secret: &'a Secret) -> HashMap<&'a str, Part<'a>> {
    HashMap::from([
        (
            "connection",
            HashMap::from([
                ("id", Variant::from("Hotspot")),
                ("type", "802-11-wireless".into()),
                // It is there when somebody wants it, and not after every start.
                ("autoconnect", false.into()),
            ]),
        ),
        ("802-11-wireless", HashMap::from([("ssid", Variant::from(name.as_bytes())), ("mode", "ap".into())])),
        (
            "802-11-wireless-security",
            HashMap::from([("key-mgmt", Variant::from("wpa-psk")), ("psk", secret.0.as_str().into())]),
        ),
        ("ipv4", HashMap::from([("method", Variant::from("shared"))])),
        ("ipv6", HashMap::from([("method", Variant::from("ignore"))])),
    ])
}

/// Ten signs that nobody takes for others.
fn new_password() -> Option<Secret> {
    use std::io::Read;
    const SIGNS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz234567892";
    let mut bytes = [0; 10];
    std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut bytes).ok()?;
    Some(Secret(bytes.iter().map(|byte| char::from(SIGNS[usize::from(byte % 32)])).collect()))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::world::tests::values;
    use super::*;

    fn text(text: &str) -> Variant<'static> {
        text.to_string().into()
    }

    fn settings(service: &str, data: &[(&str, &str)]) -> Interfaces {
        let data: HashMap<String, String> =
            data.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
        let vpn = values([("service-type", text(service)), ("data", data.into())]);
        HashMap::from([("vpn".to_string(), vpn)])
    }

    #[test]
    fn a_vpn_is_asked_for_what_it_does_not_save() {
        let of = |data: &[(&str, &str)], hints: &[&str]| {
            let hints: Vec<String> = hints.iter().map(|hint| hint.to_string()).collect();
            fields(&settings("org.freedesktop.NetworkManager.openvpn", data), "x.openvpn", "vpn", &hints)
        };
        assert_eq!(of(&[], &[]), ["password"]);
        assert_eq!(of(&[("password-flags", "0"), ("cert-pass-flags", "2")], &[]), ["cert-pass"]);
        assert_eq!(of(&[("password-flags", "1"), ("cert-pass-flags", "4")], &[]), ["password"]);
        assert_eq!(of(&[("password-flags", "1")], &["x-vpn-message:Hello", "otp"]), ["otp"]);
        // What has no name that people can read is asked for by its own program.
        assert!(of(&[], &["peers.abc=.preshared-key"]).is_empty());
        assert!(of(&[], &["a", "b", "c", "d", "e"]).is_empty());
        let web = settings("org.freedesktop.NetworkManager.openconnect", &[]);
        assert!(fields(&web, "org.freedesktop.NetworkManager.openconnect", "vpn", &[]).is_empty());
        assert_eq!(fields(&HashMap::new(), "", "wireguard", &[]), ["private-key"]);
        assert_eq!(fields(&HashMap::new(), "", "gsm", &[]), ["pin"]);
    }

    fn call(part: &str, flags: u32) -> Message {
        let all = settings("org.freedesktop.NetworkManager.openvpn", &[]);
        let hints = vec!["x-vpn-message:Hello\u{202e} there\n".to_string()];
        let body = (all, path("/known/1").unwrap(), part, hints, flags);
        Message::method_call("/", "GetSecrets").build(&body).unwrap()
    }

    /// The question of a VPN for its password.
    pub fn asked() -> Question {
        question(&call("vpn", 1)).ok().unwrap()
    }

    #[test]
    fn a_question_has_to_make_sense() {
        let asked = asked();
        assert_eq!((asked.text.as_str(), asked.connection.as_str()), ("Hello there", "/known/1"));
        assert!(matches!(question(&call("vpn", 0)), Err(None)));
        assert!(matches!(question(&call("802-11-wireless-security", 5)), Err(None)));
        let wrong = Message::method_call("/", "GetSecrets").build(&"x").unwrap();
        assert!(matches!(question(&wrong), Err(None)));
    }

    #[test]
    fn a_failure_says_what_can_be_done() {
        assert_eq!(Failure::read(7, true), Failure::WrongPassword);
        assert_eq!(Failure::read(9, false), Failure::WrongPassword);
        assert_eq!(Failure::read(17, true), Failure::NoAddress);
        assert_eq!(Failure::read(53, true), Failure::TooFar);
        assert_eq!(Failure::read(u32::MAX, true), Failure::Other);
        let call = Message::method_call("/", "X").build(&()).unwrap();
        let of = |name: &'static str| {
            Failure::of(&Message::error(&call.header(), name).build(&()).unwrap().into())
        };
        assert_eq!(of("org.freedesktop.NetworkManager.PermissionDenied"), Failure::NotAllowed);
        assert_eq!(of("org.freedesktop.DBus.Error.ServiceUnknown"), Failure::Silent);
        assert_eq!(of("org.freedesktop.NetworkManager.UnknownDevice"), Failure::Other);
        let late = std::io::Error::from(std::io::ErrorKind::TimedOut);
        assert_eq!(Failure::of(&late.into()), Failure::Silent);
    }

    #[test]
    fn nothing_stays_of_a_password() {
        let mut secret = Secret::new();
        secret.0.push_str("correct horse");
        let (place, length) = (secret.0.as_ptr(), secret.0.len());
        secret.wipe();
        assert!(secret.0.is_empty() && secret.0.capacity() > 0);
        // SAFETY: the text still has this memory, and all of it was written.
        let left = unsafe { std::slice::from_raw_parts(place, length) };
        assert_eq!(left, [0; 13]);
    }

    #[test]
    fn a_new_network_is_protected_as_it_wants() {
        let way = |is_newest| Way::Password { secret: Secret("correct horse".into()), is_newest };
        let part = |way: &Way, is_hidden| {
            let parts = new_network(b"Home", way, is_hidden);
            let of = |part: &str, key: &str| parts.get(part)?.get(key).and_then(super::text);
            (of("802-11-wireless-security", "key-mgmt"), parts["802-11-wireless"].contains_key("hidden"))
        };
        assert_eq!(part(&way(false), false), (Some("wpa-psk".into()), false));
        assert_eq!(part(&way(true), true), (Some("sae".into()), true));
        assert_eq!(part(&Way::Veiled, false), (Some("owe".into()), false));
        assert_eq!(part(&Way::Nothing, false), (None, false));
        let (one, other) = (new_password().unwrap(), new_password().unwrap());
        assert!(one.0.len() == 10 && one.0 != other.0);
    }
}
