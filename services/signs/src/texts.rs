//! Texts of other programs, which can be anything.

use plumora_base::clean;

/// Without marks such as `<b>`, in a few lines.
pub fn plain(text: &str) -> String {
    plumora_base::plain(text, 6, 200)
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
