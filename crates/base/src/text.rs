//! Texts of other programs, which can be anything.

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

/// These turn the order of all that follows, also of what is not theirs.
fn is_order(sign: char) -> bool {
    matches!(sign, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::{clean, file_of, plain};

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
    fn marks_are_left_away_and_a_text_ends() {
        assert_eq!(plain("<b>one</b><br>two &amp;lt; &#x3c; <3", 3, 50), "one\ntwo &lt; &#x3c; <3");
        assert_eq!(plain("a\n\n b \u{202e}c\nd", 2, 3), "a\nb c");
        assert_eq!(plain("<<<<b", 1, 9), "<<<<b");
    }
}
