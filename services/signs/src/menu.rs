//! The menus of signs, which their programs describe on the bus.

use plumora_link::{Drawn, Line, Mark};
use zbus::message::Flags;
use zbus::{Connection, Message, Structure, Variant};

use crate::calls::{self, LONGEST};
use crate::texts::label;

pub const NAME: &str = "com.canonical.dbusmenu";

/// Nobody reads more lines than these.
const MOST: usize = 1000;
const DEEPEST: usize = 6;

/// Where a menu is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub owner: String,
    pub path: String,
}

/// All lines of a menu, or nothing if the program does not answer. `opens` is the line whose menu somebody opens, and 0
/// is the menu itself.
pub async fn ask(connection: &Connection, place: &Place, opens: Option<i32>) -> Option<Vec<Line>> {
    let (owner, path) = (Some(place.owner.as_str()), place.path.as_str());
    // Some fill it only now. Not all know the question.
    if let Some(line) = opens
        && let Err(error) = connection.call_method(owner, path, Some(NAME), "AboutToShow", &(line,)).await
        && !calls::is_refused(&error)
    {
        return None;
    }
    let all: &[&str] = &[];
    let answer = connection.call_method(owner, path, Some(NAME), "GetLayout", &(0_i32, -1_i32, all)).await.ok()?;
    let body = answer.body();
    if body.len() > LONGEST {
        return None;
    }
    let answer: Structure<'_> = body.deserialize().ok()?;
    // The number of the last change comes first.
    let [_, menu] = answer.fields() else { return None };
    Some(line(menu, DEEPEST, &mut { MOST })?.0.lines)
}

/// A line with all that is behind it, and whether it is seen.
fn line(value: &Variant<'_>, deepest: usize, left: &mut usize) -> Option<(Line, bool)> {
    let value = if let Variant::Variant(inner) = value { inner } else { value };
    let Variant::Structure(parts) = value else { return None };
    let [Variant::I32(number), Variant::Dict(about), Variant::Array(behind)] = parts.fields() else { return None };
    let mut line = Line { number: *number, ..Line::default() };
    let (mut is_seen, mut is_border, mut is_on) = (true, false, false);
    let mut icon = Drawn::default();
    for (name, value) in about.iter() {
        let Variant::Str(name) = name else { continue };
        let value = if let Variant::Variant(inner) = value { inner } else { value };
        match (name.as_str(), value) {
            ("type", Variant::Str(kind)) => is_border = kind.as_str() == "separator",
            ("label", Variant::Str(text)) => line.text = label(text.as_str()),
            ("enabled", Variant::Bool(is)) => line.is_off = !is,
            ("visible", Variant::Bool(is)) => is_seen = *is,
            ("children-display", Variant::Str(kind)) => line.opens = kind.as_str() == "submenu",
            ("icon-name", Variant::Str(name)) if name.len() <= 1000 => icon.name = name.as_str().to_string(),
            ("toggle-type", Variant::Str(kind)) => {
                line.mark = match kind.as_str() {
                    "checkmark" => Some(Mark::Check(false)),
                    "radio" => Some(Mark::Radio(false)),
                    _ => None,
                };
            }
            ("toggle-state", Variant::I32(state)) => is_on = *state == 1,
            _ => {}
        }
    }
    line.mark = line.mark.map(|mark| match mark {
        Mark::Check(_) => Mark::Check(is_on),
        Mark::Radio(_) => Mark::Radio(is_on),
    });
    line.icon = Some(icon).filter(|icon| !icon.is_empty());
    if is_border {
        line.text.clear();
    } else if line.text.is_empty() {
        // Nobody could say what it does. The menu itself has no text either, and nobody sees that.
        is_seen = false;
    }
    if deepest > 0 {
        for one in behind.iter() {
            if *left == 0 {
                break;
            }
            *left -= 1;
            if let Some((one, true)) = self::line(one, deepest - 1, left) {
                line.lines.push(one);
            }
        }
    }
    line.lines = tidy(line.lines);
    Some((line, is_seen))
}

/// Lines between groups stand neither at an end nor side by side.
fn tidy(lines: Vec<Line>) -> Vec<Line> {
    let mut tidy: Vec<Line> = Vec::new();
    for line in lines {
        if !line.text.is_empty() || tidy.last().is_some_and(|last| !last.text.is_empty()) {
            tidy.push(line);
        }
    }
    tidy.pop_if(|last| last.text.is_empty());
    tidy
}

/// Says that something was done with a line: `opened`, `closed` or `clicked`.
pub fn event(place: &Place, line: i32, what: &str) -> zbus::Result<Message> {
    Message::method_call(place.path.as_str(), "Event")
        .destination(place.owner.as_str())
        .interface(NAME)
        .with_flags(Flags::NO_REPLY_EXPECTED)
        .build(&(line, what, Variant::new(0_i32), 0_u32))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use plumora_link::Mark;
    use zbus::Variant;

    use super::{DEEPEST, line};

    type About = HashMap<&'static str, Variant<'static>>;

    fn made(
        number: i32,
        about: Vec<(&'static str, Variant<'static>)>,
        behind: Vec<Variant<'static>>,
    ) -> Variant<'static> {
        Variant::new((number, about.into_iter().collect::<About>(), behind))
    }

    #[test]
    fn a_menu_is_read_with_all_that_is_behind_it() {
        let border = |number| made(number, vec![("type", Variant::new("separator"))], Vec::new());
        let text = |text: &'static str| ("label", Variant::new(text));
        let check = vec![text("_On"), ("toggle-state", Variant::new(1)), ("toggle-type", Variant::new("checkmark"))];
        let more = vec![text("More"), ("children-display", Variant::new("submenu")), ("enabled", Variant::new(false))];
        let hidden = vec![text("Hidden"), ("visible", Variant::new(false))];
        let menu = made(
            0,
            Vec::new(),
            vec![
                border(1),
                made(2, check, Vec::new()),
                border(3),
                border(4),
                made(5, more, vec![made(6, vec![text("Behind")], Vec::new())]),
                made(7, hidden, Vec::new()),
                made(8, Vec::new(), Vec::new()),
                border(9),
            ],
        );
        let (menu, _) = line(&menu, DEEPEST, &mut 100).unwrap();
        let told: Vec<(i32, &str)> = menu.lines.iter().map(|line| (line.number, line.text.as_str())).collect();
        assert_eq!(told, [(2, "On"), (3, ""), (5, "More")]);
        assert_eq!(menu.lines[0].mark, Some(Mark::Check(true)));
        assert!(menu.lines[2].is_off && menu.lines[2].opens && menu.lines[2].lines[0].text == "Behind");
    }

    #[test]
    fn a_menu_without_an_end_has_one() {
        let one = |number| made(number, vec![("label", Variant::new("x"))], Vec::new());
        let (menu, _) = line(&made(0, Vec::new(), (1..500).map(one).collect()), DEEPEST, &mut 100).unwrap();
        assert_eq!(menu.lines.len(), 100);
        let mut deep = one(1);
        for number in 2..20 {
            deep = made(number, vec![("label", Variant::new("x"))], vec![deep]);
        }
        let (mut line, _) = line(&deep, DEEPEST, &mut 100).unwrap();
        let mut count = 0;
        while let Some(next) = line.lines.pop() {
            (line, count) = (next, count + 1);
        }
        assert_eq!(count, DEEPEST);
        assert!(super::line(&Variant::new("nonsense"), 1, &mut 1).is_none());
    }
}
