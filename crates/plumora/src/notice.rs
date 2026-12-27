//! Gives every message a picture. Mako shows only one that the sender names, and many programs name none.

use crate::{apps, bus, desk, shell};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where mako finds pictures by their name, as in its settings. It looks into the third by itself.
const KNOWN: [&str; 3] = [
    "/usr/share/plumora/message-icons/48/*",
    "/usr/share/plumora/message-icons/other/48/*",
    "/usr/share/icons/hicolor/*/*",
];

/// What a program names when it has nothing to say with it.
const PLAIN: [&str; 2] = ["dialog-information", "info"];

/// A file that is larger is no icon, but a picture that the message is about.
const LARGEST: u64 = 256 << 10;

/// What mako shows with `ListNotifications`, or has shown with `ListHistory`, the newest first. `makoctl`
/// leaves out the text.
pub fn list(which: &str) -> Vec<Value> {
    let mut command = Command::new("busctl");
    command.args(["--user", "--json=short", "--timeout=1", "call", "org.freedesktop.Notifications"]);
    let output = command.args(["/fr/emersion/Mako", "fr.emersion.Mako", which]).output();
    output.map(|output| read(&output.stdout)).unwrap_or_default()
}

pub fn read(answer: &[u8]) -> Vec<Value> {
    let mut answer: Value = serde_json::from_slice(answer).unwrap_or_default();
    match answer.pointer_mut("/data/0").map(Value::take) {
        Some(Value::Array(messages)) => messages,
        _ => Vec::new(),
    }
}

/// One text of a message, or nothing.
pub fn text<'a>(message: &'a Value, key: &str) -> &'a str {
    message[key]["data"].as_str().unwrap_or_default()
}

/// Mako starts this for a new message: it gets a picture if it has none, and makes its sound. `how` says
/// that it `stays` until somebody closes it, or that it is `quiet`.
pub fn arrive(id: &str, how: Option<&str>) -> Result<(), String> {
    let find = || {
        let id = id.parse::<u64>().ok()?;
        list("ListNotifications").into_iter().find(|message| message["id"]["data"].as_u64() == Some(id))
    };
    if let Some(picture) = find().and_then(|message| missing(&message))
        // The program may have changed it meanwhile.
        && let Some(message) = find()
        && missing(&message).is_some()
    {
        match bus::show(&dressed(&message, &picture.to_string_lossy(), how == Some("stays"))) {
            // For mako that is a new one, which comes here again.
            Ok(()) => return Ok(()),
            Err(error) => eprintln!("a message stays without a picture: {error}"),
        }
    }
    if how == Some("quiet") {
        return Ok(());
    }
    if shell::access::flash() {
        return Ok(());
    }
    Command::new("undora")
        .args(["sound", "message-new-instant"])
        .status()
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// The same message with a picture.
fn dressed<'a>(message: &'a Value, icon: &'a str, stays: bool) -> bus::Notice<'a> {
    let actions = message["actions"]["data"].as_object();
    let actions =
        actions.into_iter().flatten().filter_map(|(key, name)| Some((key.as_str(), name.as_str()?)));
    bus::Notice {
        program: text(message, "app-name"),
        replaces: message["id"]["data"].as_u64().unwrap_or_default() as u32,
        icon,
        title: text(message, "summary"),
        text: text(message, "body"),
        actions: actions.collect(),
        urgency: message["urgency"]["data"].as_u64().unwrap_or(1) as u8,
        category: text(message, "category"),
        entry: text(message, "desktop-entry"),
        stays,
        ..Default::default()
    }
}

/// The picture that a message needs, unless mako shows a good one already.
fn missing(message: &Value) -> Option<PathBuf> {
    let icon = text(message, "app-icon");
    if PLAIN.contains(&icon) {
        return logo(message);
    }
    let is_shown = file(icon).is_some_and(|file| file.is_file()) || named(icon, &KNOWN).is_some();
    if is_shown { None } else { Some(apps::logo(icon).or_else(|| logo(message)).unwrap_or_else(usual)) }
}

/// The picture of a message for the list in the panel.
pub fn picture(message: &Value) -> Option<PathBuf> {
    let icon = text(message, "app-icon");
    if text(message, "app-name") == "picture" {
        return apps::as_png(&notice("camera"));
    }
    let own = || {
        let file = file(icon).filter(|file| file.metadata().is_ok_and(|file| file.len() <= LARGEST));
        file.or_else(|| known(icon))
    };
    let picture = own().or_else(|| logo(message)).and_then(|file| apps::as_png(&file));
    picture.or_else(|| apps::as_png(&usual()))
}

/// The picture that belongs to the name of an icon, if that says anything.
pub fn known(icon: &str) -> Option<PathBuf> {
    if PLAIN.contains(&icon) {
        return None;
    }
    named(icon, &KNOWN[..2]).or_else(|| apps::logo(icon)).or_else(|| named(icon, &KNOWN))
}

/// The logo of the program that has sent it.
fn logo(message: &Value) -> Option<PathBuf> {
    ["desktop-entry", "app-name"].iter().find_map(|key| apps::logo(text(message, key)))
}

pub fn usual() -> PathBuf {
    notice("message")
}

pub fn notice(name: &str) -> PathBuf {
    PathBuf::from(format!("/usr/share/plumora/notices/{name}.svg"))
}

/// The file, if the sender names one and not only an icon.
pub fn file(icon: &str) -> Option<PathBuf> {
    let path = desk::path_of(icon).unwrap_or_else(|| PathBuf::from(icon));
    path.is_absolute().then_some(path)
}

/// What is in folders under a name. A `*` stands for every folder there.
fn named(icon: &str, folders: &[&str]) -> Option<PathBuf> {
    if icon.is_empty() || icon.contains('/') {
        return None;
    }
    let find = |folder: &Path| {
        ["svg", "png"].iter().map(|end| folder.join(format!("{icon}.{end}"))).find(|file| file.is_file())
    };
    fn look(folder: &Path, deeper: usize, find: &dyn Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
        if deeper == 0 {
            return find(folder);
        }
        let inner = folder.read_dir().into_iter().flatten().flatten().map(|inner| inner.path());
        inner.filter(|inner| inner.is_dir()).find_map(|inner| look(&inner, deeper - 1, find))
    }
    folders.iter().find_map(|folder| {
        look(Path::new(folder.trim_end_matches("/*")), folder.matches("/*").count(), &find)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_keeps_everything_with_its_picture() {
        let answer = r#"{"type":"aa{sv}","data":[[{"app-name":{"type":"s","data":"Mail"},
            "app-icon":{"type":"s","data":""},"category":{"type":"s","data":"email"},
            "desktop-entry":{"type":"s","data":"org.a.Mail"},"summary":{"type":"s","data":"-x"},
            "body":{"type":"s","data":"<b>a</b> &amp; b"},"id":{"type":"u","data":4},
            "urgency":{"type":"y","data":2},"actions":{"type":"a{ss}","data":{"default":"Open"}}}]]}"#;
        let messages = read(answer.as_bytes());
        let new = dressed(&messages[0], "/a.png", true);
        assert_eq!((new.program, new.replaces, new.icon), ("Mail", 4, "/a.png"));
        assert_eq!((new.title, new.text), ("-x", "<b>a</b> &amp; b"));
        assert_eq!((new.actions, new.urgency), (vec![("default", "Open")], 2));
        assert_eq!((new.category, new.entry, new.stays), ("email", "org.a.Mail", true));
        assert!(read(b"").is_empty() && read(b"[]").is_empty() && read(br#"{"data":[]}"#).is_empty());
    }

    #[test]
    fn a_name_is_no_way_out_of_the_folders() {
        assert!(named("", &KNOWN).is_none() && named("../../a", &KNOWN).is_none());
        assert_eq!(file("file:///a%20b.png"), Some(PathBuf::from("/a b.png")));
        assert_eq!([file("firefox"), file("")], [None, None]);
    }
}
