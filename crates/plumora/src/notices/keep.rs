//! Keeps the messages while the desktop starts again, in the folder of the session, which is in memory and
//! which only the person can read.

use super::marks::{Look, Marked, Part};
use super::picture::Small;
use super::rules::Sender;
use super::store::{Message, Store};
use serde_json::{Value, json};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{Result, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("plumora-messages"))
}

/// Writes a file that nobody else can read, in one step.
fn write(folder: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    if !folder.is_dir() {
        DirBuilder::new().mode(0o700).create(folder)?;
    }
    let new = folder.join(format!(".{name}.new"));
    let mut file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new)?;
    file.write_all(bytes)?;
    fs::rename(&new, folder.join(name))
}

/// Whether the person wants to be left alone, for `plumora setting`.
pub fn kept_quiet() -> bool {
    folder().is_some_and(|folder| folder.join("quiet").exists())
}

pub fn keep_quiet(on: bool) {
    let Some(folder) = folder() else { return };
    let done = if on { write(&folder, "quiet", b"") } else { fs::remove_file(folder.join("quiet")) };
    if let Err(error) = done
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("the messages forget at the next start whether they wait: {error}");
    }
}

/// Writes all messages down. `bus` is the number of the bus, which is another one in the next session.
pub fn save(list: &[Arc<Message>], last_id: u32, bus: &str) {
    let Some(folder) = folder() else { return };
    let done = || -> Result<()> {
        // Each picture is written once.
        let pictures = || list.iter().filter_map(|message| message.picture.as_ref());
        let name = |picture: &Small| format!("picture-{}", picture.number);
        for picture in pictures().filter(|picture| !folder.join(name(picture)).exists()) {
            write(&folder, &name(picture), &picture.pixels)?;
        }
        let all: Vec<Value> = list.iter().map(|message| to_json(message)).collect();
        let all = json!({ "bus": bus, "last": last_id, "list": all });
        write(&folder, "list", all.to_string().as_bytes())?;
        let wanted: Vec<String> = pictures().map(|picture| name(picture)).collect();
        for file in fs::read_dir(&folder)?.flatten() {
            let file_name = file.file_name();
            let file_name = file_name.to_string_lossy();
            if file_name.starts_with("picture-") && !wanted.iter().any(|name| *name == file_name) {
                fs::remove_file(file.path())?;
            }
        }
        Ok(())
    };
    if let Err(error) = done() {
        eprintln!("the messages are not kept for the next start: {error}");
    }
}

/// Reads what the desktop before this one has kept. Returns the number of its bus.
pub fn load(store: &mut Store) -> String {
    store.is_quiet = kept_quiet();
    let Some(folder) = folder() else { return String::new() };
    let all: Value = fs::read(folder.join("list"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let read = |value: &Value| {
        let mut message = from_json(value)?;
        let picture = value["picture"].as_u64().map(|number| folder.join(format!("picture-{number}")));
        message.picture = picture.and_then(|file| fs::read(file).ok()).and_then(square).map(Arc::new);
        Some(message)
    };
    let list = all["list"].as_array().into_iter().flatten().filter_map(read).collect();
    store.put_back(list, all["last"].as_u64().unwrap_or_default() as u32);
    all["bus"].as_str().unwrap_or_default().to_string()
}

/// A picture is as wide as it is high.
fn square(pixels: Vec<u8>) -> Option<Small> {
    let side = (pixels.len() / 4).isqrt() as u32;
    (side > 0 && side as usize * side as usize * 4 == pixels.len()).then(|| Small::new(side, pixels))
}

fn to_json(message: &Message) -> Value {
    let look = |part: &Part| {
        let (kind, link) = match part.look {
            Look::Bold => ("b", 0),
            Look::Italic => ("i", 0),
            Look::Underlined => ("u", 0),
            Look::Link(link) => ("a", link),
        };
        json!([part.range.start, part.range.end, kind, link])
    };
    json!({
        "id": message.id, "picture": message.picture.as_ref().map(|picture| picture.number), "from": message.from, "program": message.program,
        "entry": message.entry, "key": message.sender.key, "name": message.sender.name,
        "logo": message.sender.logo, "title": message.title, "text": message.text.text,
        "parts": message.text.parts.iter().map(look).collect::<Vec<_>>(), "links": message.text.links,
        "actions": message.actions, "default": message.has_default, "icons": message.has_icons,
        "reply": message.reply, "urgency": message.urgency, "level": message.level, "stays": message.stays,
        "lasts": message.lasts.map(|time| time.as_millis() as u64), "icon": message.icon, "when": message.when,
        "open": message.is_open, "up": message.pops_up, "new": message.is_new, "passes": message.passes,
        "mark": message.mark, "icons-named": message.icons, "sound": message.sound, "silent": message.is_silent,
        "ready": message.is_ready, "undressed": message.is_undressed,
    })
}

fn from_json(value: &Value) -> Option<Message> {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_string();
    let is = |key: &str| value[key].as_bool().unwrap_or_default();
    let pair =
        |value: &Value| Some((value.get(0)?.as_str()?.to_string(), value.get(1)?.as_str()?.to_string()));
    let list = |key: &str| value[key].as_array().into_iter().flatten();
    let words = text("text");
    let links: Vec<String> = list("links").filter_map(|link| Some(link.as_str()?.to_string())).collect();
    let part = |part: &Value| {
        let range = part.get(0)?.as_u64()? as usize..part.get(1)?.as_u64()? as usize;
        let link = part.get(3)?.as_u64()? as usize;
        let look = match part.get(2)?.as_str()? {
            "b" => Look::Bold,
            "i" => Look::Italic,
            "u" => Look::Underlined,
            _ => Look::Link(Some(link).filter(|link| *link < links.len())?),
        };
        words.get(range.clone()).map(|_| Part { range, look })
    };
    let parts = list("parts").filter_map(part).collect();
    let logo = value["logo"].as_str().map(PathBuf::from);
    Some(Message {
        id: u32::try_from(value["id"].as_u64()?).ok().filter(|id| *id != 0)?,
        from: text("from"),
        program: text("program"),
        entry: text("entry"),
        sender: Sender { key: text("key"), name: text("name"), logo },
        title: text("title"),
        text: Marked { text: words.clone(), parts, links: links.clone() },
        actions: list("actions").filter_map(pair).collect(),
        has_default: is("default"),
        has_icons: is("icons"),
        reply: pair(&value["reply"]),
        urgency: value["urgency"].as_u64().unwrap_or(1).min(2) as u8,
        level: value["level"].as_u64().map(|level| level.min(100) as u8),
        stays: is("stays"),
        lasts: value["lasts"].as_u64().map(Duration::from_millis),
        icon: value["icon"].as_str().map(PathBuf::from),
        when: value["when"].as_u64().unwrap_or_default(),
        is_open: is("open"),
        pops_up: is("up"),
        is_new: is("new"),
        passes: is("passes"),
        mark: text("mark"),
        icons: pair(&value["icons-named"]).map_or_else(Default::default, |(file, icon)| [file, icon]),
        sound: text("sound"),
        is_silent: is("silent"),
        // One that nobody has looked at yet waits for that again: until then nobody knows whether it is wanted.
        is_ready: value["ready"].as_bool().unwrap_or(true),
        is_undressed: is("undressed"),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_comes_back_as_it_was() {
        let message = Message {
            id: 7,
            from: ":1.5".into(),
            program: "Mail".into(),
            sender: Sender { key: "mail".into(), name: "Mail".into(), logo: Some("/a.png".into()) },
            title: "สวัสดี".into(),
            text: super::super::marks::read("<b>a</b> <a href=\"https://a.org\">b</a>"),
            actions: vec![("later".into(), "Later".into())],
            reply: Some((String::new(), "Answer".into())),
            urgency: 2,
            level: Some(40),
            lasts: Some(Duration::from_secs(9)),
            when: 100,
            is_open: true,
            is_new: true,
            is_ready: true,
            // One about the volume takes the place of the last one, and goes when it was shown.
            passes: true,
            mark: "volume".into(),
            ..Default::default()
        };
        let back =
            |message: &Message| from_json(&serde_json::from_str(&to_json(message).to_string()).unwrap());
        assert_eq!(back(&message).unwrap(), message);
        let waits = Message {
            icons: ["/a.png".into(), "mail".into()],
            sound: "bell".into(),
            is_silent: true,
            is_ready: false,
            is_undressed: true,
            ..message
        };
        assert_eq!(back(&waits).unwrap(), waits);
        // A file that somebody has changed cannot end the desktop.
        let broken =
            r#"{"id":1,"text":"ก","parts":[[0,1,"b",0],[0,3,"a",9],[5,2,"i",0],"x"],"actions":[["a"],3]}"#;
        let message = from_json(&serde_json::from_str(broken).unwrap()).unwrap();
        assert!(message.text.parts.is_empty() && message.actions.is_empty());
        assert!(from_json(&json!({})).is_none() && from_json(&json!({ "id": 1_u64 << 40 })).is_none());
    }

    #[test]
    fn a_kept_picture_is_a_square() {
        assert_eq!(square(vec![0; 16]).map(|small| small.side), Some(2));
        assert!(square(vec![0; 20]).is_none() && square(Vec::new()).is_none());
    }
}
