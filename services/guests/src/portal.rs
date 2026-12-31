//! The part of the portal that says how programs should look. Firefox, Chromium, libadwaita, Qt and what runs in a
//! container ask it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use zbus::object_server::SignalEmitter;
use zbus::{Connection, connection, fdo};
use zbus::{OwnedVariant, Variant};

use crate::look::{INTERFACE, Look};

const NAME: &str = "org.freedesktop.impl.portal.desktop.plumora_look";
const PLACE: &str = "/org/freedesktop/portal/desktop";
const APPEARANCE: &str = "org.freedesktop.appearance";

type Shared = Arc<Mutex<Option<Look>>>;
type Told = (&'static str, &'static str, OwnedVariant);

struct Desk(Shared);

#[zbus::interface(name = "org.freedesktop.impl.portal.Settings")]
impl Desk {
    fn read_all(&self, namespaces: Vec<String>) -> HashMap<String, HashMap<String, OwnedVariant>> {
        let mut all: HashMap<String, HashMap<String, OwnedVariant>> = HashMap::new();
        for (place, key, value) in self.told().into_iter().filter(|told| is_wanted(told.0, &namespaces)) {
            all.entry(place.into()).or_default().insert(key.into(), value);
        }
        all
    }

    fn read(&self, namespace: &str, key: &str) -> fdo::Result<OwnedVariant> {
        let found = self.told().into_iter().find(|told| (told.0, told.1) == (namespace, key));
        found.map(|told| told.2).ok_or_else(|| fdo::Error::Failed("there is no such setting".into()))
    }

    #[zbus(signal)]
    async fn setting_changed(
        on: &SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: Variant<'_>,
    ) -> zbus::Result<()>;

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

impl Desk {
    fn told(&self) -> Vec<Told> {
        told(self.0.lock().unwrap_or_else(PoisonError::into_inner).as_ref())
    }
}

/// No names at all, or an empty one, are all. A star at the end stands for the rest.
fn is_wanted(place: &str, names: &[String]) -> bool {
    let fits = |name: &String| match name.strip_suffix('*') {
        Some(begin) => place.starts_with(begin),
        None => name.is_empty() || name == place,
    };
    names.is_empty() || names.iter().any(fits)
}

fn told(look: Option<&Look>) -> Vec<Told> {
    let Some(look) = look else { return Vec::new() };
    let number = |is: bool| u32::from(is).into();
    let [red, green, blue] = look.accent.1;
    let mut told = vec![
        (APPEARANCE, "color-scheme", if look.is_dark { 1u32 } else { 2 }.into()),
        (APPEARANCE, "contrast", number(look.contrast)),
        (APPEARANCE, "reduced-motion", number(look.is_still)),
    ];
    // Numbers have nothing that could go wrong.
    told.extend(Variant::from((red, green, blue)).try_into().ok().map(|color| (APPEARANCE, "accent-color", color)));
    for (place, key, value) in look.wishes().into_iter().filter(|wish| wish.0 == INTERFACE) {
        let value = match (value.as_str(), value.parse::<i32>()) {
            ("true", _) => true.into(),
            ("false", _) => false.into(),
            (_, Ok(number)) => number.into(),
            _ => zbus::Str::from(unquoted(&value)).into(),
        };
        told.push((place, key, value));
    }
    told
}

fn unquoted(value: &str) -> String {
    let inside = value.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')).unwrap_or(value);
    let (mut text, mut signs) = (String::new(), inside.chars());
    while let Some(sign) = signs.next() {
        text.extend(if sign == '\\' { signs.next() } else { Some(sign) });
    }
    text
}

pub struct Portal {
    connection: Connection,
    look: Shared,
}

impl Portal {
    pub fn start(address: Option<&str>) -> zbus::Result<Self> {
        let builder = match address {
            Some(address) => connection::Builder::address(address),
            None => connection::Builder::session(),
        };
        let look = Shared::default();
        let builder = builder.name(NAME).serve_at(PLACE, Desk(Arc::clone(&look)));
        Ok(Self { connection: zbus::block_on(builder.build())?, look })
    }

    pub fn tell(&self, look: Option<&Look>) {
        let (before, now) = {
            let mut shown = self.look.lock().unwrap_or_else(PoisonError::into_inner);
            let before = told(shown.as_ref());
            *shown = look.cloned();
            (before, told(look))
        };
        let Ok(on) = SignalEmitter::new(&self.connection, PLACE) else { return };
        for (place, key, value) in now.into_iter().filter(|told| !before.contains(told)) {
            // Nobody hears it when the bus has gone.
            let _ = zbus::block_on(Desk::setting_changed(&on, place, key, value.into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_bus::Trial;
    use zbus::OwnedVariant;
    use zbus::connection;

    use super::{APPEARANCE, NAME, PLACE, Portal, is_wanted, unquoted};
    use crate::look::Look;
    use crate::look::tests::look;

    #[test]
    fn programs_hear_how_to_look() {
        let bus = Trial::new();
        let portal = Portal::start(Some(&bus.address)).unwrap();
        portal.tell(Some(&look()));
        let asks = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
        let read = |place: &str, key: &str| -> zbus::Result<OwnedVariant> {
            let interface = Some("org.freedesktop.impl.portal.Settings");
            zbus::block_on(asks.call_method(Some(NAME), PLACE, interface, "Read", &(place, key)))?.body().deserialize()
        };
        assert_eq!(read(APPEARANCE, "color-scheme").unwrap(), OwnedVariant::from(1u32));
        assert_eq!(<(f64, f64, f64)>::try_from(read(APPEARANCE, "accent-color").unwrap()).unwrap(), (0.5, 0.25, 1.0));
        let theme = String::try_from(read("org.gnome.desktop.interface", "gtk-theme").unwrap()).unwrap();
        assert_eq!(theme, "Plumora-gray-dark");
        portal.tell(Some(&Look { is_dark: false, ..look() }));
        assert_eq!(read(APPEARANCE, "color-scheme").unwrap(), OwnedVariant::from(2u32));
        portal.tell(None);
        assert!(read(APPEARANCE, "color-scheme").is_err());
    }

    #[test]
    fn names_may_end_with_a_star() {
        let names = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert!(is_wanted(APPEARANCE, &names(&[])) && is_wanted(APPEARANCE, &names(&["org.freedesktop.*"])));
        assert!(is_wanted(APPEARANCE, &names(&["a", APPEARANCE])) && !is_wanted(APPEARANCE, &names(&["org.gnome.*"])));
        assert_eq!(unquoted(r"'a\'b\\'"), r"a'b\");
    }
}
