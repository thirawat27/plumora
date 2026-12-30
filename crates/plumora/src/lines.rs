//! Texts that others have written, made safe for the desktop, and texts of ours for the files of others.

/// One line of a text that any program or page can have written, without signs that turn its direction, and no longer
/// than this.
pub fn one_line(text: &str, longest: usize) -> String {
    let turns = |c: &char| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let text = text.chars().filter(|c| !turns(c)).map(|c| if c.is_control() { ' ' } else { c });
    let text: String = text.take(4 * longest).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(longest).collect()
}

/// The sum of these bytes by FNV-1a, which names files: it stays the same in every version of the desktop.
pub fn sum(bytes: &[u8]) -> u64 {
    sum_from(0xcbf2_9ce4_8422_2325, bytes)
}

/// Another sum of the same bytes, for each start.
pub fn sum_from(start: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(start, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

/// A text inside of a file with marks, such as XML.
pub fn escaped(text: &str) -> String {
    let sign = |c: char| match c {
        '&' => "&amp;".to_string(),
        '<' => "&lt;".to_string(),
        '>' => "&gt;".to_string(),
        '"' => "&quot;".to_string(),
        '\'' => "&apos;".to_string(),
        c => c.to_string(),
    };
    text.chars().map(sign).collect()
}

/// The other way round. The sign for `&` comes last, or it would make new ones.
pub fn unescaped(text: &str) -> String {
    const SIGNS: [(&str, &str); 7] = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&#39;", "'"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ];
    SIGNS.iter().fold(text.to_string(), |text, (sign, letter)| text.replace(sign, letter))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_comes_back_as_it_was() {
        let text = "<a> & \"b\" 'c' &lt;";
        assert_eq!(escaped(text), "&lt;a&gt; &amp; &quot;b&quot; &apos;c&apos; &amp;lt;");
        assert_eq!(unescaped(&escaped(text)), text);
    }

    /// Files of the person are named by it.
    #[test]
    fn a_sum_never_changes() {
        assert_eq!(sum(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(sum(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn a_text_stays_one_line() {
        assert_eq!(one_line(" a\n\tb\u{202E}c ", 80), "a bc");
        assert_eq!(one_line(&"\u{e01}".repeat(1000), 80).chars().count(), 80);
    }
}
