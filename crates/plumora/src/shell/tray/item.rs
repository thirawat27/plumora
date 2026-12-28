//! What a program says about its sign.

use super::icon::{self, Image};
use super::wire::{Reader, read};
use crate::apps;
use crate::dbus::{Connection, refusal};
use std::sync::Arc;

/// The names of the interface: that of KDE, which all use, and the one of the standard.
const NAMES: [&str; 2] = ["org.kde.StatusNotifierItem", "org.freedesktop.StatusNotifierItem"];

/// No sign needs a longer message than this. A longer one is not looked at.
const LONGEST: usize = 48 << 20;

/// Where a sign is on the bus: the connection of its program, which nobody else can take over, and its path.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Place {
    pub owner: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Status {
    /// Nobody needs to see it now.
    Passive,
    #[default]
    Active,
    NeedsAttention,
}

/// A sign as it is shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sign {
    /// Its name for the settings, which is the same at every start of the program.
    pub id: String,
    /// Its name for people.
    pub name: String,
    pub status: Status,
    pub icon: Option<Arc<Image>>,
    /// A small one in the corner of the other.
    pub overlay: Option<Arc<Image>>,
    /// What stands beside the pointer.
    pub tip: String,
    /// A few words beside the picture, such as those of an indicator of Ubuntu.
    pub label: String,
    pub is_menu: bool,
    /// Where its menu is, if it has one that we draw.
    pub menu: Option<String>,
    /// Which of the two names its interface has.
    pub interface: &'static str,
}

/// What it says, before pictures were looked for.
#[derive(Default)]
struct Raw {
    id: String,
    title: String,
    status: Status,
    icon: Drawn,
    attention: Drawn,
    overlay: Drawn,
    folder: String,
    tip: String,
    label: String,
    is_menu: bool,
    menu: Option<String>,
}

#[derive(Default)]
struct Drawn {
    name: String,
    picture: Option<Image>,
}

impl Drawn {
    fn found(self, folder: &str) -> Option<Image> {
        icon::named(&self.name, folder).or(self.picture)
    }
}

/// Asks a program about its sign, and waits for the answer. `Err` says whether there is no such sign.
pub fn ask(bus: &Connection, place: &Place) -> Result<Sign, bool> {
    let mut is_gone = true;
    for interface in NAMES {
        let owner = Some(place.owner.as_str());
        let properties = Some("org.freedesktop.DBus.Properties");
        match bus.call_method(owner, place.path.as_str(), properties, "GetAll", &(interface,)) {
            Ok(answer) if answer.body().len() <= LONGEST => {
                if let Some(raw) = read(&answer, "a{sv}", raw).flatten() {
                    return Ok(raw.sign(bus, place, interface));
                }
                is_gone = false;
            }
            Ok(_) => return Err(false),
            Err(error) if refusal(&error).is_some() => {}
            // It does not answer, and would not answer the other question.
            Err(_) => return Err(false),
        }
    }
    Err(is_gone)
}

/// Nothing at all is no sign.
fn raw(reader: &mut Reader) -> Option<Option<Raw>> {
    let mut raw = Raw::default();
    let mut count = 0;
    reader.names(|name, kind, value| {
        count += 1;
        let mut text = || if matches!(kind, "s" | "o") { value.text() } else { None };
        match name {
            "Id" => raw.id = short(text()),
            "Title" => raw.title = short(text()),
            "Status" => {
                raw.status = match text() {
                    Some("Passive") => Status::Passive,
                    Some("NeedsAttention") => Status::NeedsAttention,
                    _ => Status::Active,
                }
            }
            "IconName" => raw.icon.name = text().unwrap_or_default().to_string(),
            "AttentionIconName" => raw.attention.name = text().unwrap_or_default().to_string(),
            "OverlayIconName" => raw.overlay.name = text().unwrap_or_default().to_string(),
            "IconThemePath" => raw.folder = text().unwrap_or_default().to_string(),
            "XAyatanaLabel" => raw.label = short(text()).chars().take(12).collect(),
            "Menu" => raw.menu = text().filter(|path| is_menu(path)).map(str::to_string),
            "ItemIsMenu" if kind == "b" => raw.is_menu = value.number() == Some(1),
            "IconPixmap" if kind == "a(iiay)" => raw.icon.picture = icon::best(value),
            "AttentionIconPixmap" if kind == "a(iiay)" => raw.attention.picture = icon::best(value),
            "OverlayIconPixmap" if kind == "a(iiay)" => raw.overlay.picture = icon::best(value),
            "ToolTip" if kind == "(sa(iiay)ss)" => raw.tip = tip(value).unwrap_or_default(),
            _ => {}
        }
    })?;
    Some((count > 0).then_some(raw))
}

/// Programs without a menu give a path too.
fn is_menu(path: &str) -> bool {
    path.len() > 1 && path.starts_with('/') && !path.eq_ignore_ascii_case("/NO_DBUSMENU")
}

fn short(text: Option<&str>) -> String {
    crate::shell::media::clean(text.unwrap_or_default())
}

/// The title and the text, without the picture between them.
fn tip(reader: &mut Reader) -> Option<String> {
    reader.align(8)?;
    reader.text()?;
    reader.list(8, |_| Some(false))?;
    let (title, text) = (plain(reader.text()?), plain(reader.text()?));
    let parts: Vec<String> = [title, text].into_iter().filter(|part| !part.is_empty()).collect();
    Some(parts.join("\n"))
}

/// A text without its marks, such as `<b>`, in lines that are not too many and not too long.
fn plain(text: &str) -> String {
    const LINES: usize = 6;
    let mut rest: String = text.chars().take(4000).collect();
    for end in ["<br>", "<br/>", "<br />", "</p>", "</tr>", "</div>"] {
        rest = rest.replace(end, "\n");
    }
    let mut all = String::new();
    let mut left = rest.as_str();
    while let Some(start) = left.find('<') {
        all.push_str(&left[..start]);
        let mark = &left[start..];
        let is_mark = mark[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
        left = match mark.find('>').filter(|_| is_mark) {
            Some(end) => &mark[end + 1..],
            None => {
                all.push('<');
                &mark[1..]
            }
        };
    }
    all.push_str(left);
    let signs =
        [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&nbsp;", " "), ("&amp;", "&")];
    let all = signs.iter().fold(all, |all, (sign, letter)| all.replace(sign, letter));
    let lines = all.lines().map(crate::shell::media::clean).filter(|line| !line.is_empty());
    lines.take(LINES).collect::<Vec<_>>().join("\n")
}

impl Raw {
    fn sign(self, bus: &Connection, place: &Place, interface: &'static str) -> Sign {
        let program = program(bus, &place.owner);
        // All programs that are made with Electron have the same one.
        let is_own = !self.id.is_empty() && !self.id.starts_with("chrome_status_icon");
        let id = if is_own { self.id } else { program.clone().unwrap_or(self.id) };
        let first = self.tip.lines().next().unwrap_or_default().to_string();
        let names = [self.title, first, program.clone().unwrap_or_default(), id.clone()];
        let name = names.into_iter().find(|name| !name.is_empty()).unwrap_or_default();
        let logo = || {
            let names = [Some(id.as_str()), program.as_deref()].into_iter().flatten();
            names.into_iter().find_map(apps::logo).and_then(|file| icon::of_system(&file))
        };
        let attention = (self.status == Status::NeedsAttention).then(|| self.attention.found(&self.folder));
        let icon = attention.flatten().or_else(|| self.icon.found(&self.folder)).or_else(logo);
        Sign {
            icon: icon.map(Arc::new),
            overlay: self.overlay.found(&self.folder).map(Arc::new),
            id,
            name,
            status: self.status,
            tip: self.tip,
            label: self.label,
            is_menu: self.is_menu,
            menu: self.menu,
            interface,
        }
    }
}

/// What the kernel calls the program behind a connection. One in a container speaks through another.
fn program(bus: &Connection, owner: &str) -> Option<String> {
    let name = "org.freedesktop.DBus";
    let answer = bus.call_method(
        Some(name),
        "/org/freedesktop/DBus",
        Some(name),
        "GetConnectionUnixProcessID",
        &(owner,),
    );
    let number = read(&answer.ok()?, "u", |reader| reader.number())?;
    let name = std::fs::read_to_string(format!("/proc/{number}/comm")).ok()?;
    let name = short(Some(&name));
    let is_said = !name.is_empty() && name != "xdg-dbus-proxy" && !name.starts_with("python");
    is_said.then_some(name)
}

/// Where a sign is by what its program gave: the name of a connection, a path, or both. The path alone is one
/// of whoever says it.
pub fn place(text: &str, sender: &str) -> Option<Place> {
    const USUAL: &str = "/StatusNotifierItem";
    let (owner, path) = match text.find('/') {
        Some(0) => (sender, text),
        Some(at) => text.split_at(at),
        None => (text, USUAL),
    };
    let is_possible = text.len() <= 500
        && zbus::names::BusName::try_from(owner).is_ok()
        && zbus::ObjectPath::try_from(path).is_ok();
    is_possible.then(|| Place { owner: owner.to_string(), path: path.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use zbus::Variant;

    #[test]
    fn signs_are_found_by_everything_that_programs_give() {
        let found = |text: &str| place(text, ":1.7").map(|place| (place.owner, place.path));
        let is = |owner: &str, path: &str| Some((owner.to_string(), path.to_string()));
        assert_eq!(
            found("org.kde.StatusNotifierItem-5-1"),
            is("org.kde.StatusNotifierItem-5-1", "/StatusNotifierItem")
        );
        assert_eq!(found(":1.5"), is(":1.5", "/StatusNotifierItem"));
        let ayatana = "/org/ayatana/NotificationItem/a";
        assert_eq!(found(ayatana), is(":1.7", ayatana));
        assert_eq!(found(&format!(":1.5{ayatana}")), is(":1.5", ayatana));
        for wrong in ["", "a b", ":1.5/", ":1.5//a", "/a b", "x", &format!("/{}", "a".repeat(9999))] {
            assert_ne!(found(wrong).map(|(_, path)| path).as_deref(), Some(wrong), "{wrong}");
        }
        assert_eq!(found("a b").or(found(":1.5//a")).or(found("/a b")).or(found("")), None);
    }

    #[test]
    fn a_tip_is_plain_text() {
        assert_eq!(plain("<b>Mail</b><br/>3 &lt;new&gt; &amp;amp;"), "Mail\n3 <new> &amp;");
        assert_eq!(plain("1 < 2 and <i"), "1 < 2 and <i");
        assert_eq!(plain("<img src='/etc/passwd'>\n\n a \u{202E}b"), "a b");
        assert_eq!(plain(&"ก\n".repeat(50)).lines().count(), 6);
        assert!(plain(&"<".repeat(100_000)).len() <= 120);
    }

    fn read_raw(names: HashMap<&str, Variant>) -> Option<Raw> {
        let message = zbus::Message::method_call("/", "A").build(&(names,)).unwrap();
        read(&message, "a{sv}", raw).flatten()
    }

    #[test]
    fn what_a_sign_says_is_read() {
        let pixels = vec![(1, 1, vec![255_u8, 9, 8, 7])];
        let names = HashMap::from([
            ("Id", Variant::from("a")),
            ("Status", Variant::from("NeedsAttention")),
            ("ItemIsMenu", Variant::from(true)),
            ("Menu", Variant::from(zbus::ObjectPath::try_from("/MenuBar").unwrap())),
            ("IconPixmap", Variant::from(pixels.clone())),
            ("ToolTip", Variant::from(("", pixels, "Title", "<i>text</i>"))),
        ]);
        let raw = read_raw(names).unwrap();
        assert_eq!((raw.id.as_str(), raw.status, raw.is_menu), ("a", Status::NeedsAttention, true));
        assert_eq!((raw.menu.as_deref(), raw.tip.as_str()), (Some("/MenuBar"), "Title\ntext"));
        assert_eq!(raw.icon.picture.unwrap().pixels, [9, 8, 7, 255]);
    }

    #[test]
    fn wrong_types_do_no_harm() {
        let all = ["Id", "Status", "ItemIsMenu", "Menu", "IconPixmap", "ToolTip", "IconName", "Title"];
        for value in [
            Variant::from(7_i32),
            Variant::from(vec![1_u8, 2]),
            Variant::from(("a", 1_u8)),
            Variant::from("x"),
        ] {
            let raw = read_raw(all.iter().map(|name| (*name, value.try_clone().unwrap())).collect()).unwrap();
            assert!(raw.menu.is_none() && raw.icon.picture.is_none() && !raw.is_menu);
        }
        assert!(read_raw(HashMap::new()).is_none());
        assert!(!is_menu("/") && !is_menu("") && !is_menu("/NO_DBUSMENU") && is_menu("/MenuBar"));
    }
}
