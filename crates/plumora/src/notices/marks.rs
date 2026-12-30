//! The words of a message: `<b>`, `<i>`, `<u>` and `<a href="...">` mean something, and nothing else does.

use std::ops::Range;

/// The longest title and text that are kept, in characters.
const LONGEST_TITLE: usize = 300;
const LONGEST_TEXT: usize = 4_000;
/// More bytes than that are not even looked at.
const MOST_BYTES: usize = 64 << 10;

const MOST_LINKS: usize = 8;
const LONGEST_LINK: usize = 2_000;

/// A text, and what parts of it look like.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marked {
    pub text: String,
    pub parts: Vec<Part>,
    /// The addresses to which some of them lead.
    pub links: Vec<String>,
}

/// Some bytes of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub range: Range<usize>,
    pub look: Look,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Look {
    Bold,
    Italic,
    Underlined,
    /// A place in `links`.
    Link(usize),
}

/// The beginning of a text that has at most so many bytes.
fn beginning(text: &str, most: usize) -> &str {
    let mut end = most.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Whether a character would do something other than stand there: control characters, and those that turn
/// the direction of what follows, with which a file can hide the end of its name.
fn is_harmful(letter: char) -> bool {
    letter.is_control()
        || matches!(letter, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E0FFF}')
}

/// One line without signs that programs may not send, such as a title or a name.
pub fn line(text: &str, most: usize) -> String {
    let mut line = String::new();
    let mut count = 0;
    for letter in beginning(text, MOST_BYTES).chars() {
        let is_space = letter.is_whitespace();
        if !is_space && is_harmful(letter) || is_space && (line.is_empty() || line.ends_with(' ')) {
            continue;
        }
        if count == most {
            line.push('…');
            break;
        }
        line.push(if is_space { ' ' } else { letter });
        count += 1;
    }
    line.truncate(line.trim_end().len());
    line
}

/// A title has no marks: what looks like one is a part of it.
pub fn title(text: &str) -> String {
    let mut title = String::new();
    for letter in line(text, LONGEST_TITLE).chars() {
        if can_end(&title, letter) {
            title.push(MAY_END);
        }
        title.push(letter);
    }
    title
}

/// Where a line may end, although nobody sees anything there.
const MAY_END: char = '\u{200B}';

/// Thai and Lao have no spaces between words, and a line that ends anywhere tears syllables apart. One of
/// them always begins at a vowel that is written before its consonant, such as เ or ไ.
fn can_end(text: &str, next: char) -> bool {
    let is_first = |letter: char| matches!(letter, '\u{E40}'..='\u{E44}' | '\u{EC0}'..='\u{EC4}');
    let is_joined = |last: char| matches!(last, '\u{E01}'..='\u{EFF}') && !is_first(last);
    is_first(next) && text.chars().next_back().is_some_and(is_joined)
}

/// What stands for one character, such as `&amp;`, and how many bytes that takes.
fn sign(text: &str) -> Option<(char, usize)> {
    let end = beginning(text, 12).find(';')?;
    let name = &text[1..end];
    let letter = match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{A0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(number) => u32::from_str_radix(number, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((letter, end + 1))
}

/// A text without the signs for characters, as the address of a link has them.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let (letter, length) =
            (letter == '&').then(|| sign(rest)).flatten().unwrap_or((letter, letter.len_utf8()));
        plain.push(letter);
        rest = &rest[length..];
    }
    plain
}

/// The value of something in a mark, such as `href="..."`.
fn value<'a>(mark: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = mark;
    loop {
        let at = rest.find(name)?;
        let is_own = rest[..at].ends_with(char::is_whitespace);
        rest = &rest[at + name.len()..];
        if let Some(value) = rest.trim_start().strip_prefix('=').filter(|_| is_own) {
            let value = value.trim_start();
            let quote = value.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
            return value[1..].split_once(quote).map(|(value, _)| value);
        }
    }
}

/// Only what a browser or a mail program opens: a message cannot start anything else.
fn is_link(address: &str) -> bool {
    let start = beginning(address, 8).to_ascii_lowercase();
    address.len() <= LONGEST_LINK
        && ["https://", "http://", "mailto:"].iter().any(|kind| start.starts_with(kind))
        && !address.contains(|letter: char| letter.is_whitespace() || is_harmful(letter))
}

/// The address of a mail without the files that it would attach: some mail programs take them without a word.
fn without_files(address: String) -> String {
    let is_mail = beginning(&address, 7).eq_ignore_ascii_case("mailto:");
    let Some((to, about)) = address.split_once('?').filter(|_| is_mail) else { return address };
    let is_file = |part: &&str| {
        let mut name = part.split('=').next().unwrap_or_default().to_string();
        // Somebody can have written the signs of the signs as numbers too.
        while let Some(plain) = without_numbers(&name) {
            name = plain;
        }
        let name = name.split('=').next().unwrap_or_default();
        let name = name.rsplit(['?', '&', ';']).next().unwrap_or_default().trim();
        ["attach", "attachment"].iter().any(|known| known.eq_ignore_ascii_case(name))
    };
    let kept: Vec<&str> = about.split('&').filter(|part| !is_file(part)).collect();
    if kept.is_empty() { to.to_string() } else { format!("{to}?{}", kept.join("&")) }
}

/// A text with the signs that were written as numbers, such as `%61`. Nothing if it has none.
fn without_numbers(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut plain, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let digit = |place: usize| bytes.get(place).and_then(|byte| char::from(*byte).to_digit(16));
        let number = (bytes[at] == b'%').then(|| Some(digit(at + 1)? * 16 + digit(at + 2)?)).flatten();
        plain.push(number.map_or(bytes[at], |number| number as u8));
        at += if number.is_some() { 3 } else { 1 };
    }
    (plain.len() < bytes.len()).then(|| String::from_utf8_lossy(&plain).into_owned())
}

/// Reads the text of a message.
pub fn read(text: &str) -> Marked {
    let mut marked = Marked::default();
    // What is open now, with the place where it began.
    let mut open: Vec<(&str, usize, Look)> = Vec::new();
    let mut rest = beginning(text, MOST_BYTES);
    let mut count = 0;
    while let Some(letter) = rest.chars().next() {
        if letter == '<'
            && let Some(end) = beginning(rest, LONGEST_LINK * 2).find('>')
        {
            let mark = rest[1..end].trim();
            let name = mark.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next();
            let known = ["b", "i", "u", "a", "img", "br", "strong", "em", "p", "span"];
            let name = name.and_then(|name| known.iter().find(|known| known.eq_ignore_ascii_case(name)));
            if let Some(name) = name {
                rest = &rest[end + 1..];
                let name = match *name {
                    "strong" => "b",
                    "em" => "i",
                    name => name,
                };
                let at = marked.text.len();
                if mark.starts_with('/') {
                    if let Some(known) = open.iter().rposition(|(known, ..)| *known == name) {
                        let (_, from, look) = open.remove(known);
                        marked.add(from..at, look);
                    }
                    continue;
                }
                match name {
                    "b" => open.push((name, at, Look::Bold)),
                    "i" => open.push((name, at, Look::Italic)),
                    "u" => open.push((name, at, Look::Underlined)),
                    "a" => {
                        let address = value(mark, "href").map(plain).filter(|address| is_link(address));
                        if let Some(address) = address.filter(|_| marked.links.len() < MOST_LINKS) {
                            open.push((name, at, Look::Link(marked.links.len())));
                            marked.links.push(without_files(address));
                        }
                    }
                    "br" | "p" => count += usize::from(marked.push('\n')),
                    // We show no pictures in the text, but the words for them.
                    "img" => {
                        let words = value(mark, "alt").map(plain).unwrap_or_default();
                        for letter in words.chars().take(LONGEST_TEXT.saturating_sub(count)) {
                            count += usize::from(marked.push(letter));
                        }
                    }
                    _ => {}
                }
                // Nobody writes so many into each other.
                open.truncate(32);
                continue;
            }
        }
        let (letter, length) =
            (letter == '&').then(|| sign(rest)).flatten().unwrap_or((letter, letter.len_utf8()));
        rest = &rest[length..];
        if count >= LONGEST_TEXT {
            marked.text.push('…');
            break;
        }
        if marked.push(letter) {
            count += 1;
        }
    }
    let end = marked.text.len();
    for (_, from, look) in open {
        marked.add(from..end, look);
    }
    marked.trim();
    marked
}

impl Marked {
    fn add(&mut self, range: Range<usize>, look: Look) {
        if !range.is_empty() && self.parts.len() < 200 {
            self.parts.push(Part { range, look });
        }
    }

    /// Adds a letter, unless it is one too many or harmful. Says whether it did.
    fn push(&mut self, letter: char) -> bool {
        let letter = match letter {
            '\n' => {
                // One empty line is enough.
                if self.text.is_empty() || self.text.ends_with("\n\n") {
                    return false;
                }
                '\n'
            }
            '\t' => ' ',
            '\r' => return false,
            letter if is_harmful(letter) => return false,
            letter => letter,
        };
        if letter == ' ' && (self.text.is_empty() || self.text.ends_with([' ', '\n'])) {
            return false;
        }
        if can_end(&self.text, letter) {
            self.text.push(MAY_END);
        }
        self.text.push(letter);
        true
    }

    fn trim(&mut self) {
        let end = self.text.trim_end().len();
        self.text.truncate(end);
        for part in &mut self.parts {
            part.range.end = part.range.end.min(end);
        }
        self.parts.retain(|part| !part.range.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_a_text_are_read() {
        let marked = read("<b>Two</b> new <i>and <u>old</u></i> &amp; &lt;b&gt; &#39;a&#x27;");
        assert_eq!(marked.text, "Two new and old & <b> 'a'");
        let parts: Vec<(&str, Look)> =
            marked.parts.iter().map(|part| (&marked.text[part.range.clone()], part.look)).collect();
        assert_eq!(parts, [("Two", Look::Bold), ("old", Look::Underlined), ("and old", Look::Italic)]);
    }

    #[test]
    fn only_some_links_lead_somewhere() {
        let marked = read(r#"See <a href="https://a.org/?a=1&amp;b=2">this</a>."#);
        assert_eq!((marked.text.as_str(), marked.links[0].as_str()), ("See this.", "https://a.org/?a=1&b=2"));
        assert_eq!(marked.parts, [Part { range: 4..8, look: Look::Link(0) }]);
        for address in ["file:///etc/passwd", "javascript:a()", "https://a b", "--help", "", "smb://a"] {
            let marked = read(&format!("<a href=\"{address}\">this</a>"));
            assert_eq!(marked, Marked { text: "this".to_string(), ..Default::default() }, "{address}");
        }
        assert_eq!(read("<a class='x' href = 'mailto:a@b.org'>a</a>").links, ["mailto:a@b.org"]);
        assert!(read("<a xhref=\"https://a.org\">a</a>").links.is_empty());
    }

    #[test]
    fn a_link_attaches_no_file() {
        let link = |address: &str| read(&format!("<a href=\"{address}\">a</a>")).links.concat();
        for (address, kept) in [
            ("mailto:a@b.org?attach=/etc/passwd", "mailto:a@b.org"),
            ("MailTo:a@b.org?subject=Hi&amp;ATTACH=/a&amp;body=b", "MailTo:a@b.org?subject=Hi&body=b"),
            ("mailto:a@b.org?Attachment=/a&cc=c@d.org", "mailto:a@b.org?cc=c@d.org"),
            ("mailto:a@b.org?at%74ach=/a&%2541ttachment=/b&attach%3D/c&attach", "mailto:a@b.org"),
            ("mailto:?x?attach=/a&;attach=/b&%26attach=/c&subject=a", "mailto:?subject=a"),
            // What only looks like it stays.
            ("mailto:a@b.org?subject=attach=1&body=100%&attached=1", ""),
            ("mailto:attach@b.org", ""),
            ("https://a.org/?attach=1", ""),
        ] {
            assert_eq!(link(address), if kept.is_empty() { address } else { kept }, "{address}");
        }
    }

    #[test]
    fn what_is_no_mark_is_a_part_of_the_text() {
        for text in ["1 < 2 and 3 > 2", "<unknown>", "a & b", "&nothing;", "AT&T", "<", "&", "Vec<u8>"] {
            assert_eq!(read(text), Marked { text: text.to_string(), ..Default::default() }, "{text}");
        }
        assert_eq!(read("a<br/>b<br>c").text, "a\nb\nc");
        assert_eq!(read(r#"<img src="/a.png" alt="A cat"/>!"#).text, "A cat!");
        assert_eq!(read("<b>open").parts, [Part { range: 0..4, look: Look::Bold }]);
        assert_eq!(read("</b>a").text, "a");
    }

    #[test]
    fn harmful_signs_go() {
        assert_eq!(title("a\u{7}\u{1b}[31m b\u{202E}gpj.exe\n\nc  "), "a[31m bgpj.exe c");
        assert_eq!(read("a\0b\u{202E}c&#7;&#x202E;d\r\n\n\n\ne").text, "abcd\n\ne");
        assert_eq!(read("  \n  a").text, "a");
        // A line of Thai ends before a syllable.
        assert_eq!(title("ครั้งเพื่อไป เเละ"), "ครั้ง\u{200B}เพื่อ\u{200B}ไป เเละ");
        assert_eq!(read("ครั้ง<b>เพื่อ</b>").text, "ครั้ง\u{200B}เพื่อ");
        // What joins letters stays.
        assert_eq!(title("👩\u{200D}🚀"), "👩\u{200D}🚀");
    }

    #[test]
    fn an_endless_text_ends() {
        let text = "ก".repeat(1 << 20);
        assert_eq!(read(&text).text.chars().count(), LONGEST_TEXT + 1);
        assert_eq!(title(&text).chars().count(), LONGEST_TITLE + 1);
        let marked = read(&"<b><i><a href=\"https://a.org\">a".repeat(10_000));
        assert!(marked.parts.len() <= 200 && marked.links.len() <= MOST_LINKS);
    }

    #[test]
    fn words_for_pictures_count_too() {
        let words = "a".repeat(LONGEST_TEXT / 4);
        let marked = read(&(format!("<img alt=\"{words}\"/>").repeat(9) + "b"));
        assert_eq!(marked.text.chars().count(), LONGEST_TEXT + 1);
        assert!(marked.text.ends_with('…'));
        let marked = read(&"a<br>".repeat(LONGEST_TEXT));
        assert!(marked.text.chars().count() <= LONGEST_TEXT + 1);
    }
}
