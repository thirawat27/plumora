//! Texts of other programs, which can be anything.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

/// Longer names are cut.
const LONGEST: usize = 200;

/// One line without anything that cannot be seen.
pub fn clean(text: &str) -> String {
    clean_to(text, LONGEST)
}

/// The same with so many letters at the most.
pub fn clean_to(text: &str, most: usize) -> String {
    let words = text.split(|sign: char| sign.is_whitespace() || sign.is_control() || is_order(sign));
    let mut line = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    line.chars().take(most).collect()
}

/// Without marks such as `<b>`, in so many lines at the most, each with so many letters.
pub fn plain(text: &str, lines: usize, longest: usize) -> String {
    let mut rest: String = text.chars().take(4000).collect();
    for end in ["<br>", "<br/>", "<br />", "</p>", "</tr>", "</div>"] {
        rest = rest.replace(end, "\n");
    }
    let mut all = String::new();
    let mut left = rest.as_str();
    while let Some(start) = left.find('<') {
        all.push_str(&left[..start]);
        let mark = &left[start..];
        let is_mark = mark[1..].starts_with(|sign: char| sign.is_ascii_alphabetic() || sign == '/' || sign == '!');
        left = match mark.find('>').filter(|_| is_mark) {
            Some(end) => &mark[end + 1..],
            None => {
                all.push('<');
                &mark[1..]
            }
        };
    }
    all.push_str(left);
    for (name, sign) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&nbsp;", " ")] {
        all = all.replace(name, sign);
    }
    // Last, or it would make new ones.
    let all = all.replace("&amp;", "&");
    let clean = all.lines().map(|line| clean_to(line, longest)).filter(|line| !line.is_empty());
    clean.take(lines).collect::<Vec<_>>().join("\n")
}

/// The place in an address such as `file:///a%20b`.
pub fn file_of(address: &str) -> Option<String> {
    let place = address.strip_prefix("file://")?;
    // The name of the computer can stand in front of it.
    let place = &place[place.find('/')?..];
    let mut bytes = Vec::with_capacity(place.len());
    let mut rest = place.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(if byte == b'%' {
            let mut half = || char::from(rest.next()?).to_digit(16);
            (half()? << 4 | half()?) as u8
        } else {
            byte
        });
    }
    String::from_utf8(bytes).ok()
}

/// The address of a place, such as `file:///a%20b`. The other way round of [`file_of`], for every name that a file can
/// have.
pub fn address_of(place: &Path) -> String {
    format!("file://{}", escaped(place.as_os_str()))
}

/// Writes a place or a name so that only letters without marks, digits and few signs are in it.
pub fn escaped(name: &OsStr) -> String {
    let mut text = String::with_capacity(name.len());
    for byte in name.as_bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => text.push(char::from(*byte)),
            _ => text += &format!("%{byte:02X}"),
        }
    }
    text
}

/// The name that [`escaped`] has written, also one that is no text. A sign that is broken stays as it is.
pub fn unescaped(text: &str) -> OsString {
    let (mut bytes, mut rest) = (Vec::with_capacity(text.len()), text.as_bytes());
    while let [first, after @ ..] = rest {
        let sign = after.get(..2).filter(|_| *first == b'%');
        let sign = sign.and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        bytes.push(sign.unwrap_or(*first));
        rest = if sign.is_some() { &after[2..] } else { after };
    }
    OsString::from_vec(bytes)
}

/// These turn the order of all that follows, also of what is not theirs.
fn is_order(sign: char) -> bool {
    matches!(sign, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use super::{address_of, clean, escaped, file_of, plain, unescaped};

    #[test]
    fn texts_are_what_people_can_read() {
        assert_eq!(clean(" a\n\tb\u{0}c \u{202e}d"), "a b c d");
        assert_eq!(clean(&"ก".repeat(900)).chars().count(), 200);
    }

    #[test]
    fn an_address_can_name_a_file() {
        assert_eq!(file_of("file:///a%20%E0%B8%81/b").as_deref(), Some("/a ก/b"));
        assert_eq!(file_of("file://host/a").as_deref(), Some("/a"));
        for wrong in ["", "/a", "file://", "file://a", "file:///a%2", "file:///%ff", "https://a/b"] {
            assert_eq!(file_of(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn every_name_of_a_file_can_be_written() {
        assert_eq!(address_of(Path::new("/a ก/50%.txt")), "file:///a%20%E0%B8%81/50%25.txt");
        for name in [&b"a b\n%41"[..], "日本語".as_bytes(), b"\xff\xfe", b""] {
            let name = OsStr::from_bytes(name);
            assert_eq!(unescaped(&escaped(name)), name);
        }
        assert_eq!(unescaped("a%zz%4"), "a%zz%4");
    }

    #[test]
    fn marks_are_left_away_and_a_text_ends() {
        assert_eq!(plain("<b>one</b><br>two &amp;lt; &#x3c; <3", 3, 50), "one\ntwo &lt; &#x3c; <3");
        assert_eq!(plain("a\n\n b \u{202e}c\nd", 2, 3), "a\nb c");
        assert_eq!(plain("<<<<b", 1, 9), "<<<<b");
    }
}
