//! What a phone reads to join a Wi-Fi network, for the code on the screen. The password comes from NetworkManager right to
//! this window.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::thread;

use zbus::{Connection, Message, OwnedObjectPath, OwnedVariant, Variant};

use crate::service::{Why, ask_on_bus};

const MANAGER: &str = "org.freedesktop.NetworkManager";
const PLACE: &str = "/org/freedesktop/NetworkManager/Settings";
const ALL: &str = "org.freedesktop.NetworkManager.Settings";
const ONE: &str = "org.freedesktop.NetworkManager.Settings.Connection";
const RADIO: &str = "802-11-wireless";
const GUARD: &str = "802-11-wireless-security";

type Settings = HashMap<String, HashMap<String, OwnedVariant>>;

/// The network whose code is shown.
pub struct Invite {
    pub net: Vec<u8>,
    /// Whether it is that of this computer.
    pub is_own: bool,
    text: Arc<OnceLock<Result<String, Why>>>,
}

impl Invite {
    /// Somebody may have to allow it first.
    pub fn new(net: Vec<u8>, is_own: bool) -> Self {
        let text = Arc::new(OnceLock::new());
        let (kept, name) = (Arc::clone(&text), net.clone());
        thread::spawn(move || kept.set(ask_on_bus(|connection| read(connection, &name, is_own)).and_then(known)));
        Self { net, is_own, text }
    }

    pub fn text(&self) -> Option<&Result<String, Why>> {
        self.text.get()
    }
}

fn known(text: Option<String>) -> Result<String, Why> {
    text.ok_or(Why::Missing)
}

/// Nothing if the system does not keep a password that others could use.
fn read(connection: &Connection, net: &[u8], is_own: bool) -> zbus::Result<Option<String>> {
    let listed = call(connection, PLACE, ALL, "ListConnections", &())?.body();
    for place in listed.deserialize::<Vec<OwnedObjectPath>>()? {
        // One of somebody else does not answer.
        let Ok(settings) = call(connection, place.as_str(), ONE, "GetSettings", &()) else { continue };
        let settings: Settings = settings.body().deserialize()?;
        let is_shared = word(&settings, RADIO, "mode") == Some("ap");
        if is_shared != is_own || !has_name(&settings, net) {
            continue;
        }
        match word(&settings, GUARD, "key-mgmt") {
            None | Some("owe") => return Ok(text(net, None)),
            Some("wpa-psk" | "sae") => {}
            Some(_) => continue,
        }
        let secrets = call(connection, place.as_str(), ONE, "GetSecrets", &(GUARD,))?.body();
        let secrets: Settings = secrets.deserialize()?;
        if let Some(password) = word(&secrets, GUARD, "psk").filter(|password| !password.is_empty()) {
            return Ok(text(net, Some(password)));
        }
    }
    Ok(None)
}

fn call<B>(connection: &Connection, place: &str, interface: &str, what: &str, about: &B) -> zbus::Result<Message>
where
    B: serde::Serialize + zbus::DynamicType,
{
    zbus::block_on(connection.call_method(Some(MANAGER), place, Some(interface), what, about))
}

fn word<'a>(settings: &'a Settings, part: &str, name: &str) -> Option<&'a str> {
    <&str>::try_from(&**settings.get(part)?.get(name)?).ok()
}

fn has_name(settings: &Settings, net: &[u8]) -> bool {
    let name = settings.get(RADIO).and_then(|radio| radio.get("ssid"));
    let Some(Variant::Array(bytes)) = name.map(|name| &**name) else { return false };
    let is_same = |(one, other): (&Variant<'_>, &u8)| matches!(one, Variant::U8(byte) if byte == other);
    bytes.inner().len() == net.len() && bytes.inner().iter().zip(net).all(is_same)
}

/// As the cameras of phones know it. A name that is no text cannot be in it.
fn text(net: &[u8], password: Option<&str>) -> Option<String> {
    let name = escaped(std::str::from_utf8(net).ok()?);
    Some(match password {
        Some(password) => format!("WIFI:T:WPA;S:{name};P:{};;", escaped(password)),
        None => format!("WIFI:T:nopass;S:{name};;"),
    })
}

fn escaped(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    for sign in text.chars() {
        if matches!(sign, '\\' | ';' | ',' | ':' | '"') {
            all.push('\\');
        }
        all.push(sign);
    }
    all
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use plumora_bus::Trial;
    use zbus::{OwnedObjectPath, OwnedVariant, Variant, connection};

    use super::{GUARD, MANAGER, PLACE, RADIO, Settings, read, text};

    struct All;

    #[zbus::interface(name = "org.freedesktop.NetworkManager.Settings")]
    impl All {
        fn list_connections(&self) -> Vec<OwnedObjectPath> {
            ["/gone", "/own", "/home", "/cafe"].map(|place| OwnedObjectPath::try_from(place).unwrap()).into()
        }
    }

    struct One(&'static [u8], &'static str, Option<&'static str>);

    fn owned(value: impl Into<Variant<'static>>) -> OwnedVariant {
        value.into().try_into().unwrap()
    }

    #[zbus::interface(name = "org.freedesktop.NetworkManager.Settings.Connection")]
    impl One {
        fn get_settings(&self) -> Settings {
            let radio = [("ssid".to_string(), owned(self.0.to_vec())), ("mode".to_string(), owned(self.1))];
            let mut all = HashMap::from([(RADIO.to_string(), HashMap::from(radio))]);
            if self.2.is_some() {
                all.insert(GUARD.into(), HashMap::from([("key-mgmt".to_string(), owned("wpa-psk"))]));
            }
            all
        }

        fn get_secrets(&self, part: &str) -> Settings {
            let password = self.2.unwrap_or_default();
            HashMap::from([(part.to_string(), HashMap::from([("psk".to_string(), owned(password))]))])
        }
    }

    #[test]
    fn the_password_of_the_right_network_is_in_the_code() {
        let bus = Trial::new();
        let service = connection::Builder::address(bus.address.as_str())
            .name(MANAGER)
            .serve_at(PLACE, All)
            .serve_at("/own", One(b"Home", "ap", Some("of the hotspot")))
            .serve_at("/home", One(b"Home", "infrastructure", Some("a;b")))
            .serve_at("/cafe", One(b"Cafe", "infrastructure", None));
        let _service = zbus::block_on(service.build()).unwrap();
        let us = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
        let code = |net: &[u8], is_own| read(&us, net, is_own).unwrap();
        assert_eq!(code(b"Home", false).as_deref(), Some(r"WIFI:T:WPA;S:Home;P:a\;b;;"));
        assert_eq!(code(b"Home", true).as_deref(), Some("WIFI:T:WPA;S:Home;P:of the hotspot;;"));
        assert_eq!(code(b"Cafe", false).as_deref(), Some("WIFI:T:nopass;S:Cafe;;"));
        assert_eq!((code(b"Hom", false), code(b"Cafe", true)), (None, None));
    }

    #[test]
    fn signs_with_a_meaning_are_marked() {
        assert_eq!(text(br#"a:b,"c\"#, None).as_deref(), Some(r#"WIFI:T:nopass;S:a\:b\,\"c\\;;"#));
        assert_eq!(text(b"\xff", Some("x")), None);
        assert_eq!(text("บ้าน".as_bytes(), None).as_deref(), Some("WIFI:T:nopass;S:บ้าน;;"));
    }
}
