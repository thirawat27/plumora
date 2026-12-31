//! Texts of other programs, which can be anything.

/// Longer names are cut.
const LONGEST: usize = 200;

/// One line without anything that cannot be seen.
pub fn clean(text: &str) -> String {
    let words = text.split(|sign: char| sign.is_whitespace() || sign.is_control() || is_order(sign));
    let mut line = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    line.chars().take(LONGEST).collect()
}

/// These turn the order of all that follows, also of what is not theirs.
fn is_order(sign: char) -> bool {
    matches!(sign, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Without marks such as `<b>`, in a few lines.
pub fn plain(text: &str) -> String {
    const LINES: usize = 6;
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
    let lines = all.lines().map(clean).filter(|line| !line.is_empty());
    lines.take(LINES).collect::<Vec<_>>().join("\n")
}

/// `_Quit` is Quit, and `a__b` is `a_b`.
pub fn label(text: &str) -> String {
    let mut plain = String::new();
    let mut signs = text.chars();
    while let Some(sign) = signs.next() {
        plain.extend(if sign == '_' { signs.next() } else { Some(sign) });
    }
    clean(&plain)
}

#[cfg(test)]
mod tests {
    use super::{clean, label, plain};

    #[test]
    fn texts_are_what_people_can_read() {
        assert_eq!(clean(" a\n\tb\u{0}c \u{202e}d"), "a b c d");
        assert_eq!(clean(&"ก".repeat(900)).chars().count(), 200);
        assert_eq!(plain("<b>Wi-Fi</b><br/>5 &lt; 6 &amp;lt; 7<p>x"), "Wi-Fi\n5 < 6 &lt; 7x");
        assert_eq!(plain("a < b <"), "a < b <");
        assert_eq!(plain(&"line\n".repeat(50)).lines().count(), 6);
        assert_eq!([label("_Quit"), label("a__b"), label("end_")], ["Quit", "a_b", "end"]);
    }
}
