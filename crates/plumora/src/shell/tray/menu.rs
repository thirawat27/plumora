//! The menus of the signs, which their programs describe on the bus.

use super::icon::{self, Image};
use super::wire::{Reader, read};
use crate::dbus::{Connection, refusal};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zbus::Message;

const NAME: &str = "com.canonical.dbusmenu";

/// More lines than this are not shown. Nobody reads them.
const MOST: usize = 1000;
/// How long pictures are looked for before a menu opens without the rest of them.
const PATIENCE: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mark {
    #[default]
    None,
    Check(bool),
    /// One of several, of which one is on.
    Radio(bool),
}

/// A line of a menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub id: i32,
    pub label: String,
    /// The letter that chooses it, in lower case.
    pub key: Option<char>,
    /// Only a line between others.
    pub is_border: bool,
    pub is_off: bool,
    pub mark: Mark,
    pub icon: Option<Arc<Image>>,
    /// Whether another menu is behind it.
    pub has_more: bool,
}

/// What a line says, before pictures were looked for.
#[derive(Default)]
struct Raw {
    line: Line,
    is_hidden: bool,
    icon: String,
    picture: Vec<u8>,
}

/// The lines below one of a menu; 0 is the menu itself. Nothing means that the program does not answer.
pub fn ask(bus: &Connection, owner: &str, path: &str, parent: i32, opens: bool) -> Option<Vec<Line>> {
    // Some fill a menu only now, and then say that it has changed: whoever asks because of that must not begin
    // again. Not all know the question.
    if opens
        && let Err(error) = bus.call_method(Some(owner), path, Some(NAME), "AboutToShow", &(parent,))
        && refusal(&error).is_none()
    {
        return None;
    }
    let all: &[&str] = &[];
    let answer = bus.call_method(Some(owner), path, Some(NAME), "GetLayout", &(parent, 1, all)).ok()?;
    let raw = read(&answer, "u(ia{sv}av)", lines)?;
    let (start, mut known) = (Instant::now(), HashMap::new());
    let picture = |raw: Raw| {
        let mut line = raw.line;
        if start.elapsed() < PATIENCE {
            line.icon = if raw.picture.is_empty() {
                let find = || icon::named(&raw.icon, "").map(Arc::new);
                known.entry(raw.icon.clone()).or_insert_with(find).clone()
            } else {
                icon::from_png(&raw.picture).map(Arc::new)
            };
        }
        line
    };
    Some(tidy(raw.into_iter().map(picture).collect()))
}

fn lines(reader: &mut Reader) -> Option<Vec<Raw>> {
    // The number of the last change.
    reader.number()?;
    let mut lines = Vec::new();
    part(
        reader,
        |_, _, _| {},
        |reader| {
            let line = reader.any(|kind, reader| {
                if kind != "(ia{sv}av)" {
                    return None;
                }
                let mut raw = Raw::default();
                raw.line.id = part(reader, |name, kind, value| raw.take(name, kind, value), |_| Some(false))?;
                Some(raw)
            })?;
            lines.extend(line.filter(|raw| !raw.is_hidden));
            Some(lines.len() < MOST)
        },
    )?;
    Some(lines)
}

/// One line: its number, what is said about it, and what is below it.
fn part<'a>(
    reader: &mut Reader<'a>,
    about: impl FnMut(&'a str, &'a str, &mut Reader<'a>),
    below: impl FnMut(&mut Reader<'a>) -> Option<bool>,
) -> Option<i32> {
    reader.align(8)?;
    let id = reader.whole()?;
    reader.names(about)?;
    reader.list(1, below)?;
    Some(id)
}

impl Raw {
    fn take(&mut self, name: &str, kind: &str, value: &mut Reader) {
        let line = &mut self.line;
        match (name, kind) {
            ("type", "s") => line.is_border = value.text() == Some("separator"),
            ("label", "s") => (line.label, line.key) = label(value.text().unwrap_or_default()),
            ("enabled", "b") => line.is_off = value.number() == Some(0),
            ("visible", "b") => self.is_hidden = value.number() == Some(0),
            ("children-display", "s") => line.has_more = value.text() == Some("submenu"),
            ("icon-name", "s") => self.icon = value.text().unwrap_or_default().to_string(),
            ("icon-data", "ay") => self.picture = value.bytes().unwrap_or_default().to_vec(),
            ("toggle-type", "s") => {
                let is_on = matches!(line.mark, Mark::Check(true) | Mark::Radio(true));
                line.mark = match value.text() {
                    Some("checkmark") => Mark::Check(is_on),
                    Some("radio") => Mark::Radio(is_on),
                    _ => Mark::None,
                };
            }
            // It can come before the other, and mean nothing without it.
            ("toggle-state", "i") => {
                let is_on = value.whole() == Some(1);
                line.mark = match line.mark {
                    Mark::Radio(_) => Mark::Radio(is_on),
                    Mark::Check(_) => Mark::Check(is_on),
                    Mark::None if is_on => Mark::Check(true),
                    Mark::None => Mark::None,
                };
            }
            _ => {}
        }
    }
}

/// `_Quit` is Quit with the letter q, and `a__b` is `a_b`.
fn label(text: &str) -> (String, Option<char>) {
    let (mut plain, mut key) = (String::new(), None);
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '_' => match letters.next() {
                Some('_') => plain.push('_'),
                Some(next) => {
                    if key.is_none() && next.is_alphanumeric() {
                        key = next.to_lowercase().next();
                    }
                    plain.push(next);
                }
                None => {}
            },
            _ => plain.push(letter),
        }
    }
    (crate::shell::media::clean(&plain), key)
}

/// Lines between others stand neither at an end nor side by side. What has nothing to read is left out.
fn tidy(lines: Vec<Line>) -> Vec<Line> {
    let mut tidy: Vec<Line> = Vec::new();
    for line in lines {
        let is_wanted = if line.is_border {
            tidy.last().is_some_and(|last| !last.is_border)
        } else {
            !line.label.is_empty() || line.icon.is_some()
        };
        if is_wanted {
            tidy.push(line);
        }
    }
    tidy.pop_if(|last| last.is_border);
    tidy
}

/// Says that something was done with a line: `opened`, `closed` or `clicked`.
pub fn event(owner: &str, path: &str, id: i32, what: &str) -> Option<Message> {
    super::bus::quiet(owner, path, NAME, "Event")?.build(&(id, what, zbus::Variant::from(0_i32), 0_u32)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::Variant;
    use zbus::wire::StructureBuilder;

    fn line(id: i32, about: Vec<(&str, Variant<'static>)>, below: Vec<Variant<'static>>) -> Variant<'static> {
        let about: HashMap<String, Variant> =
            about.into_iter().map(|(name, value)| (name.to_string(), value)).collect();
        Variant::from(
            StructureBuilder::new().add_field(id).add_field(about).add_field(below).build().unwrap(),
        )
    }

    fn read_lines(below: Vec<Variant<'static>>) -> Option<Vec<Raw>> {
        let about: HashMap<String, Variant> =
            HashMap::from([("children-display".into(), Variant::from("submenu"))]);
        let message = Message::method_call("/", "A").build(&(7_u32, (0_i32, about, below))).unwrap();
        read(&message, "u(ia{sv}av)", lines)
    }

    #[test]
    fn a_menu_is_read() {
        let below = line(9, vec![("label", "deeper".into())], Vec::new());
        let lines = read_lines(vec![
            line(1, vec![("label", "_Quit".into()), ("enabled", false.into())], Vec::new()),
            line(2, vec![("label", "gone".into()), ("visible", false.into())], Vec::new()),
            line(3, vec![("type", "separator".into())], Vec::new()),
            line(4, vec![("label", "More".into()), ("children-display", "submenu".into())], vec![below]),
            line(5, vec![("toggle-type", "radio".into()), ("toggle-state", 1_i32.into())], Vec::new()),
            line(6, vec![("toggle-type", "checkmark".into()), ("toggle-state", 0_i32.into())], Vec::new()),
            line(7, vec![("toggle-state", (-1_i32).into())], Vec::new()),
        ])
        .unwrap();
        let lines: Vec<Line> = lines.into_iter().map(|raw| raw.line).collect();
        assert_eq!(lines.iter().map(|line| line.id).collect::<Vec<_>>(), [1, 3, 4, 5, 6, 7]);
        assert_eq!((lines[0].label.as_str(), lines[0].key, lines[0].is_off), ("Quit", Some('q'), true));
        assert!(lines[1].is_border && lines[2].has_more && !lines[0].has_more);
        assert_eq!(
            [3, 4, 5].map(|index| lines[index].mark),
            [Mark::Radio(true), Mark::Check(false), Mark::None]
        );
    }

    #[test]
    fn a_menu_with_nonsense_is_what_can_be_read_of_it() {
        let wrong =
            vec![("label", Variant::from(5_i32)), ("enabled", "no".into()), ("icon-data", "x".into())];
        let lines =
            read_lines(vec![Variant::from("x"), Variant::from(3_u8), line(1, wrong, Vec::new())]).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].line, Line { id: 1, ..Default::default() });
        let many = (0..5000).map(|id| line(id, Vec::new(), Vec::new())).collect();
        assert_eq!(read_lines(many).unwrap().len(), MOST);
    }

    #[test]
    fn a_letter_of_a_name_can_choose_it() {
        for (text, name, key) in [
            ("_Quit", "Quit", Some('q')),
            ("Save _As_x", "Save Asx", Some('a')),
            ("a__b", "a_b", None),
            ("end_", "end", None),
            ("เปิด_ก", "เปิดก", Some('ก')),
            ("", "", None),
        ] {
            assert_eq!(label(text), (name.to_string(), key), "{text}");
        }
    }

    #[test]
    fn borders_stand_between_lines() {
        let border = || Line { is_border: true, ..Default::default() };
        let named = |name: &str| Line { label: name.to_string(), ..Default::default() };
        let all = vec![border(), named("a"), border(), named(""), border(), named("b"), border()];
        assert_eq!(tidy(all), [named("a"), border(), named("b")]);
        assert!(tidy(vec![border(), border()]).is_empty());
    }
}
