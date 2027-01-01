//! Does something with NetworkManager. It may ask for the password of the administrator meanwhile, so that everything is
//! done in a thread of its own, through a connection that waits longer.

use std::collections::HashMap;
use std::env;
use std::time::Duration;

use plumora_base::complain;
use plumora_link::{Secret, Why};
use zbus::{Connection, DynamicType, Message, OwnedObjectPath, Variant, connection};

use crate::know::{Interfaces, readable};
use crate::plan::{Job, Key, NONE};
use crate::world::{HOTSPOT, MANAGER, PLACE, WIRELESS};

pub const SAVED: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PATIENCE: Duration = Duration::from_secs(120);
const GUARD: &str = "802-11-wireless-security";

type Part<'a> = HashMap<&'a str, Variant<'a>>;

/// What has begun.
#[derive(Debug, Default)]
pub struct Begun {
    pub active: String,
    pub device: String,
    /// The saved connection that was made for it.
    pub made: Option<String>,
}

pub fn builder(address: Option<&str>) -> connection::Builder<'_> {
    address.map_or_else(connection::Builder::system, connection::Builder::address)
}

/// Something has begun only with jobs that join.
pub fn work(address: Option<&str>, job: &Job) -> Result<Option<Begun>, Why> {
    let done = zbus::block_on(builder(address).method_timeout(PATIENCE).build())
        .and_then(|connection| Worker(connection).work(job));
    done.map_err(|error| {
        // Its words may tell more than belongs into a log.
        let name = plumora_bus::refusal(&error).map_or_else(|| "no answer".to_string(), |(name, _)| name);
        complain!("plumora-daemon: NetworkManager: {name}");
        why(&name)
    })
}

fn why(name: &str) -> Why {
    match name.rsplit('.').next().unwrap_or_default() {
        "PermissionDenied" | "AccessDenied" | "NotAuthorized" | "AuthFailed" => Why::NotAllowed,
        "InvalidProperty" => Why::WrongPassword,
        _ => Why::Other,
    }
}

struct Worker(Connection);

impl Worker {
    fn call<B>(&self, path: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
    where
        B: serde::Serialize + DynamicType,
    {
        zbus::block_on(self.0.call_method(Some(MANAGER), path, Some(interface), what, about))
    }

    fn work(&self, job: &Job) -> zbus::Result<Option<Begun>> {
        match job {
            Job::Radio(on) => {
                self.call(PLACE, PROPERTIES, "Set", &(MANAGER, "WirelessEnabled", Variant::from(*on)))?;
            }
            Job::Mobile(on) => {
                self.call(PLACE, PROPERTIES, "Set", &(MANAGER, "WwanEnabled", Variant::from(*on)))?;
            }
            Job::Search(devices) => {
                for device in devices {
                    // One that has just searched refuses, which is as good.
                    let _ = self.call(device, WIRELESS, "RequestScan", &(HashMap::<&str, Variant<'_>>::new(),));
                }
            }
            Job::Add { net, key, is_hidden, device, point } => {
                let parts = connection(net, key, *is_hidden, self.owner());
                return self.add(parts, device, point).map(Some);
            }
            Job::Use { connection, device, password } => {
                if let Some(password) = password {
                    self.change_password(connection, password)?;
                }
                return self.activate(connection, device).map(Some);
            }
            Job::Share { net, password, device, saved } => {
                let uuid = saved.as_ref().map(|(_, uuid)| uuid.as_str());
                let parts = hotspot(net, password, uuid, self.owner());
                let Some((saved, _)) = saved else {
                    return self.add(parts, device, NONE).map(Some);
                };
                self.call(saved, SAVED, "Update", &(parts,))?;
                return self.activate(saved, device).map(Some);
            }
            Job::End(active) => {
                self.call(PLACE, MANAGER, "DeactivateConnection", &(path(active)?,))?;
            }
            Job::Delete(connections) => {
                for connection in connections {
                    self.call(connection, SAVED, "Delete", &())?;
                }
            }
        }
        Ok(None)
    }

    fn add(&self, parts: HashMap<&str, Part<'_>>, device: &str, point: &str) -> zbus::Result<Begun> {
        let about = (parts, path(device)?, path(point)?);
        let answer = self.call(PLACE, MANAGER, "AddAndActivateConnection", &about)?;
        let (made, active): (OwnedObjectPath, OwnedObjectPath) = answer.body().deserialize()?;
        let (active, made) = (active.as_str().to_string(), Some(made.as_str().to_string()));
        Ok(Begun { active, device: device.to_string(), made })
    }

    fn activate(&self, connection: &str, device: &str) -> zbus::Result<Begun> {
        let about = (path(connection)?, path(device)?, path(NONE)?);
        let answer = self.call(PLACE, MANAGER, "ActivateConnection", &about)?;
        let active: OwnedObjectPath = answer.body().deserialize()?;
        Ok(Begun { active: active.as_str().to_string(), device: device.to_string(), made: None })
    }

    /// New connections are for everybody at this computer. Who may not do that can still have some of their own.
    fn owner(&self) -> Option<String> {
        let answer = self.call(PLACE, MANAGER, "GetPermissions", &()).ok()?;
        let rights: HashMap<String, String> = answer.body().deserialize().ok()?;
        let right = |name: &str| rights.get(&format!("{MANAGER}.settings.modify.{name}")).map(String::as_str);
        let has_only_own = matches!((right("system"), right("own")), (Some("auth" | "no"), Some("yes")));
        env::var("USER").ok().filter(|name| has_only_own && !name.is_empty())
    }

    /// Everything else about the connection stays as it is.
    fn change_password(&self, connection: &str, Secret(password): &Secret) -> zbus::Result<()> {
        let answer = self.call(connection, SAVED, "GetSettings", &())?;
        let settings: Interfaces = answer.body().deserialize()?;
        let (new, kept) = (Variant::from(password.as_str()), Variant::from(0_u32));
        let mut parts: HashMap<&str, HashMap<&str, &Variant<'_>>> = settings
            .iter()
            .map(|(name, values)| (name.as_str(), values.iter().map(|(key, value)| (key.as_str(), &**value)).collect()))
            .collect();
        let part = parts.entry(GUARD).or_default();
        part.insert("psk", &new);
        // Another desktop may have kept it for itself.
        part.insert("psk-flags", &kept);
        self.call(connection, SAVED, "Update", &(parts,)).map(drop)
    }
}

fn path(text: &str) -> zbus::Result<OwnedObjectPath> {
    OwnedObjectPath::try_from(text)
}

/// What NetworkManager has to know about a new network. It finds out the rest.
fn connection<'a>(net: &'a [u8], key: &'a Key, is_hidden: bool, owner: Option<String>) -> HashMap<&'a str, Part<'a>> {
    let mut own = Part::from([("id", readable(net).into()), ("type", "802-11-wireless".into())]);
    if let Some(owner) = owner {
        own.insert("permissions", vec![format!("user:{owner}:")].into());
    }
    let mut radio = Part::from([("ssid", net.into()), ("mode", "infrastructure".into())]);
    if is_hidden {
        radio.insert("hidden", true.into());
    }
    let mut parts = HashMap::from([("connection", own), ("802-11-wireless", radio)]);
    let guard = match key {
        Key::Nothing => return parts,
        Key::Veiled => Part::from([("key-mgmt", "owe".into())]),
        // This takes the newest way too, where the network has both.
        Key::Password(Secret(password)) => {
            Part::from([("key-mgmt", "wpa-psk".into()), ("psk", password.as_str().into())])
        }
        Key::Newest(Secret(password)) => Part::from([("key-mgmt", "sae".into()), ("psk", password.as_str().into())]),
    };
    parts.insert(GUARD, guard);
    parts
}

/// What NetworkManager has to know so that others can join. It is never on by itself.
fn hotspot<'a>(
    net: &'a str,
    Secret(password): &'a Secret,
    uuid: Option<&'a str>,
    owner: Option<String>,
) -> HashMap<&'a str, Part<'a>> {
    let mut own =
        Part::from([("id", HOTSPOT.into()), ("type", "802-11-wireless".into()), ("autoconnect", false.into())]);
    if let Some(uuid) = uuid {
        own.insert("uuid", uuid.into());
    }
    if let Some(owner) = owner {
        own.insert("permissions", vec![format!("user:{owner}:")].into());
    }
    let radio = Part::from([("ssid", net.as_bytes().into()), ("mode", "ap".into())]);
    // Without the older ways, which protect little.
    let guard = Part::from([
        ("key-mgmt", "wpa-psk".into()),
        ("psk", password.as_str().into()),
        ("proto", vec!["rsn"].into()),
        ("pairwise", vec!["ccmp"].into()),
        ("group", vec!["ccmp"].into()),
    ]);
    HashMap::from([
        ("connection", own),
        ("802-11-wireless", radio),
        (GUARD, guard),
        ("ipv4", Part::from([("method", "shared".into())])),
        ("ipv6", Part::from([("method", "ignore".into())])),
    ])
}

#[cfg(test)]
mod tests {
    use plumora_link::{Secret, Why};
    use zbus::Variant;

    use super::{GUARD, connection, hotspot, why};
    use crate::plan::Key;

    #[test]
    fn a_new_network_is_protected_as_it_wants() {
        let guard = |key: &Key| {
            let parts = connection(b"Home", key, false, None);
            let Variant::Str(word) = parts.get(GUARD)?.get("key-mgmt")? else { panic!("it is a word") };
            Some(word.as_str().to_string())
        };
        let secret = || Secret("correct horse".into());
        assert_eq!(guard(&Key::Password(secret())).as_deref(), Some("wpa-psk"));
        assert_eq!(guard(&Key::Newest(secret())).as_deref(), Some("sae"));
        assert_eq!(guard(&Key::Veiled).as_deref(), Some("owe"));
        assert_eq!(guard(&Key::Nothing), None);
        let parts = connection(b"Home", &Key::Nothing, true, Some("me".into()));
        assert!(parts["802-11-wireless"].contains_key("hidden") && parts["connection"].contains_key("permissions"));
    }

    #[test]
    fn others_join_with_a_password_only() {
        let secret = Secret("correct horse".into());
        let parts = hotspot("Mine", &secret, Some("u"), None);
        assert_eq!(parts["802-11-wireless"]["mode"], Variant::from("ap"));
        assert_eq!(parts["ipv4"]["method"], Variant::from("shared"));
        assert_eq!((&parts[GUARD]["key-mgmt"], &parts["connection"]["uuid"]), (&"wpa-psk".into(), &"u".into()));
        assert!(!hotspot("Mine", &secret, None, None)["connection"].contains_key("uuid"));
    }

    #[test]
    fn a_failure_says_what_can_be_done() {
        assert_eq!(why("org.freedesktop.NetworkManager.PermissionDenied"), Why::NotAllowed);
        assert_eq!(why("org.freedesktop.NetworkManager.Settings.Connection.InvalidProperty"), Why::WrongPassword);
        assert_eq!(why("org.freedesktop.NetworkManager.UnknownDevice"), Why::Other);
        assert_eq!(why("no answer"), Why::Other);
    }
}
