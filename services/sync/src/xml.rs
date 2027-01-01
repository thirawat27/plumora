//! The answers of a server, as a tree.

use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

/// Deeper ones say nothing that we ask for.
const DEEPEST: usize = 40;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    /// Such as `DAV:`, and the name without what stands before the colon.
    pub space: String,
    pub name: String,
    pub text: String,
    /// What the calendars of `supported-calendar-component-set` are called.
    pub about: String,
    pub parts: Vec<Node>,
}

pub const DAV: &str = "DAV:";
pub const CAL: &str = "urn:ietf:params:xml:ns:caldav";
pub const SERVER: &str = "http://calendarserver.org/ns/";

impl Node {
    pub fn is(&self, space: &str, name: &str) -> bool {
        self.space == space && self.name == name
    }

    pub fn all<'a>(&'a self, space: &'a str, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.parts.iter().filter(move |part| part.is(space, name))
    }

    pub fn one(&self, space: &str, name: &str) -> Option<&Self> {
        self.parts.iter().find(|part| part.is(space, name))
    }

    /// Anywhere below.
    pub fn has(&self, space: &str, name: &str) -> bool {
        self.parts.iter().any(|part| part.is(space, name) || part.has(space, name))
    }
}

pub fn read(bytes: &[u8]) -> Result<Node, String> {
    let wrong = |error: &dyn std::fmt::Display| format!("the server answers in a way that nobody can read: {error}");
    let mut reader = NsReader::from_reader(bytes);
    let mut open = vec![Node::default()];
    loop {
        let (space, event) = reader.read_resolved_event().map_err(|error| wrong(&error))?;
        match event {
            Event::Start(ref start) | Event::Empty(ref start) => {
                let space = match space {
                    ResolveResult::Bound(space) => String::from_utf8_lossy(space.as_ref()).into_owned(),
                    _ => String::new(),
                };
                let name = String::from_utf8_lossy(start.local_name().as_ref()).into_owned();
                let about = start.try_get_attribute("name").ok().flatten();
                let about = about.map(|about| String::from_utf8_lossy(&about.value).into_owned()).unwrap_or_default();
                let node = Node { space, name, about, ..Node::default() };
                if matches!(event, Event::Empty(_)) {
                    open.last_mut().expect("the root stays").parts.push(node);
                } else if open.len() > DEEPEST {
                    return Err(wrong(&"it is too deep"));
                } else {
                    open.push(node);
                }
            }
            Event::End(_) => {
                let done = open.pop().expect("the reader counts the ends");
                open.last_mut().ok_or_else(|| wrong(&"it ends too often"))?.parts.push(done);
            }
            Event::Text(text) => {
                let text = text.decode().map_err(|error| wrong(&error))?;
                open.last_mut().expect("the root stays").text.push_str(&text);
            }
            Event::CData(text) => {
                let text = text.decode().map_err(|error| wrong(&error))?;
                open.last_mut().expect("the root stays").text.push_str(&text);
            }
            Event::GeneralRef(sign) => {
                let name = sign.decode().map_err(|error| wrong(&error))?;
                let known = sign.resolve_char_ref().ok().flatten().or(match &*name {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => None,
                });
                open.last_mut().expect("the root stays").text.extend(known);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let root = open.pop().filter(|_| open.is_empty()).ok_or_else(|| wrong(&"it ends too soon"))?;
    root.parts.into_iter().next().ok_or_else(|| wrong(&"it is empty"))
}

pub fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::{CAL, DAV, read};

    #[test]
    fn the_same_is_read_whatever_the_names_of_the_spaces_are() {
        let text = br#"<?xml version="1.0"?><d:a xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
            <d:href>/x&amp;y&#x41;/</d:href><c:data><![CDATA[a<b]]></c:data><c:comp name="VEVENT"/></d:a>"#;
        let root = read(text).unwrap();
        assert!(root.is(DAV, "a") && root.has(CAL, "comp"));
        assert_eq!(root.one(DAV, "href").unwrap().text, "/x&yA/");
        assert_eq!(root.one(CAL, "data").unwrap().text, "a<b");
        assert_eq!(root.one(CAL, "comp").unwrap().about, "VEVENT");
        let other = read(br#"<a xmlns="DAV:"><href>/</href></a>"#).unwrap();
        assert_eq!(other.one(DAV, "href").unwrap().text, "/");
    }

    #[test]
    fn what_is_broken_is_an_error() {
        for wrong in ["", "no", "<a>", "<a></b>", &"<a>".repeat(100)] {
            assert!(read(wrong.as_bytes()).is_err(), "{wrong}");
        }
    }
}
