//! The lines of an .ics file, as RFC 5545 has them. What nobody changes is written again as it was, byte for byte.

/// Parts lie in each other only two deep. Deeper ones are a mistake or worse.
const DEEPEST: usize = 6;
/// Longer lines are folded: so many bytes stand in one, with its end.
const FOLD: usize = 73;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// As it stands in the file, with its folds and its end.
    raw: Vec<u8>,
    /// In capital letters. Empty for what is no line of a calendar.
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

/// What stands between `BEGIN` and `END`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    begin: Vec<u8>,
    pub items: Vec<Item>,
    end: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Line(Line),
    Part(Part),
}

impl Line {
    /// One that is not in any file yet.
    pub fn new(name: &str, params: &[(&str, &str)], value: &str) -> Self {
        let mut text = name.to_string();
        for (name, value) in params {
            let value: String = value.chars().filter(|sign| *sign != '"' && !sign.is_control()).collect();
            let quote = if value.contains([':', ';', ',']) { "\"" } else { "" };
            text += &format!(";{name}={quote}{value}{quote}");
        }
        text.push(':');
        text.extend(value.chars().filter(|sign| !sign.is_control()));
        Self::read(folded(&text))
    }

    fn read(raw: Vec<u8>) -> Self {
        let text = unfolded(&raw);
        let text = text.trim_start_matches('\u{feff}');
        let end = text.find([':', ';']).unwrap_or(text.len());
        let nothing = |raw| Self { raw, name: String::new(), params: Vec::new(), value: String::new() };
        let name = text[..end].trim().to_ascii_uppercase();
        if name.is_empty() || !name.bytes().all(|sign| sign.is_ascii_alphanumeric() || sign == b'-') {
            return nothing(raw);
        }
        let (mut params, mut rest) = (Vec::new(), &text[end..]);
        while let Some(param) = rest.strip_prefix(';') {
            let mut is_quoted = false;
            let end = param.find(|sign| {
                is_quoted ^= sign == '"';
                !is_quoted && (sign == ':' || sign == ';')
            });
            let Some(end) = end else { return nothing(raw) };
            let (name, value) = param[..end].split_once('=').unwrap_or((&param[..end], ""));
            params.push((name.trim().to_ascii_uppercase(), value.trim_matches('"').to_string()));
            rest = &param[end..];
        }
        let Some(value) = rest.strip_prefix(':') else { return nothing(raw) };
        Self { name, params, value: value.to_string(), raw }
    }

    /// One with the values of all of them. They are of the same kind.
    pub fn joined(all: &[Self]) -> Self {
        let Some(first) = all.first() else { return Self::read(Vec::new()) };
        let params: Vec<_> = first.params.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        let values: Vec<_> = all.iter().map(|line| line.value.as_str()).collect();
        Self::new(&first.name, &params, &values.join(","))
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }
}

impl Part {
    pub fn new(name: &str) -> Self {
        let line = |word: &str| format!("{word}:{name}\r\n").into_bytes();
        Self { name: name.into(), begin: line("BEGIN"), items: Vec::new(), end: line("END") }
    }

    /// The same part with none of what is in it.
    pub fn emptied(&self) -> Self {
        Self { items: Vec::new(), ..self.clone() }
    }

    pub fn lines<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Line> {
        self.items.iter().filter_map(move |item| match item {
            Item::Line(line) if line.name == name => Some(line),
            _ => None,
        })
    }

    /// Also those of the parts in it.
    pub fn all_lines(&self) -> Vec<&Line> {
        let lines = self.items.iter().flat_map(|item| match item {
            Item::Line(line) => vec![line],
            Item::Part(part) => part.all_lines(),
        });
        lines.collect()
    }

    pub fn line(&self, name: &str) -> Option<&Line> {
        self.items.iter().find_map(|item| match item {
            Item::Line(line) if line.name == name => Some(line),
            _ => None,
        })
    }

    pub fn parts<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Part> {
        self.items.iter().filter_map(move |item| match item {
            Item::Part(part) if part.name == name => Some(part),
            _ => None,
        })
    }

    /// Puts it in the place of all lines with the same name, or before the first part.
    pub fn set(&mut self, line: Line) {
        let is_same = |item: &Item| matches!(item, Item::Line(known) if known.name == line.name);
        let is_part = |item: &Item| matches!(item, Item::Part(_));
        let place = self.items.iter().position(|item| is_same(item) || is_part(item)).unwrap_or(self.items.len());
        self.remove(&line.name);
        self.items.insert(place, Item::Line(line));
    }

    pub fn remove(&mut self, name: &str) {
        self.items.retain(|item| !matches!(item, Item::Line(line) if line.name == name));
    }

    pub fn write(&self, to: &mut Vec<u8>) {
        to.extend_from_slice(&self.begin);
        for item in &self.items {
            match item {
                Item::Line(line) => to.extend_from_slice(&line.raw),
                Item::Part(part) => part.write(to),
            }
        }
        to.extend_from_slice(&self.end);
    }
}

/// The first calendar in a file.
pub fn read(bytes: &[u8]) -> Result<Part, String> {
    let mut open: Vec<Part> = Vec::new();
    for raw in whole_lines(bytes) {
        let line = Line::read(raw.to_vec());
        match line.name.as_str() {
            "BEGIN" => {
                if open.is_empty() && !line.value.trim().eq_ignore_ascii_case("VCALENDAR") {
                    break;
                }
                if open.len() >= DEEPEST {
                    return Err("its parts lie too deep in each other".into());
                }
                let name = line.value.trim().to_ascii_uppercase();
                open.push(Part { name, begin: line.raw, items: Vec::new(), end: Vec::new() });
            }
            "END" => {
                let Some(mut part) = open.pop() else { break };
                if !line.value.trim().eq_ignore_ascii_case(&part.name) {
                    return Err(format!("{} does not end", part.name));
                }
                part.end = line.raw;
                match open.last_mut() {
                    Some(around) => around.items.push(Item::Part(part)),
                    None => return Ok(part),
                }
            }
            _ => {
                if let Some(part) = open.last_mut() {
                    part.items.push(Item::Line(line));
                }
            }
        }
    }
    Err(open.pop().map_or("it is no calendar".into(), |part| format!("{} does not end", part.name)))
}

/// Each with the lines that go on with it, which begin with a space.
fn whole_lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        let mut end = 0;
        while end < rest.len() {
            end += rest[end..].iter().position(|byte| *byte == b'\n').map_or(rest.len() - end, |place| place + 1);
            if !matches!(rest.get(end), Some(b' ' | b'\t')) {
                break;
            }
        }
        let (line, after) = rest.split_at(end);
        rest = after;
        (!line.is_empty()).then_some(line)
    })
}

/// A fold can lie in the middle of a letter, so this comes before the bytes become text.
fn unfolded(raw: &[u8]) -> String {
    let mut bytes = Vec::with_capacity(raw.len());
    for (number, line) in raw.split(|byte| *byte == b'\n').enumerate() {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        bytes.extend_from_slice(if number > 0 { line.get(1..).unwrap_or_default() } else { line });
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn folded(text: &str) -> Vec<u8> {
    let (mut folded, mut long) = (String::with_capacity(text.len() + 8), 0);
    for sign in text.chars() {
        if long + sign.len_utf8() > FOLD {
            folded += "\r\n ";
            long = 1;
        }
        folded.push(sign);
        long += sign.len_utf8();
    }
    (folded + "\r\n").into_bytes()
}

/// A text as the value of a line has it.
pub fn escaped(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '\\' | ',' | ';' => all.extend(['\\', sign]),
            '\n' => all += "\\n",
            _ => all.push(sign),
        }
    }
    all
}

pub fn unescaped(value: &str) -> String {
    let (mut all, mut signs) = (String::with_capacity(value.len()), value.chars());
    while let Some(sign) = signs.next() {
        match sign {
            '\\' => match signs.next() {
                Some('n' | 'N') => all.push('\n'),
                Some(other) => all.push(other),
                None => {}
            },
            _ => all.push(sign),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::{Line, escaped, read, unescaped};

    const FILE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\nX-ODD;A=\"b:c;d\";E=f:g:h\r\nnonsense\r\n\r\n\
        BEGIN:VEVENT\r\nSUMMARY:Long \r\n  and\r\n\tfolded\r\nBEGIN:VALARM\r\nEND:VALARM\r\nEND:VEVENT\r\n\
        END:VCALENDAR\r\n";

    #[test]
    fn what_nobody_changes_stays_byte_for_byte() {
        let calendar = read(FILE.as_bytes()).unwrap();
        let mut bytes = Vec::new();
        calendar.write(&mut bytes);
        assert_eq!(String::from_utf8(bytes).unwrap(), FILE);
        let odd = calendar.line("X-ODD").unwrap();
        assert_eq!((odd.param("A"), odd.param("E"), odd.value.as_str()), (Some("b:c;d"), Some("f"), "g:h"));
        let event = calendar.parts("VEVENT").next().unwrap();
        assert_eq!(event.line("SUMMARY").unwrap().value, "Long  andfolded");
    }

    #[test]
    fn a_fold_can_lie_in_a_letter() {
        let (before, after) = "ประชุม".as_bytes().split_at(4);
        let bytes = [b"BEGIN:VCALENDAR\nX-A:", before, b"\r\n ", after, b"\nEND:VCALENDAR"].concat();
        assert_eq!(read(&bytes).unwrap().line("X-A").unwrap().value, "ประชุม");
    }

    #[test]
    fn a_long_line_is_folded_between_letters_and_read_again() {
        let text = "ประชุมใหญ่, งบ; \\ และ\nบรรทัดใหม่ ".repeat(9);
        let line = Line::new("SUMMARY", &[("LANGUAGE", "th"), ("X-A", "a:b\"\n")], &escaped(&text));
        assert!(line.raw.split(|byte| *byte == b'\n').all(|line| line.len() <= 75));
        assert!(std::str::from_utf8(&line.raw).unwrap().lines().skip(1).all(|line| line.starts_with(' ')));
        assert_eq!((unescaped(&line.value), line.param("X-A")), (text, Some("a:b")));
    }

    #[test]
    fn a_line_takes_the_place_of_the_old_ones() {
        let mut calendar = read(b"BEGIN:VCALENDAR\nA:1\nB:2\nA:3\nBEGIN:X\nEND:X\nEND:VCALENDAR\n").unwrap();
        calendar.set(Line::new("A", &[], "4"));
        calendar.set(Line::new("C", &[], "5"));
        let mut bytes = Vec::new();
        calendar.write(&mut bytes);
        let wanted = "BEGIN:VCALENDAR\nA:4\r\nB:2\nC:5\r\nBEGIN:X\nEND:X\nEND:VCALENDAR\n";
        assert_eq!(String::from_utf8(bytes).unwrap(), wanted);
    }

    #[test]
    fn what_is_broken_is_no_calendar() {
        let deep = "BEGIN:VCALENDAR\n".repeat(9);
        for wrong in ["", "hello", "BEGIN:VCARD\nEND:VCARD", "BEGIN:VCALENDAR\nBEGIN:VEVENT\nEND:VCALENDAR", &deep] {
            assert!(read(wrong.as_bytes()).is_err(), "{wrong}");
        }
        assert!(read(b"BEGIN:VCALENDAR\nVERSION:2.0\n").is_err());
        assert!(read(b"\xff\xfe\x00BEGIN").is_err());
    }
}
