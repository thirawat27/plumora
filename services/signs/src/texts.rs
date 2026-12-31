//! Texts of other programs, which can be anything.

use plumora_base::clean;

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
    use super::{label, plain};

    #[test]
    fn texts_are_what_people_can_read() {
        assert_eq!(plain("<b>Wi-Fi</b><br/>5 &lt; 6 &amp;lt; 7<p>x"), "Wi-Fi\n5 < 6 &lt; 7x");
        assert_eq!(plain("a < b <"), "a < b <");
        assert_eq!(plain(&"line\n".repeat(50)).lines().count(), 6);
        assert_eq!([label("_Quit"), label("a__b"), label("end_")], ["Quit", "a_b", "end"]);
    }
}
