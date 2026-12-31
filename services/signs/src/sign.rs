//! What a program says about its sign.

use std::collections::HashMap;

use plumora_base::clean;
use plumora_bus::is_refused;
use plumora_link::{Drawn, Sign};
use zbus::{Connection, Variant};

use crate::calls::{LONGEST, Silence};
use crate::pixels;
use crate::texts::plain;

/// The names of the interface: that of KDE, which all use, and the one of the standard.
pub const NAMES: [&str; 2] = ["org.kde.StatusNotifierItem", "org.freedesktop.StatusNotifierItem"];

/// Where a sign is on the bus: the connection of its program, which nobody else can take over, and its path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub owner: String,
    pub path: String,
}

impl Place {
    /// By what its program gave: the name of a connection, a path, or both. A path alone belongs to whoever says it.
    pub fn read(text: &str, sender: &str) -> Option<Self> {
        const USUAL: &str = "/StatusNotifierItem";
        let (owner, path) = match text.find('/') {
            Some(0) => (sender, text),
            Some(at) => text.split_at(at),
            None => (text, USUAL),
        };
        let is_possible = text.len() <= 500
            && zbus::names::BusName::try_from(owner).is_ok()
            && zbus::ObjectPath::try_from(path).is_ok();
        is_possible.then(|| Self { owner: owner.to_string(), path: path.to_string() })
    }

    /// Whether down is more than nothing for it when the wheel turns. All that use the library of Ayatana have this path.
    pub fn counts_down(&self) -> bool {
        self.path.starts_with("/org/ayatana/NotificationItem/")
    }
}

/// A sign as its program describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// Without a number.
    pub sign: Sign,
    /// Nobody needs to see it now.
    pub is_passive: bool,
    /// A click opens its menu.
    pub is_menu: bool,
    /// Where its menu is, if it has one that we show.
    pub menu: Option<String>,
    /// Which of the two names its interface has.
    pub interface: &'static str,
}

type Values<'a> = HashMap<String, Variant<'a>>;

/// Asks a program about its sign, and waits for the answer.
pub async fn ask(connection: &Connection, place: &Place) -> Result<Told, Silence> {
    for interface in NAMES {
        let owner = Some(place.owner.as_str());
        let properties = Some("org.freedesktop.DBus.Properties");
        let answer = connection.call_method(owner, place.path.as_str(), properties, "GetAll", &(interface,)).await;
        match answer {
            Ok(answer) => {
                let body = answer.body();
                if body.len() > LONGEST {
                    return Err(Silence::Busy);
                }
                let Ok(values) = body.deserialize::<Values<'_>>() else { return Err(Silence::Busy) };
                // Nothing at all is no sign.
                if !values.is_empty() {
                    let program = plumora_bus::program_of(connection, &place.owner).await;
                    return Ok(read(&values, program, interface));
                }
            }
            Err(error) if is_refused(&error) => {}
            // It does not answer, and would not answer the other question.
            Err(_) => return Err(Silence::Busy),
        }
    }
    Err(Silence::Gone)
}

fn read(values: &Values<'_>, program: Option<String>, interface: &'static str) -> Told {
    let raw = |name: &str| match values.get(name) {
        Some(Variant::Str(text)) => text.as_str(),
        Some(Variant::ObjectPath(path)) => path.as_str(),
        _ => "",
    };
    let folder = raw("IconThemePath");
    let drawn = |name: &str| {
        let pixels = values.get(format!("{name}Pixmap").as_str()).and_then(pixels::best);
        let name = Some(raw(&format!("{name}Name"))).filter(|name| name.len() <= 1000).unwrap_or_default();
        Drawn { name: name.to_string(), folder: folder.to_string(), pixels }
    };
    let status = raw("Status");
    let calls = status == "NeedsAttention";
    let attention = Some(drawn("AttentionIcon")).filter(|icon| calls && !icon.is_empty());
    let tip = values.get("ToolTip").map(tip).unwrap_or_default();
    // All programs that are made with Electron have the same one.
    let own = Some(clean(raw("Id"))).filter(|id| !id.is_empty() && !id.starts_with("chrome_status_icon"));
    let id = own.or_else(|| program.clone()).unwrap_or_default();
    let first = tip.lines().next().unwrap_or_default().to_string();
    let names = [clean(raw("Title")), first, program.unwrap_or_default(), id.clone()];
    let menu = raw("Menu");
    Told {
        sign: Sign {
            number: 0,
            id,
            name: names.into_iter().find(|name| !name.is_empty()).unwrap_or_default(),
            tip,
            label: clean(raw("XAyatanaLabel")).chars().take(12).collect(),
            icon: attention.unwrap_or_else(|| drawn("Icon")),
            corner: Some(drawn("OverlayIcon")).filter(|icon| !icon.is_empty()),
            calls,
        },
        is_passive: status == "Passive",
        is_menu: matches!(values.get("ItemIsMenu"), Some(Variant::Bool(true))),
        // Programs without a menu give a path too.
        menu: Some(menu.to_string()).filter(|path| path.len() > 1 && !path.eq_ignore_ascii_case("/NO_DBUSMENU")),
        interface,
    }
}

/// The title and the text, without the picture beside them.
fn tip(value: &Variant<'_>) -> String {
    let Variant::Structure(parts) = value else { return String::new() };
    let [_, _, Variant::Str(title), Variant::Str(text)] = parts.fields() else { return String::new() };
    let parts = [plain(title.as_str()), plain(text.as_str())];
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use zbus::{ObjectPath, Variant};

    use super::{NAMES, Place, Told, Values, read};

    fn told(values: Vec<(&str, Variant<'static>)>, program: Option<&str>) -> Told {
        let values: Values<'_> = values.into_iter().map(|(name, value)| (name.to_string(), value)).collect();
        read(&values, program.map(String::from), NAMES[0])
    }

    #[test]
    fn a_sign_is_found_by_what_its_program_gives() {
        let is = |owner: &str, path: &str| Some(Place { owner: owner.into(), path: path.into() });
        assert_eq!(
            Place::read("org.kde.StatusNotifierItem-5-1", ":1.9"),
            is("org.kde.StatusNotifierItem-5-1", "/StatusNotifierItem")
        );
        assert_eq!(Place::read("/org/ayatana/a", ":1.9"), is(":1.9", "/org/ayatana/a"));
        assert_eq!(Place::read(":1.5/org/a", ":1.9"), is(":1.5", "/org/a"));
        for wrong in ["", "no name", "/a//b", ":1.5/a/"] {
            assert_eq!(Place::read(wrong, ":1.9"), None, "{wrong}");
        }
    }

    #[test]
    fn what_a_program_says_is_read() {
        let none: Vec<(i32, i32, Vec<u8>)> = Vec::new();
        let tip = ("", none, "Network", "<b>Home</b> &amp; more");
        let sign = told(
            vec![
                ("Id", Variant::new("nm-applet")),
                ("Title", Variant::new("Network")),
                ("Status", Variant::new("NeedsAttention")),
                ("IconName", Variant::new("nm-signal-75")),
                ("AttentionIconName", Variant::new("nm-no-connection")),
                ("IconThemePath", Variant::new("/opt/icons")),
                ("ToolTip", Variant::new(tip)),
                ("Menu", Variant::new(ObjectPath::try_from("/MenuBar").unwrap())),
                ("ItemIsMenu", Variant::new(true)),
            ],
            None,
        );
        assert_eq!((sign.sign.id.as_str(), sign.sign.name.as_str()), ("nm-applet", "Network"));
        assert_eq!(sign.sign.tip, "Network\nHome & more");
        assert_eq!((sign.sign.icon.name.as_str(), sign.sign.icon.folder.as_str()), ("nm-no-connection", "/opt/icons"));
        assert!(sign.sign.calls && sign.is_menu && !sign.is_passive && sign.sign.corner.is_none());
        assert_eq!(sign.menu.as_deref(), Some("/MenuBar"));
    }

    #[test]
    fn a_program_that_says_little_or_nonsense_is_shown_too() {
        let electron = told(vec![("Id", Variant::new("chrome_status_icon_1"))], Some("signal"));
        assert_eq!((electron.sign.id.as_str(), electron.sign.name.as_str()), ("signal", "signal"));
        let odd = told(
            vec![
                ("Id", Variant::new(5)),
                ("Status", Variant::new("Passive")),
                ("ToolTip", Variant::new("only a text")),
                ("Menu", Variant::new(ObjectPath::try_from("/NO_DBUSMENU").unwrap())),
                ("IconPixmap", Variant::new(true)),
            ],
            None,
        );
        assert!(odd.is_passive && odd.menu.is_none() && odd.sign.tip.is_empty() && odd.sign.icon.is_empty());
    }
}
