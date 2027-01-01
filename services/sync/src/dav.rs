//! What CalDAV asks for: whose calendars there are, and what is in them.

use std::thread;

use crate::address::Address;
use crate::web::{Answer, Ask, Trouble, Web};
use crate::xml::{self, CAL, DAV, Node, SERVER};

/// So many events are fetched with one question.
const TOGETHER: usize = 50;
const MOST_CALENDARS: usize = 100;
/// The same as the calendar here reads.
const BIGGEST: usize = 1 << 20;
const MOST: usize = 20_000;

/// A calendar on the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    pub at: Address,
    pub name: String,
    pub can_write: bool,
}

/// An event there, and what this version of it is called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub at: Address,
    pub tag: String,
}

fn properties(wanted: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><d:propfind xmlns:d=\"{DAV}\" xmlns:c=\"{CAL}\" \
         xmlns:s=\"{SERVER}\"><d:prop>{wanted}</d:prop></d:propfind>"
    )
}

/// Each thing of the answer, with what is known of it.
fn told(
    web: &dyn Web,
    what: &'static str,
    at: &Address,
    deep: &str,
    body: &str,
) -> Result<Vec<(Address, Node)>, Trouble> {
    let heads = [("Content-Type", "application/xml; charset=utf-8"), ("Depth", deep)];
    let answer = web.ask(&Ask { what, at, heads: &heads, body: body.as_bytes() })?;
    if answer.code != 207 {
        return Err(refused(&answer));
    }
    let at = answer.at.as_ref().unwrap_or(at);
    let root = xml::read(&answer.body).map_err(Trouble::Other)?;
    let all = root.all(DAV, "response").filter_map(|response| {
        let place = at.join(&response.one(DAV, "href")?.text)?;
        let mut known = Node::default();
        let is_good = |part: &&Node| part.one(DAV, "status").is_none_or(|status| status.text.contains(" 200"));
        for prop in response.all(DAV, "propstat").filter(is_good).filter_map(|part| part.one(DAV, "prop")) {
            known.parts.extend(prop.parts.iter().cloned());
        }
        Some((place, known))
    });
    Ok(all.collect())
}

fn refused(answer: &Answer) -> Trouble {
    match answer.code {
        403 => Trouble::Other("the server does not allow it".into()),
        404 | 405 | 410 => Trouble::NoCalendars,
        429 | 502..=504 => Trouble::Away,
        code => Trouble::Other(format!("the server says {code}")),
    }
}

/// All calendars with events of somebody, wherever on the server somebody has begun to look.
pub fn calendars(web: &dyn Web, typed: &Address) -> Result<Vec<There>, Trouble> {
    let root = Address { host: typed.host.clone(), path: "/".into() };
    let known = Address { host: typed.host.clone(), path: "/.well-known/caldav".into() };
    let mut last = Trouble::NoCalendars;
    for from in [typed, &known, &root] {
        match homes(web, from) {
            Ok(homes) => {
                let mut all = Vec::new();
                for home in homes {
                    all.extend(in_home(web, &home)?);
                }
                if !all.is_empty() {
                    all.truncate(MOST_CALENDARS);
                    return Ok(all);
                }
            }
            Err(Trouble::Password) => return Err(Trouble::Password),
            Err(Trouble::Away) if from == typed => return Err(Trouble::Away),
            Err(Trouble::NoCalendars) => {}
            Err(other) => last = other,
        }
    }
    Err(last)
}

/// The usual names of a server next to an email address, the likeliest first.
const PLACES: [&str; 6] = ["", "caldav.", "dav.", "cloud.", "nextcloud.", "calendar."];

/// Where the calendars for this domain are. Who asks says nothing of themselves: no password goes to a server that
/// may be something else.
pub fn look_for(domain: &str, ask: impl Fn(&Ask) -> Result<Answer, Trouble> + Sync) -> Result<Address, Trouble> {
    let body = properties("<d:current-user-principal/>");
    let heads = [("Content-Type", "application/xml; charset=utf-8"), ("Depth", "0")];
    let look = |place: &&str| {
        let root = Address::typed(&format!("{place}{domain}")).map_err(Trouble::Other)?;
        let known = Address { path: "/.well-known/caldav".into(), ..root.clone() };
        match ask(&Ask { what: "PROPFIND", at: &known, heads: &heads, body: body.as_bytes() }) {
            Ok(Answer { code: 207, .. }) | Err(Trouble::Password) => Ok(root),
            Err(Trouble::Away) => Err(Trouble::Away),
            _ => Err(Trouble::NoCalendars),
        }
    };
    let found: Vec<_> = thread::scope(|scope| {
        let all: Vec<_> = PLACES.iter().map(|place| scope.spawn(move || look(place))).collect();
        all.into_iter().map(|one| one.join().unwrap_or(Err(Trouble::NoCalendars))).collect()
    });
    // Without the internet nobody answers at all.
    let why = if found.iter().all(|one| *one == Err(Trouble::Away)) { Trouble::Away } else { Trouble::NoCalendars };
    found.into_iter().find_map(Result::ok).ok_or(why)
}

/// Where the calendars of somebody are. It can be this place itself.
fn homes(web: &dyn Web, from: &Address) -> Result<Vec<Address>, Trouble> {
    let wanted = properties("<d:current-user-principal/><c:calendar-home-set/><d:resourcetype/>");
    let found = told(web, "PROPFIND", from, "0", &wanted)?;
    let (at, known) = found.first().ok_or(Trouble::NoCalendars)?;
    let links = |known: &Node, at: &Address| -> Vec<Address> {
        let set = known.one(CAL, "calendar-home-set");
        set.into_iter().flat_map(|set| set.all(DAV, "href")).filter_map(|link| at.join(&link.text)).collect()
    };
    let here = links(known, at);
    if !here.is_empty() {
        return Ok(here);
    }
    if known.one(DAV, "resourcetype").is_some_and(|kind| kind.has(CAL, "calendar")) {
        return Ok(vec![at.clone()]);
    }
    let person = known.one(DAV, "current-user-principal").and_then(|person| person.one(DAV, "href"));
    let person = person.and_then(|link| at.join(&link.text)).ok_or(Trouble::NoCalendars)?;
    let found = told(web, "PROPFIND", &person, "0", &properties("<c:calendar-home-set/>"))?;
    Ok(found.iter().flat_map(|(at, known)| links(known, at)).collect())
}

fn in_home(web: &dyn Web, home: &Address) -> Result<Vec<There>, Trouble> {
    let wanted =
        "<d:resourcetype/><d:displayname/><c:supported-calendar-component-set/><d:current-user-privilege-set/>";
    let found = told(web, "PROPFIND", home, "1", &properties(wanted))?;
    let calendars = found.into_iter().filter_map(|(at, known)| {
        // Lists of things to do are calendars as well, but hold no events.
        let holds = known.one(CAL, "supported-calendar-component-set");
        let has_events = holds.is_none_or(|set| {
            let mut all = set.all(CAL, "comp").peekable();
            all.peek().is_none() || all.any(|comp| comp.about.eq_ignore_ascii_case("VEVENT"))
        });
        let is_one = known.one(DAV, "resourcetype")?.has(CAL, "calendar") && has_events;
        let can = known.one(DAV, "current-user-privilege-set");
        let can_write =
            can.is_none_or(|can| ["all", "write", "write-content", "bind"].iter().any(|word| can.has(DAV, word)));
        let name = known.one(DAV, "displayname").map(|name| plumora_base::clean_to(&name.text, 60));
        let name = name.filter(|name| !name.is_empty()).unwrap_or_else(|| at.name());
        is_one.then_some(There { at, name, can_write })
    });
    Ok(calendars.collect())
}

/// A word that changes whenever something in the calendar does, if the server has one.
pub fn stand(web: &dyn Web, at: &Address) -> Result<String, Trouble> {
    let found = told(web, "PROPFIND", at, "0", &properties("<s:getctag/><d:sync-token/>"))?;
    let known = found.first().map(|(_, known)| known);
    let word = known.and_then(|known| known.one(SERVER, "getctag").or_else(|| known.one(DAV, "sync-token")));
    Ok(word.map(|word| word.text.trim().to_string()).unwrap_or_default())
}

pub fn items(web: &dyn Web, at: &Address) -> Result<Vec<Item>, Trouble> {
    let found = told(web, "PROPFIND", at, "1", &properties("<d:getetag/><d:resourcetype/>"))?;
    let items = found.into_iter().filter_map(|(place, known)| {
        let is_folder = known.one(DAV, "resourcetype").is_some_and(|kind| kind.has(DAV, "collection"));
        let tag = known.one(DAV, "getetag")?.text.trim().to_string();
        (!is_folder && place.path.trim_end_matches('/') != at.path.trim_end_matches('/'))
            .then_some(Item { at: place, tag })
    });
    let items: Vec<Item> = items.collect();
    if items.len() > MOST { Err(Trouble::Other(format!("there are more than {MOST} events"))) } else { Ok(items) }
}

/// What stands in these, with the names of the versions that they have by now. One that has gone meanwhile is left out.
pub fn fetch(web: &dyn Web, calendar: &Address, all: &[Address]) -> Result<Vec<(Item, Vec<u8>)>, Trouble> {
    let mut fetched = Vec::with_capacity(all.len());
    for some in all.chunks(TOGETHER) {
        let links: String = some.iter().map(|at| format!("<d:href>{}</d:href>", xml::escaped(&at.path))).collect();
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><c:calendar-multiget xmlns:d=\"{DAV}\" xmlns:c=\"{CAL}\">\
             <d:prop><d:getetag/><c:calendar-data/></d:prop>{links}</c:calendar-multiget>"
        );
        for (at, known) in told(web, "REPORT", calendar, "1", &body)? {
            let tag = known.one(DAV, "getetag").map(|tag| tag.text.trim().to_string()).unwrap_or_default();
            let Some(text) = known.one(CAL, "calendar-data").map(|data| data.text.as_bytes().to_vec()) else {
                continue;
            };
            if text.len() <= BIGGEST {
                fetched.push((Item { at, tag }, text));
            }
        }
    }
    Ok(fetched)
}

/// What came of a change.
#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    /// This version is there now. It has no name where the server has changed something itself.
    Done(String),
    /// Somebody else was faster, and nothing was done.
    Newer,
    /// The calendar can only be read.
    Refused,
}

/// Replaces only the version with this name, or nothing at all.
pub fn send(web: &dyn Web, at: &Address, only: Option<&str>, text: &[u8]) -> Result<Sent, Trouble> {
    let only = only.map_or(("If-None-Match", "*"), |tag| ("If-Match", tag));
    let heads = [("Content-Type", "text/calendar; charset=utf-8"), only];
    change(web, &Ask { what: "PUT", at, heads: &heads, body: text })
}

pub fn delete(web: &dyn Web, at: &Address, only: &str) -> Result<Sent, Trouble> {
    change(web, &Ask { what: "DELETE", at, heads: &[("If-Match", only)], body: &[] })
}

fn change(web: &dyn Web, ask: &Ask) -> Result<Sent, Trouble> {
    let answer = web.ask(ask)?;
    match answer.code {
        200..=299 => Ok(Sent::Done(answer.tag)),
        404 | 410 if ask.what == "DELETE" => Ok(Sent::Done(String::new())),
        // One that is gone cannot be replaced either.
        404 | 409 | 412 => Ok(Sent::Newer),
        403 | 405 => Ok(Sent::Refused),
        _ => Err(refused(&answer)),
    }
}
