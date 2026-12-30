//! A server that has the calendars of the person, such as Nextcloud. They are read from it as those from the net are,
//! and appointments can be added and changed there. Nothing is ever deleted on it.
//!
//! A change says which text it is made from. If somebody has written another one in the meantime, the server refuses
//! it, and the person chooses.

use super::dav::{self, Answer, Key, Node};
use super::ics::MOST_BYTES;
use super::store::{cache, mark_of};
use super::{Draft, Entry, hold_files, ics, keyring};
use crate::shell::{keep_secret, kept};
use crate::system::zone::Zone;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Error, Result};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use undora_shared::files::write_whole;

const FILE: &str = "calendar-server";
const MOST_CALENDARS: usize = 50;
const MOST_ITEMS: usize = 10_000;
/// How often a calendar is read when somebody else writes it down at the same time.
const MOST_TRIES: usize = 3;
/// So many texts are asked for at once.
const AT_ONCE: usize = 50;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calendar {
    pub address: String,
    pub name: String,
    pub can_write: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server {
    pub address: String,
    pub name: String,
    pub calendars: Vec<Calendar>,
    /// Where new ones go, if not into the file of this computer.
    pub target: Option<String>,
}

/// Where an appointment stands on the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub calendar: String,
    pub href: String,
}

/// What has become of a change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Done,
    /// Somebody else has changed it since it was read.
    ChangedElsewhere,
}

fn wrong(text: &str) -> Error {
    Error::other(text.to_string())
}

// ---- What is kept here

/// Nothing if there is none.
pub fn server() -> Option<Server> {
    read(&kept(FILE)?)
}

fn read(text: &str) -> Option<Server> {
    let mut server = Server::default();
    for line in text.lines() {
        let words: Vec<&str> = line.splitn(4, '\t').collect();
        match words[..] {
            ["address", address] if dav::is_address(address) => server.address = address.to_string(),
            ["name", name] => server.name = name.to_string(),
            ["target", target] => server.target = Some(target.to_string()),
            ["calendar", way, address, name] if dav::is_address(address) => server.calendars.push(Calendar {
                address: address.to_string(),
                name: name.to_string(),
                can_write: way == "write",
            }),
            _ => {}
        }
    }
    server.calendars.truncate(MOST_CALENDARS);
    let is_there =
        |target: &String| server.calendars.iter().any(|one| one.can_write && one.address == *target);
    server.target = server.target.take().filter(is_there);
    (!server.address.is_empty() && !server.name.is_empty()).then_some(server)
}

fn written(server: &Server) -> String {
    let mut text = format!("address\t{}\nname\t{}\n", server.address, server.name);
    if let Some(target) = &server.target {
        text += &format!("target\t{target}\n");
    }
    for one in &server.calendars {
        let way = if one.can_write { "write" } else { "read" };
        text += &format!("calendar\t{way}\t{}\t{}\n", one.address, one.name);
    }
    text
}

/// Where new appointments go from now on. `None` is this computer.
pub fn choose_target(target: Option<String>) {
    let _files = hold_files();
    if let Some(server) = server()
        && let Err(error) = keep_secret(FILE, &written(&Server { target, ..server }))
    {
        eprintln!("new appointments go where they went before: {error}");
    }
}

fn folder() -> Result<PathBuf> {
    Ok(cache().ok_or_else(|| wrong("there is no home"))?.join("server"))
}

/// The file with everything that a calendar of the server has.
pub fn file_of(calendar: &str) -> Option<PathBuf> {
    Some(folder().ok()?.join(format!("{}.json", mark_of(calendar))))
}

/// What of the server is in a file: where it stands there, its mark and its text.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub href: String,
    pub mark: String,
    pub text: String,
}

pub fn items(text: &[u8]) -> Vec<Item> {
    let all = serde_json::from_slice::<Value>(text).unwrap_or_else(|error| {
        eprintln!("a calendar of the server cannot be read here: {error}");
        Value::Null
    });
    let word = |item: &Value, index: usize| item.get(index)?.as_str().map(str::to_string);
    let item = |item: &Value| Some(Item { href: word(item, 0)?, mark: word(item, 1)?, text: word(item, 2)? });
    all.as_array().map_or(Vec::new(), |all| all.iter().filter_map(item).collect())
}

fn keep_items(calendar: &str, items: &[Item]) -> Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder()?)?;
    let file = file_of(calendar).ok_or_else(|| wrong("there is no home"))?;
    let (text, left_out) = packed(items);
    if left_out > 0 {
        eprintln!("a calendar of the server is too large: {left_out} of its appointments are left out");
    }
    write_whole(&file, text.as_bytes())?;
    // It is as new as now, also when nothing in it has changed.
    std::fs::File::options().append(true).open(file)?.set_modified(std::time::SystemTime::now())
}

/// The text of a file with as many of them as are read again, and how many do not fit. Half a file would have none.
fn packed(items: &[Item]) -> (String, usize) {
    let (mut text, mut left_out) = (String::from("["), 0);
    for item in items {
        let one = json!([item.href, item.mark, item.text]).to_string();
        // With the sign before it and that at the end.
        if text.len() + one.len() + 2 > MOST_BYTES {
            left_out += 1;
            continue;
        }
        if text.len() > 1 {
            text.push(',');
        }
        text += &one;
    }
    (text + "]", left_out)
}

/// By which somebody sees whether the file of a calendar was written anew.
fn state_of(calendar: &str) -> Option<(std::time::SystemTime, u64)> {
    let about = file_of(calendar)?.metadata().ok()?;
    Some((about.modified().ok()?, about.len()))
}

fn known_items(calendar: &str) -> Vec<Item> {
    file_of(calendar).and_then(|file| std::fs::read(file).ok()).map_or(Vec::new(), |text| items(&text))
}

// ---- The account

/// Finds the calendars of the person on a server, and keeps it. Nothing is kept of one that does not know them.
pub fn add(address: &str, name: &str, password: &str) -> Result<()> {
    let address = super::fetch::address(address).filter(|address| dav::is_address(address));
    let address = address.ok_or_else(|| wrong("this is no address"))?;
    let name = name.trim();
    if name.is_empty() || name.contains([':', '\t', '\n', '\r']) || password.contains(['\n', '\r', '\0']) {
        return Err(wrong("nobody has such a name or password"));
    }
    let key = Key { name: name.to_string(), password: password.to_string() };
    let calendars = find(&key, &address)?;
    if calendars.is_empty() {
        return Err(wrong("there is no calendar"));
    }
    keyring::keep(&address, name, password).map_err(Error::other)?;
    let server = Server { address, name: name.to_string(), calendars, target: None };
    {
        let _files = hold_files();
        keep_secret(FILE, &written(&server))?;
    }
    bring(&server, &key)
}

/// Forgets the server. What is on it stays.
pub fn remove() -> Result<()> {
    let Some(server) = server() else { return Ok(()) };
    if let Err(error) = keyring::forget(&server.address, &server.name) {
        eprintln!("the password stays in the keyring: {error}");
    }
    let _files = hold_files();
    keep_secret(FILE, "")?;
    for file in server.calendars.iter().filter_map(|one| file_of(&one.address)) {
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn key_of(server: &Server) -> Result<Key> {
    let password = keyring::password(&server.address, &server.name).map_err(Error::other)?;
    let password = password.ok_or_else(|| wrong("the keyring does not have the password"))?;
    Ok(Key { name: server.name.clone(), password })
}

const XML: &str = "Content-Type: application/xml; charset=utf-8";

fn look(key: &Key, method: &str, address: &str, depth: &str, body: &str) -> Result<(String, Node)> {
    let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{body}");
    let Answer { status, address, body } = dav::ask(key, method, address, &[XML, depth], Some(&body))?;
    if status != 207 {
        return Err(Error::other(format!("the server answers {status}")));
    }
    let root = dav::read(&body).ok_or_else(|| wrong("the server says something strange"))?;
    Ok((address, root))
}

const SPACES: &str = "xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"";

fn find(key: &Key, address: &str) -> Result<Vec<Calendar>> {
    let ask = format!(
        "<d:propfind {SPACES}><d:prop><d:current-user-principal/><c:calendar-home-set/><d:resourcetype/></d:prop></d:propfind>"
    );
    let place = |root: &Node, from: &str, name: &str| dav::join(from, root.address(name)?);
    let known = format!("https://{}/.well-known/caldav", super::fetch::host(address));
    let mut last = wrong("there is no calendar");
    // People type the name of the server, the address of its calendars, or that of one of them.
    for start in [address, &known] {
        let (from, root) = match look(key, "PROPFIND", start, "Depth: 0", &ask) {
            Ok(found) => found,
            Err(error) => {
                last = error;
                continue;
            }
        };
        let home = place(&root, &from, "calendar-home-set").or_else(|| {
            let person = place(&root, &from, "current-user-principal")?;
            let (from, root) = look(key, "PROPFIND", &person, "Depth: 0", &ask).ok()?;
            place(&root, &from, "calendar-home-set")
        });
        let Some(home) = home else { continue };
        return calendars_in(key, &home);
    }
    Err(last)
}

fn calendars_in(key: &Key, home: &str) -> Result<Vec<Calendar>> {
    let ask = format!(
        "<d:propfind {SPACES}><d:prop><d:resourcetype/><d:displayname/><c:supported-calendar-component-set/>\
         <d:current-user-privilege-set/></d:prop></d:propfind>"
    );
    let (from, root) = look(key, "PROPFIND", home, "Depth: 1", &ask)?;
    Ok(read_calendars(&from, &root))
}

fn read_calendars(from: &str, root: &Node) -> Vec<Calendar> {
    let one = |(href, found): (&str, Vec<&Node>)| {
        let find = |name: &str| found.iter().find_map(|part| part.find(name));
        find("resourcetype")?.all("calendar").next()?;
        // Lists of things to do are calendars too.
        let is_for_events = find("supported-calendar-component-set").is_none_or(|kinds| {
            kinds.all("comp").next().is_none() || kinds.all("comp").any(|kind| kind.about.contains("VEVENT"))
        });
        let can_write = find("current-user-privilege-set")
            .is_none_or(|all| ["all", "write", "write-content", "bind"].iter().any(|right| all.has(right)));
        let address = dav::join(from, href).filter(|_| is_for_events)?;
        let name = find("displayname").map_or(String::new(), |name| name.text.clone());
        let name: String = name.chars().filter(|letter| !letter.is_control()).take(100).collect();
        let last = address.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let name = if name.trim().is_empty() { last.to_string() } else { name.trim().to_string() };
        Some(Calendar { address, name, can_write })
    };
    dav::answers(root).into_iter().filter_map(one).take(MOST_CALENDARS).collect()
}

// ---- What is on it

/// Brings what is new on the server. The keyring is not opened for that.
pub fn renew() -> Result<()> {
    let Some(server) = server() else { return Ok(()) };
    let key = key_of(&server)?;
    bring(&server, &key)
}

fn bring(server: &Server, key: &Key) -> Result<()> {
    let mut wrong = None;
    for one in &server.calendars {
        // One that is gone does not keep the others back.
        if let Err(error) = bring_one(key, &one.address) {
            wrong = Some(error);
        }
    }
    wrong.map_or(Ok(()), Err)
}

fn bring_one(key: &Key, calendar: &str) -> Result<()> {
    for tries in 1.. {
        let before = state_of(calendar);
        let items = items_there(key, calendar)?;
        let _files = hold_files();
        if server().is_none_or(|server| server.calendars.iter().all(|one| one.address != calendar)) {
            // The person has removed the server meanwhile, and nothing of it is to stay here.
            return Ok(());
        }
        // Somebody else has read it at the same time, and can know something newer, such as what was sent just now.
        if tries >= MOST_TRIES || state_of(calendar) == before {
            return keep_items(calendar, &items);
        }
    }
    Ok(())
}

/// Everything that a calendar on the server has now. Only what is new comes over the net.
fn items_there(key: &Key, calendar: &str) -> Result<Vec<Item>> {
    let ask = format!(
        "<c:calendar-query {SPACES}><d:prop><d:getetag/></d:prop><c:filter><c:comp-filter name=\"VCALENDAR\">\
         <c:comp-filter name=\"VEVENT\"/></c:comp-filter></c:filter></c:calendar-query>"
    );
    let (_, root) = look(key, "REPORT", calendar, "Depth: 1", &ask)?;
    let there = marks(&root);
    let mut known: HashMap<String, Item> =
        known_items(calendar).into_iter().map(|item| (item.href.clone(), item)).collect();
    let mut items = Vec::new();
    let mut new = Vec::new();
    for (href, mark) in there.into_iter().take(MOST_ITEMS) {
        match known.remove(&href).filter(|item| item.mark == mark && !mark.is_empty()) {
            Some(item) => items.push(item),
            None => new.push(href),
        }
    }
    let mut size: usize = items.iter().map(|item: &Item| item.text.len()).sum();
    for some in new.chunks(AT_ONCE) {
        // More would not be kept.
        if size > MOST_BYTES {
            break;
        }
        let names: String = some.iter().map(|href| format!("<d:href>{}</d:href>", escaped(href))).collect();
        let ask = format!(
            "<c:calendar-multiget {SPACES}><d:prop><d:getetag/><c:calendar-data/></d:prop>{names}</c:calendar-multiget>"
        );
        let (_, root) = look(key, "REPORT", calendar, "Depth: 1", &ask)?;
        let new = texts(&root);
        size += new.iter().map(|item| item.text.len()).sum::<usize>();
        items.extend(new);
    }
    Ok(items)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A mark goes back to the server in a line of its own.
fn mark_in(found: &[&Node]) -> String {
    let mark = found.iter().find_map(|part| part.find("getetag")).map_or("", |mark| mark.text.trim());
    if mark.contains(char::is_control) || mark.len() > 500 { String::new() } else { mark.to_string() }
}

fn marks(root: &Node) -> Vec<(String, String)> {
    dav::answers(root).into_iter().map(|(href, found)| (href.to_string(), mark_in(&found))).collect()
}

fn texts(root: &Node) -> Vec<Item> {
    let one = |(href, found): (&str, Vec<&Node>)| {
        let text = found.iter().find_map(|part| part.find("calendar-data"))?.text.clone();
        Some(Item { href: href.to_string(), mark: mark_in(&found), text })
    };
    dav::answers(root).into_iter().filter_map(one).collect()
}

// ---- What the person writes

fn send(key: &Key, address: &str, condition: &str, text: &str) -> Result<Outcome> {
    let heads = ["Content-Type: text/calendar; charset=utf-8", condition];
    let answer = dav::ask(key, "PUT", address, &heads, Some(text))?;
    match answer.status {
        200..=299 => Ok(Outcome::Done),
        412 => Ok(Outcome::ChangedElsewhere),
        other => Err(Error::other(format!("the server answers {other}"))),
    }
}

/// Reads a calendar again after a change. If that does not work, it is done another time.
fn see_again(key: &Key, calendar: &str) {
    if let Err(error) = bring_one(key, calendar) {
        eprintln!("what was sent is seen later: {error}");
    }
}

pub fn add_to(calendar: &str, uid: &str, text: &str) -> Result<()> {
    let server = server().ok_or_else(|| wrong("there is no server"))?;
    let key = key_of(&server)?;
    let address = format!("{}/{uid}.ics", calendar.trim_end_matches('/'));
    match send(&key, &address, "If-None-Match: *", text)? {
        Outcome::Done => see_again(&key, calendar),
        Outcome::ChangedElsewhere => return Err(wrong("there is one with this name")),
    }
    Ok(())
}

/// Changes one that is on the server. With `anew` the person has seen that somebody else has changed it, and wants
/// this one: then the text that is there now becomes the ground for it.
pub fn change(source: &Source, before: &Entry, draft: &Draft, here: &Zone, anew: bool) -> Result<Outcome> {
    let server = server().ok_or_else(|| wrong("there is no server"))?;
    let key = key_of(&server)?;
    if anew {
        bring_one(&key, &source.calendar)?;
    }
    let item = known_items(&source.calendar).into_iter().find(|item| item.href == source.href);
    let item = item.filter(|item| !item.mark.is_empty()).ok_or_else(|| wrong("it is no longer there"))?;
    let text = ics::changed(&item.text, None, before, draft, here)
        .ok_or_else(|| wrong("it cannot be changed here"))?;
    let address = dav::join(&source.calendar, &source.href).ok_or_else(|| wrong("this is no address"))?;
    let outcome = send(&key, &address, &format!("If-Match: {}", item.mark), &text)?;
    if outcome == Outcome::Done {
        see_again(&key, &source.calendar);
    }
    Ok(outcome)
}

/// The person takes the one of somebody else.
pub fn take_other(source: &Source) -> Result<()> {
    let server = server().ok_or_else(|| wrong("there is no server"))?;
    bring_one(&key_of(&server)?, &source.calendar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_kept_without_its_password() {
        let calendar = |name: &str, can_write| Calendar {
            address: format!("https://a.example/{name}/"),
            name: name.to_string(),
            can_write,
        };
        let server = Server {
            address: "https://a.example/dav".into(),
            name: "me".into(),
            calendars: vec![calendar("work", true), calendar("holidays", false)],
            target: Some("https://a.example/work/".into()),
        };
        assert_eq!(read(&written(&server)), Some(server.clone()));
        // Into one that can only be read nothing goes, nor into one that is gone.
        for target in ["https://a.example/holidays/", "https://b.example/"] {
            let odd = Server { target: Some(target.into()), ..server.clone() };
            assert_eq!(read(&written(&odd)).unwrap().target, None);
        }
        assert_eq!(read(""), None);
        assert_eq!(read("address\tfile:///etc\nname\tme\n"), None);
    }

    #[test]
    fn only_calendars_with_appointments_count() {
        let one = |href: &str, kind: &str, comp: &str, right: &str| {
            format!(
                "<response><href>{href}</href><propstat><prop><resourcetype><collection/>{kind}</resourcetype>\
                 <displayname>{href}</displayname><c:supported-calendar-component-set><c:comp name=\"{comp}\"/>\
                 </c:supported-calendar-component-set><current-user-privilege-set><privilege>{right}</privilege>\
                 </current-user-privilege-set></prop><status>HTTP/1.1 200 OK</status></propstat></response>"
            )
        };
        let text = format!(
            "<multistatus>{}{}{}{}</multistatus>",
            one("/me/", "", "VEVENT", "<read/>"),
            one("/me/a/", "<c:calendar/>", "VEVENT", "<write/>"),
            one("/me/b/", "<c:calendar/>", "VTODO", "<write/>"),
            one("/me/c/", "<c:calendar/>", "VEVENT", "<read/>"),
        );
        let all = read_calendars("https://a.example/me/", &dav::read(text.as_bytes()).unwrap());
        let all: Vec<_> = all.iter().map(|one| (&one.address[..], one.can_write)).collect();
        assert_eq!(all, [("https://a.example/me/a/", true), ("https://a.example/me/c/", false)]);
    }

    #[test]
    fn what_was_read_is_read_again() {
        let item = Item { href: "/a".into(), mark: "\"1\"".into(), text: "BEGIN:VCALENDAR\r\n".into() };
        let text = json!([[item.href, item.mark, item.text], ["/broken"], 7]).to_string();
        assert_eq!(items(text.as_bytes()), [item]);
        assert!(items(b"nonsense").is_empty());
        assert_eq!(items(packed(&[]).0.as_bytes()), []);
        // A mark must not become another line of the question.
        let odd = dav::read(b"<p><getetag>\"a\"&#10;X: y</getetag></p>").unwrap();
        assert_eq!(mark_in(&[&odd]), "");
    }

    #[test]
    fn a_large_calendar_is_read_again_as_far_as_it_fits() {
        let item = |number: usize| Item {
            href: format!("/{number}"),
            mark: format!("\"{number}\""),
            text: "a\"\n".repeat(MOST_BYTES / 15),
        };
        let all: Vec<Item> = (0..5).map(item).collect();
        let (text, left_out) = packed(&all);
        // Each takes a third of the room, because `"` and the end of a line get a sign more. Its name takes room too.
        assert!(text.len() <= MOST_BYTES && left_out == 3, "{left_out}");
        assert_eq!(items(text.as_bytes()), all[..2]);
    }
}
