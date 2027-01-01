//! The passwords, in the keyring of the person: GNOME Keyring, KWallet, KeePassXC, or whoever else keeps secrets there.

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use zbus::message::Message;
use zbus::{Connection, DynamicType, Error, ObjectPath, OwnedObjectPath, Variant, connection};

const SECRETS: &str = "org.freedesktop.secrets";
const PLACE: &str = "/org/freedesktop/secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const PROMPT: &str = "org.freedesktop.Secret.Prompt";
/// The keyring that opens with the login.
const USUAL: &str = "/org/freedesktop/secrets/aliases/default";
/// Somebody has to find out what the window wants, and type a password.
const PATIENCE: Duration = Duration::from_secs(120);
const AGAIN: Duration = Duration::from_millis(500);

#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    /// Nobody keeps secrets here.
    Missing,
    /// The keyring is locked, and nobody has opened it.
    Locked,
    Other(String),
}

type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

pub struct Keys {
    bus: Connection,
    session: OwnedObjectPath,
}

impl Keys {
    /// Without the address of a bus it is that of the session.
    pub fn open(address: Option<&str>) -> Result<Self, Closed> {
        let builder = match address {
            Some(address) => connection::Builder::address(address),
            None => connection::Builder::session(),
        };
        let bus =
            zbus::block_on(builder.method_timeout(Duration::from_secs(10)).build()).map_err(|error| closed(&error))?;
        // The bus is that of the person, where nobody else listens.
        let told = call(&bus, PLACE, SERVICE, "OpenSession", &("plain", Variant::from("")))?.body();
        let (_, session): (zbus::OwnedVariant, OwnedObjectPath) = told.deserialize().map_err(|error| closed(&error))?;
        Ok(Self { bus, session })
    }

    /// Nothing if there is none for this account. Nobody is asked to open the keyring unless `may_ask`.
    pub fn read(&self, account: &str, may_ask: bool) -> Result<Option<String>, Closed> {
        let (open, locked) = self.find(account)?;
        let item = match (open.into_iter().next(), locked.into_iter().next()) {
            (Some(item), _) => item,
            (None, None) => return Ok(None),
            (None, Some(_)) if !may_ask => return Err(Closed::Locked),
            (None, Some(item)) => {
                self.unlock(&item)?;
                item
            }
        };
        let told = call(&self.bus, item.as_str(), ITEM, "GetSecret", &(&self.session,))?.body();
        let (secret,): (Secret,) = told.deserialize().map_err(|error| closed(&error))?;
        Ok(String::from_utf8(secret.2).ok())
    }

    pub fn keep(&self, account: &str, name: &str, password: &str) -> Result<(), Closed> {
        let usual = ObjectPath::try_from(USUAL).expect("it is a path");
        self.unlock(&usual.into())?;
        let about = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Variant::from(format!("Plumora: {name}"))),
            ("org.freedesktop.Secret.Item.Attributes", Variant::from(marks(account))),
        ]);
        let secret = (&self.session, Vec::<u8>::new(), password.as_bytes(), "text/plain");
        let told = call(&self.bus, USUAL, COLLECTION, "CreateItem", &(about, secret, true))?.body();
        let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = told.deserialize().map_err(|error| closed(&error))?;
        self.ask(&prompt, || self.find(account).is_ok_and(|(open, _)| !open.is_empty()))
    }

    pub fn forget(&self, account: &str) -> Result<(), Closed> {
        let (open, locked) = self.find(account)?;
        for item in open.into_iter().chain(locked) {
            call(&self.bus, item.as_str(), ITEM, "Delete", &())?;
        }
        Ok(())
    }

    fn find(&self, account: &str) -> Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>), Closed> {
        let told = call(&self.bus, PLACE, SERVICE, "SearchItems", &(marks(account),))?.body();
        told.deserialize().map_err(|error| closed(&error))
    }

    fn unlock(&self, what: &OwnedObjectPath) -> Result<(), Closed> {
        let is_open = || {
            let told = call(&self.bus, PLACE, SERVICE, "Unlock", &(vec![what],)).ok()?.body();
            let (open, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = told.deserialize().ok()?;
            Some((!open.is_empty(), prompt))
        };
        let (is_done, prompt) = is_open().ok_or(Closed::Missing)?;
        if is_done {
            return Ok(());
        }
        let is_locked = || {
            let about = Some("org.freedesktop.DBus.Properties");
            let interface = if what.as_str().starts_with(USUAL) { COLLECTION } else { ITEM };
            let asked = (interface, "Locked");
            let told = self.bus.call_method(Some(SECRETS), what.as_str(), about, "Get", &asked);
            let told = zbus::block_on(told).ok()?.body();
            let is: zbus::OwnedVariant = told.deserialize().ok()?;
            bool::try_from(&*is).ok()
        };
        self.ask(&prompt, || is_locked() == Some(false))
    }

    /// The keyring opens a window of its own, if it has to ask something.
    fn ask(&self, prompt: &OwnedObjectPath, is_done: impl Fn() -> bool) -> Result<(), Closed> {
        if prompt.as_str() == "/" {
            return Ok(());
        }
        call(&self.bus, prompt.as_str(), PROMPT, "Prompt", &("",))?;
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            if is_done() {
                return Ok(());
            }
            thread::sleep(AGAIN);
        }
        Err(Closed::Locked)
    }
}

fn marks(account: &str) -> HashMap<&'static str, String> {
    HashMap::from([("application", "plumora".to_string()), ("account", account.to_string())])
}

fn call<B>(bus: &Connection, place: &str, interface: &str, what: &str, about: &B) -> Result<Message, Closed>
where
    B: serde::Serialize + DynamicType,
{
    let told = bus.call_method(Some(SECRETS), place, Some(interface), what, about);
    zbus::block_on(told).map_err(|error| closed(&error))
}

fn closed(error: &Error) -> Closed {
    let Some((name, text)) = plumora_bus::refusal(error) else {
        let is_missing = matches!(error, Error::InputOutput(_) | Error::Address(_));
        return if is_missing { Closed::Missing } else { Closed::Other(error.to_string()) };
    };
    match name.rsplit('.').next().unwrap_or_default() {
        "ServiceUnknown" | "NameHasNoOwner" | "UnknownObject" | "NoSuchObject" | "UnknownMethod" => Closed::Missing,
        "IsLocked" => Closed::Locked,
        _ if name.contains(".Error.Spawn") => Closed::Missing,
        _ => Closed::Other(text),
    }
}
