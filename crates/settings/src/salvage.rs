//! Reads a file that somebody has written by hand, also when a line in it is wrong.

use toml_edit::DocumentMut;

/// Lines that are no TOML become comments, so that they are still there and the rest counts. Returns the numbers of
/// these lines, from 1.
pub fn read(text: &str) -> (DocumentMut, Vec<usize>) {
    // Not even a comment may have these.
    let text = text.replace(|sign: char| sign.is_control() && !matches!(sign, '\n' | '\r' | '\t'), "\u{fffd}");
    let mut lines: Vec<String> = text.lines().map(|line| line.replace('\r', "\u{fffd}")).collect();
    let mut wrong = Vec::new();
    loop {
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let error = match text.parse::<DocumentMut>() {
            Ok(document) => {
                wrong.sort_unstable();
                return (document, wrong);
            }
            Err(error) => error,
        };
        let at = error.span().map_or(0, |span| span.start.min(text.len()));
        let line = text.as_bytes()[..at].iter().filter(|byte| **byte == b'\n').count();
        // It can show behind the line that is wrong, such as at the end of the file. A comment is never wrong.
        let may_be = |line: &usize| {
            lines.get(*line).map(|it| it.trim_start()).is_some_and(|it| !it.is_empty() && !it.starts_with('#'))
        };
        let Some(line) = (0..=line).rev().find(may_be).or_else(|| (line..lines.len()).find(may_be)) else {
            return (DocumentMut::new(), wrong);
        };
        lines[line].insert_str(0, "# ");
        wrong.push(line + 1);
    }
}
