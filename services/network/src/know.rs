//! What NetworkManager says of one thing: values with names. Whatever is not as it should be counts as not said.

use std::collections::HashMap;

use plumora_base::clean;
use plumora_link::Guard;
use zbus::{OwnedVariant, Variant};

pub type Values = HashMap<String, OwnedVariant>;
/// Everything that an object has, by the names of its interfaces.
pub type Interfaces = HashMap<String, Values>;

/// The name of a network has 32 bytes at most, and nobody reads a longer text.
const LONGEST_NAME: usize = 32;
const LONGEST: usize = 256;
/// Nobody hears more senders at once.
const MOST: usize = 1024;

#[derive(Clone, Copy)]
pub struct Said<'a>(pub Option<&'a Values>);

impl<'a> Said<'a> {
    fn get(self, name: &str) -> Option<&'a Variant<'a>> {
        self.0?.get(name).map(|value| &**value)
    }

    pub fn number(self, name: &str) -> u32 {
        match self.get(name) {
            Some(Variant::U32(number)) => *number,
            Some(Variant::U8(number)) => u32::from(*number),
            _ => 0,
        }
    }

    pub fn flag(self, name: &str) -> bool {
        matches!(self.get(name), Some(Variant::Bool(true)))
    }

    /// A text or the path of an object.
    pub fn word(self, name: &str) -> &'a str {
        let word = match self.get(name) {
            Some(Variant::Str(word)) => word.as_str(),
            Some(Variant::ObjectPath(path)) => path.as_str(),
            _ => "",
        };
        if word.len() > LONGEST { "" } else { word }
    }

    pub fn paths(self, name: &str) -> impl Iterator<Item = &'a str> {
        let Some(Variant::Array(paths)) = self.get(name) else { return Vec::new().into_iter() };
        let path =
            |path: &'a Variant<'_>| if let Variant::ObjectPath(path) = path { Some(path.as_str()) } else { None };
        paths.inner().iter().take(MOST).filter_map(path).collect::<Vec<_>>().into_iter()
    }

    /// The name of a network. One that hides sends none, or only zeros.
    pub fn name(self, name: &str) -> Option<Vec<u8>> {
        let Some(Variant::Array(bytes)) = self.get(name) else { return None };
        let byte = |byte: &Variant<'_>| if let Variant::U8(byte) = byte { Some(*byte) } else { None };
        let bytes: Vec<u8> = bytes.inner().iter().take(LONGEST_NAME).map(byte).collect::<Option<_>>()?;
        bytes.iter().any(|byte| *byte != 0).then_some(bytes)
    }
}

/// A connection that is saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub name: String,
    pub kind: String,
    pub uuid: String,
    pub net: Vec<u8>,
    pub guard: Guard,
    /// Others go online through this computer.
    pub is_hotspot: bool,
}

impl Known {
    /// From what a saved connection answers, which has no passwords.
    pub fn read(settings: &Interfaces) -> Self {
        let part = |name: &str| Said(settings.get(name));
        let (connection, radio) = (part("connection"), part("802-11-wireless"));
        Self {
            name: clean(connection.word("id")),
            kind: connection.word("type").to_string(),
            uuid: connection.word("uuid").to_string(),
            net: radio.name("ssid").unwrap_or_default(),
            guard: match part("802-11-wireless-security").word("key-mgmt") {
                "wpa-psk" | "sae" => Guard::Password,
                "wpa-eap" | "wpa-eap-suite-b-192" => Guard::Company,
                "none" | "ieee8021x" => Guard::Old,
                _ => Guard::Open,
            },
            is_hotspot: radio.word("mode") == "ap",
        }
    }

    pub fn is_net(&self) -> bool {
        self.kind == "802-11-wireless" && !self.is_hotspot
    }

    pub fn is_tunnel(&self) -> bool {
        is_tunnel(&self.kind)
    }
}

pub fn is_tunnel(kind: &str) -> bool {
    matches!(kind, "vpn" | "wireguard")
}

/// What people read for a name that can be any bytes.
pub fn readable(name: &[u8]) -> String {
    let text = clean(&String::from_utf8_lossy(name));
    if text.is_empty() { name.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ") } else { text }
}

#[cfg(test)]
mod tests {
    use super::readable;

    #[test]
    fn any_bytes_can_be_a_name() {
        assert_eq!(readable("บ้าน".as_bytes()), "บ้าน");
        assert_eq!(readable(b"\xff\xfeabc"), "\u{fffd}\u{fffd}abc");
        assert_eq!(readable(b"a\n\x07b"), "a b");
        assert_eq!(readable("\u{202e}x".as_bytes()), "x");
        assert_eq!(readable(b"\x01 \x02"), "01 20 02");
    }
}
