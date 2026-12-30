//! The keyring of the person: the service that keeps passwords (`org.freedesktop.secrets`), such as that of GNOME or
//! KWallet. A password of ours is there and in no file.

use crate::dbus::{Builder, Connection, Proxy};
use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::Duration;
use zbus::{Error, OwnedObjectPath, OwnedVariant, Result, Variant};

const SERVICE: &str = "org.freedesktop.secrets";
const ROOT: &str = "/org/freedesktop/secrets";
const USUAL: &str = "/org/freedesktop/secrets/aliases/default";
/// So long somebody can take to open it.
const PATIENCE: Duration = Duration::from_secs(120);

/// A secret on its way: the session, nothing, the secret and what it is.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);
type Marks<'a> = HashMap<&'a str, &'a str>;

fn marks<'a>(address: &'a str, name: &'a str) -> Marks<'a> {
    HashMap::from([("application", "plumora"), ("server", address), ("user", name)])
}

fn open() -> Result<(Connection, OwnedObjectPath)> {
    let bus = Builder::session().method_timeout(Duration::from_secs(20)).build()?;
    // Whoever can listen on the bus of the person can ask the keyring too.
    let service = Proxy::new(&bus, SERVICE, ROOT, "org.freedesktop.Secret.Service")?;
    let (_, session): (OwnedVariant, OwnedObjectPath) =
        service.call("OpenSession", &("plain", Variant::from("")))?;
    Ok((bus, session))
}

/// Opens what is locked. The person is only asked if `may_ask`, and not in the middle of something else.
fn unlock(bus: &Connection, path: &str, may_ask: bool) -> Result<()> {
    let service = Proxy::new(bus, SERVICE, ROOT, "org.freedesktop.Secret.Service")?;
    let what = zbus::ObjectPath::try_from(path)?;
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = service.call("Unlock", &(vec![what],))?;
    // Those of a collection and of an item have the same name, and only one of the two is there.
    answer(bus, prompt.as_str(), may_ask, || {
        let is_locked = |kind: &str| Proxy::new(bus, SERVICE, path, kind)?.get_property::<bool>("Locked");
        let item = is_locked("org.freedesktop.Secret.Item");
        item.or_else(|_| is_locked("org.freedesktop.Secret.Collection")).map(|is_locked| !is_locked)
    })
}

/// Shows a question of the keyring and waits until `is_done`. `/` is no question.
fn answer(bus: &Connection, prompt: &str, may_ask: bool, is_done: impl Fn() -> Result<bool>) -> Result<()> {
    if prompt == "/" {
        return Ok(());
    }
    let question = Proxy::new(bus, SERVICE, prompt, "org.freedesktop.Secret.Prompt")?;
    if !may_ask {
        _ = question.call::<()>("Dismiss", &());
        return Err(Error::Failure("the keyring is locked".into()));
    }
    // It says itself when it was answered. Before that nothing counts: a password can be there that is to be replaced.
    let mut ends = question.signals("Completed")?;
    let (tell, hear) = channel();
    std::thread::spawn(move || {
        let is_dismissed = |end: zbus::Message| Ok(end.body().deserialize::<(bool, OwnedVariant)>()?.0);
        _ = tell.send(ends.next().map(is_dismissed));
    });
    question.call::<()>("Prompt", &("",))?;
    match hear.recv_timeout(PATIENCE) {
        Ok(Some(Ok(true))) => Err(Error::Failure("the person has not opened the keyring".into())),
        Ok(Some(Ok(false))) if is_done()? => Ok(()),
        Ok(Some(Err(error))) => Err(error),
        _ => {
            // Then it says that it is over, and nobody waits for that any longer.
            _ = question.call::<()>("Dismiss", &());
            Err(Error::Failure("nobody has opened the keyring".into()))
        }
    }
}

fn items(bus: &Connection, marks: &Marks) -> Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>)> {
    Proxy::new(bus, SERVICE, ROOT, "org.freedesktop.Secret.Service")?.call("SearchItems", &(marks,))
}

/// The password, if it is there.
pub fn password(address: &str, name: &str) -> Result<Option<String>> {
    let (bus, session) = open()?;
    let (open, locked) = items(&bus, &marks(address, name))?;
    let Some(item) = open.first().or(locked.first()) else { return Ok(None) };
    if open.is_empty() {
        unlock(&bus, item.as_str(), false)?;
    }
    let item = Proxy::new(&bus, SERVICE, item.as_str(), "org.freedesktop.Secret.Item")?;
    let (secret,): (Secret,) = item.call("GetSecret", &(&session,))?;
    Ok(String::from_utf8(secret.2).ok())
}

/// Keeps it, also in the place of an older one.
pub fn keep(address: &str, name: &str, password: &str) -> Result<()> {
    let (bus, session) = open()?;
    unlock(&bus, USUAL, true)?;
    let marks = marks(address, name);
    let label = format!("Plumora: {name}, {address}");
    let about: HashMap<&str, Variant> = HashMap::from([
        ("org.freedesktop.Secret.Item.Label", Variant::from(&label[..])),
        ("org.freedesktop.Secret.Item.Attributes", Variant::from(marks.clone())),
    ]);
    let secret = (&session, Vec::<u8>::new(), password.as_bytes(), "text/plain");
    let place = Proxy::new(&bus, SERVICE, USUAL, "org.freedesktop.Secret.Collection")?;
    let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = place.call("CreateItem", &(about, secret, true))?;
    answer(&bus, prompt.as_str(), true, || Ok(!items(&bus, &marks)?.0.is_empty()))
}

pub fn forget(address: &str, name: &str) -> Result<()> {
    let (bus, _) = open()?;
    let marks = marks(address, name);
    let (open, locked) = items(&bus, &marks)?;
    for item in open.iter().chain(&locked) {
        let item = Proxy::new(&bus, SERVICE, item.as_str(), "org.freedesktop.Secret.Item")?;
        let prompt: OwnedObjectPath = item.call("Delete", &())?;
        answer(&bus, prompt.as_str(), true, || {
            let (open, locked) = items(&bus, &marks)?;
            Ok(open.is_empty() && locked.is_empty())
        })?;
    }
    Ok(())
}
