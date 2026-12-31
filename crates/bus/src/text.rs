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

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn texts_are_what_people_can_read() {
        assert_eq!(clean(" a\n\tb\u{0}c \u{202e}d"), "a b c d");
        assert_eq!(clean(&"ก".repeat(900)).chars().count(), 200);
    }
}
