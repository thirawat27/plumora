//! What an extension says: one object of JSON in each line. Whatever is wrong in it is left out, and all of it
//! has limits, so that nothing here can become large.

use serde_json::Value;

/// The longest line, in bytes.
pub const LINE: usize = 256 << 10;
/// What one view can hold, with everything that is in its lists.
const ROWS: usize = 200;
const BUTTONS: usize = 6;
const CHOICES: usize = 40;
const RESULTS: usize = 5;
const SHORT: usize = 200;
const LONG: usize = 4000;
/// All long texts of a view together. Each letter is laid out again whenever something is said.
const LETTERS: usize = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// The first line: which version of all this it speaks.
    Hello(u64),
    /// Nothing takes it away again.
    Bar(Option<Sign>),
    Tile(Option<Sign>),
    View(Board),
    Desktop(Option<Board>),
    /// What it has found for the question with this number.
    Results(u64, Vec<Found>),
    Message(String, String),
    Copy(String),
    /// An address in the web.
    Open(String),
    /// A program that is installed, by the name of its file.
    Start(String),
    /// Its own view goes away.
    Close,
    /// A line that is no JSON, or no object with a type.
    Nonsense,
    /// Something of a later version.
    Unknown,
}

/// Something small, on the bar or as a switch in the panel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sign {
    pub icon: String,
    pub text: String,
    /// The state below the name of a switch.
    pub state: String,
    pub hint: String,
    pub number: Option<u32>,
    pub progress: Option<f32>,
    pub on: bool,
}

/// Rows in a view of its own, or on the desktop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Title(String),
    Text(String, Ink, bool),
    /// Something large in the middle, such as a temperature.
    Value {
        icon: String,
        text: String,
        note: String,
    },
    /// A line with a sign, two texts and what stands at its end. With an identifier it can be clicked.
    Item {
        id: String,
        icon: String,
        title: String,
        text: String,
        end: String,
        on: bool,
    },
    Buttons(Vec<Button>),
    Switch {
        id: String,
        text: String,
        on: bool,
    },
    Slider {
        id: String,
        text: String,
        least: f64,
        most: f64,
        value: f64,
    },
    Choice {
        id: String,
        text: String,
        choices: Vec<(String, String)>,
        value: String,
    },
    Field {
        id: String,
        hint: String,
        value: String,
    },
    /// A file of the extension, and how high it is shown.
    Picture {
        file: String,
        height: f32,
    },
    Progress {
        text: String,
        value: f32,
    },
    Divider,
    /// Rows on a ground of their own.
    List(Vec<Row>),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Ink {
    #[default]
    Usual,
    Quiet,
    Accent,
    Danger,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: String,
    pub icon: String,
    pub text: String,
    pub strong: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: String,
    pub icon: String,
    pub title: String,
    pub text: String,
}

/// A text without what could break the line, hide something or turn its direction.
pub fn clean(text: &str, most: usize) -> String {
    let is_odd = |letter: char| {
        letter.is_control()
            || matches!(letter, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}' | '\u{feff}')
    };
    let mut clean = String::new();
    // Not more is looked at than is needed.
    for letter in text.chars().take(most * 2) {
        if !is_odd(letter) {
            clean.push(letter);
        } else if matches!(letter, '\n' | '\t') && !clean.ends_with(' ') {
            clean.push(' ');
        }
    }
    clean.chars().take(most).collect::<String>().trim().to_string()
}

/// The same with its lines.
fn clean_lines(text: &str) -> String {
    let lines = text.split('\n').take(200).map(|line| clean(line, LONG));
    let text = lines.collect::<Vec<_>>().join("\n");
    text.chars().take(LONG).collect::<String>().trim_end().to_string()
}

/// The name of a sign or of a file.
pub fn clean_name(value: &Value) -> String {
    let name = value.as_str().filter(|name| name.len() <= SHORT && !name.contains(char::is_control));
    name.unwrap_or_default().to_string()
}

pub fn is_address(address: &str) -> bool {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"));
    let is_plain =
        |letter: char| letter.is_ascii_graphic() && !matches!(letter, '"' | '\'' | '<' | '>' | '\\');
    address.len() <= 2000 && rest.is_some_and(|rest| !rest.is_empty() && rest.chars().all(is_plain))
}

fn short(value: &Value) -> String {
    match value {
        // Many languages write a number where a text is meant.
        Value::Number(number) => clean(&number.to_string(), 40),
        other => clean(other.as_str().unwrap_or_default(), SHORT),
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite() && number.abs() < 1e12)
}

fn part(value: &Value) -> Option<f32> {
    number(value).map(|value| value.clamp(0.0, 1.0) as f32)
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

impl Said {
    pub fn read(line: &[u8]) -> Self {
        let Ok(all) = serde_json::from_slice::<Value>(line) else { return Self::Nonsense };
        let Some(kind) = all["type"].as_str() else {
            return all["plumora"].as_u64().map_or(Self::Nonsense, Self::Hello);
        };
        let is_shown = all["hidden"] != true;
        match kind {
            "bar" => Self::Bar(is_shown.then(|| sign(&all))),
            "tile" => Self::Tile(is_shown.then(|| sign(&all))),
            "view" => Self::View(board(&all)),
            "desktop" => Self::Desktop(is_shown.then(|| board(&all))),
            "results" => Self::Results(
                all["number"].as_u64().unwrap_or(0),
                list(&all["results"]).filter_map(found).take(RESULTS).collect(),
            ),
            "message" => Self::Message(short(&all["title"]), short(&all["text"])),
            "copy" => Self::Copy(clean_lines(all["text"].as_str().unwrap_or_default())),
            "open" => match all["address"].as_str().filter(|address| is_address(address)) {
                Some(address) => Self::Open(address.to_string()),
                None => Self::Unknown,
            },
            "start" => Self::Start(clean_name(&all["program"])),
            "close" => Self::Close,
            _ => Self::Unknown,
        }
    }
}

fn sign(all: &Value) -> Sign {
    Sign {
        icon: clean_name(&all["icon"]),
        text: short(&all["text"]),
        state: short(&all["state"]),
        hint: short(&all["hint"]),
        number: number(&all["number"]).map(|number| number.clamp(0.0, 9999.0) as u32),
        progress: part(&all["progress"]),
        on: all["on"] == true,
    }
}

fn found(all: &Value) -> Option<Found> {
    let (id, title) = (clean_name(&all["id"]), short(&all["title"]));
    let (icon, text) = (clean_name(&all["icon"]), short(&all["text"]));
    (!title.is_empty()).then_some(Found { id, icon, title, text })
}

fn board(all: &Value) -> Board {
    let (mut left, mut letters) = (ROWS, LETTERS);
    let mut rows = rows(&all["rows"], &mut left, true);
    shorten(&mut rows, &mut letters);
    Board { title: short(&all["title"]), rows }
}

/// Cuts the texts where all letters are used up.
fn shorten(rows: &mut [Row], left: &mut usize) {
    for row in rows {
        match row {
            Row::Text(text, ..) => {
                if let Some((end, _)) = text.char_indices().nth(*left) {
                    text.truncate(end);
                }
                *left -= text.chars().count();
            }
            Row::List(rows) => shorten(rows, left),
            _ => {}
        }
    }
}

fn rows(all: &Value, left: &mut usize, can_have_lists: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    for one in list(all) {
        if *left == 0 {
            break;
        }
        *left -= 1;
        let row = if one["type"] == "list" && can_have_lists {
            Some(Row::List(self::rows(&one["rows"], left, false)))
        } else {
            row(one)
        };
        rows.extend(row);
    }
    rows
}

fn row(one: &Value) -> Option<Row> {
    let (id, icon, text) = (clean_name(&one["id"]), clean_name(&one["icon"]), short(&one["text"]));
    Some(match one["type"].as_str()? {
        "title" => Row::Title(text),
        "text" => {
            let ink = match one["color"].as_str() {
                Some("quiet") => Ink::Quiet,
                Some("accent") => Ink::Accent,
                Some("danger") => Ink::Danger,
                _ => Ink::Usual,
            };
            Row::Text(clean_lines(one["text"].as_str().unwrap_or_default()), ink, one["bold"] == true)
        }
        "value" => Row::Value { icon, text, note: short(&one["note"]) },
        "item" => {
            let (title, end) = (short(&one["title"]), short(&one["end"]));
            Row::Item { id, icon, title, text, end, on: one["on"] == true }
        }
        "button" => Row::Buttons(vec![button(one)]),
        "buttons" => Row::Buttons(list(&one["buttons"]).map(button).take(BUTTONS).collect()),
        "switch" => Row::Switch { id, text, on: one["on"] == true },
        "slider" => {
            let (least, most) = (number(&one["least"]).unwrap_or(0.0), number(&one["most"]).unwrap_or(1.0));
            if least >= most {
                return None;
            }
            let value = number(&one["value"]).unwrap_or(least).clamp(least, most);
            Row::Slider { id, text, least, most, value }
        }
        "choice" => {
            let choice = |one: &Value| {
                let (value, label) = (clean_name(&one["value"]), short(&one["label"]));
                (value.clone(), if label.is_empty() { value } else { label })
            };
            let choices = list(&one["choices"]).map(choice).take(CHOICES).collect();
            Row::Choice { id, text, choices, value: clean_name(&one["value"]) }
        }
        "field" => Row::Field { id, hint: short(&one["hint"]), value: short(&one["value"]) },
        "picture" => {
            let height = number(&one["height"]).unwrap_or(120.0).clamp(16.0, 400.0) as f32;
            Row::Picture { file: clean_name(&one["file"]), height }
        }
        "progress" => Row::Progress { text, value: part(&one["value"])? },
        "divider" => Row::Divider,
        _ => return None,
    })
}

fn button(one: &Value) -> Button {
    let (id, icon) = (clean_name(&one["id"]), clean_name(&one["icon"]));
    Button { id, icon, text: short(&one["text"]), strong: one["strong"] == true }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Said {
        Said::read(line.as_bytes())
    }

    #[test]
    fn what_is_said_is_understood() {
        assert_eq!(read(r#"{"plumora": 1, "later": 2}"#), Said::Hello(1));
        let Said::Bar(Some(sign)) =
            read(r#"{"type":"bar","icon":"sun","text":21,"progress":3,"number":-4,"later":[]}"#)
        else {
            panic!()
        };
        assert_eq!((sign.icon.as_str(), sign.text.as_str()), ("sun", "21"));
        assert_eq!((sign.progress, sign.number), (Some(1.0), Some(0)));
        assert_eq!(read(r#"{"type":"bar","hidden":true}"#), Said::Bar(None));
        let Said::View(board) = read(
            r#"{"type":"view","title":"A","rows":[{"type":"text","text":"a\nb"},{"type":"hologram"},7,
            {"type":"list","rows":[{"type":"item","title":"x"},{"type":"list","rows":[]}]},
            {"type":"slider","id":"s","least":5,"most":5},{"type":"slider","id":"s","value":9e99}]}"#,
        ) else {
            panic!()
        };
        // What a later version knows is left out, and so is a list in a list.
        assert_eq!(board.rows.len(), 3);
        assert_eq!(board.rows[0], Row::Text("a\nb".to_string(), Ink::Usual, false));
        assert!(matches!(&board.rows[1], Row::List(rows) if rows.len() == 1));
        assert!(matches!(board.rows[2], Row::Slider { value: 0.0, .. }));
    }

    #[test]
    fn nonsense_is_known() {
        for line in
            ["", "{", "hello", "[]", "3", "null", r#"{"type":7}"#, r#"{"a":1}"#, "\u{0}", "{\"type\":\"bar\""]
        {
            assert_eq!(read(line), Said::Nonsense, "{line}");
        }
        assert_eq!(Said::read(&[0xff, 0xfe, b'{']), Said::Nonsense);
        assert_eq!(Said::read("[".repeat(LINE).as_bytes()), Said::Nonsense);
        assert_eq!(read(r#"{"type":"fly"}"#), Said::Unknown);
        for kind in ["bar", "tile", "view", "desktop", "results", "message", "copy", "open", "start"] {
            for value in ["null", "7", "[]", "{}", "\"x\"", "[[[]]]", "true"] {
                let names = ["icon", "text", "rows", "results", "address", "program", "number", "title"];
                let rest: String = names.map(|name| format!(",\"{name}\":{value}")).concat();
                assert_ne!(read(&format!("{{\"type\":\"{kind}\"{rest}}}")), Said::Nonsense);
            }
        }
    }

    #[test]
    fn nothing_becomes_large() {
        let row = r#"{"type":"divider"},"#.repeat(10_000);
        let Said::View(board) = read(&format!("{{\"type\":\"view\",\"rows\":[{}7]}}", row)) else { panic!() };
        assert_eq!(board.rows.len(), ROWS);
        let lists = r#"{"type":"list","rows":[{"type":"divider"},{"type":"divider"}]},"#.repeat(1000);
        let Said::View(board) = read(&format!("{{\"type\":\"view\",\"rows\":[{}7]}}", lists)) else {
            panic!()
        };
        let count = |row: &Row| if let Row::List(rows) = row { 1 + rows.len() } else { 1 };
        assert!(board.rows.iter().map(count).sum::<usize>() <= ROWS);
        let text = format!(r#"{{"type":"text","text":"{}"}},"#, "ก".repeat(3000)).repeat(4);
        let lists = format!(r#"{{"type":"list","rows":[{text}7]}},"#).repeat(5);
        let Said::View(board) = read(&format!("{{\"type\":\"view\",\"rows\":[{lists}7]}}")) else { panic!() };
        let letters = |row: &Row| if let Row::Text(text, ..) = row { text.chars().count() } else { 0 };
        let inner = |row: &Row| if let Row::List(rows) = row { rows.iter().map(letters).sum() } else { 0 };
        assert_eq!(board.rows.iter().map(inner).sum::<usize>(), LETTERS);
        let text = "x".repeat(100_000);
        let Said::Bar(Some(sign)) = read(&format!("{{\"type\":\"bar\",\"text\":\"{text}\"}}")) else {
            panic!()
        };
        assert_eq!(sign.text.len(), SHORT);
    }

    #[test]
    fn a_text_hides_nothing() {
        assert_eq!(clean(" a\u{202e}b\n\tc\u{7} ", 99), "ab c");
        assert_eq!(clean("สวัสดี", 3), "สวั");
        assert!(is_address("https://example.org/a?b=c") && !is_address("file:///etc/passwd"));
        for address in ["javascript:alert(1)", "https://", "https://a b", "--help", "https://a\"b"] {
            assert!(!is_address(address), "{address}");
        }
    }
}
