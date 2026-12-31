//! Lays out texts.

use std::borrow::Cow;
use std::sync::Arc;

use alovira::text::{TextEngine, TextLayout};
use alovira::{TextStyle, Ui};

/// Nobody sees it, but what follows is read from the right.
const FROM_RIGHT: char = '\u{200f}';

/// Every text of the desktop has to be laid out with this, and not with the function of the same name of `ui`: that one
/// loses the number at the start of a line such as `1:00 م`. The mistake is in cosmic-text 0.19, below Alovira.
pub fn layout(ui: &mut Ui, text: &str, style: &TextStyle, width: Option<f32>) -> Arc<TextLayout> {
    ui.layout_text(&marked(text), style, width)
}

/// As wide as its letters, and shortened where it would be wider than this. In a given width, a line that is read from the
/// right takes all of it.
pub fn layout_line(ui: &mut Ui, text: &str, style: &TextStyle, most: f32) -> Arc<TextLayout> {
    let line = layout(ui, text, style, None);
    if line.size.x <= most { line } else { layout(ui, text, style, Some(most)) }
}

/// The same without a screen.
pub(crate) fn measure(engine: &mut TextEngine, text: &str, style: &TextStyle) -> Arc<TextLayout> {
    engine.layout(&marked(text), style, None)
}

/// Marks lines that are read from the right and do not begin with a letter.
fn marked(text: &str) -> Cow<'_, str> {
    if !text.lines().any(needs_mark) {
        return Cow::Borrowed(text);
    }
    let mut all = String::with_capacity(text.len() + 8);
    for line in text.split_inclusive('\n') {
        if needs_mark(line) {
            all.push(FROM_RIGHT);
        }
        all += line;
    }
    Cow::Owned(all)
}

fn needs_mark(line: &str) -> bool {
    let first = line.char_indices().find(|(_, sign)| sign.is_alphabetic() || *sign == FROM_RIGHT);
    first.is_some_and(|(place, sign)| place > 0 && is_from_right(sign))
}

/// Letters of Hebrew, Arabic, Syriac, Thaana, N'Ko and others in the blocks that Unicode keeps for this direction.
fn is_from_right(letter: char) -> bool {
    matches!(letter,
        '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}

#[cfg(test)]
mod tests {
    use alovira::TextStyle;
    use alovira::text::TextEngine;

    use super::{marked, measure};

    #[test]
    fn only_lines_that_need_it_are_marked() {
        for same in ["", "1:00", "1:00 PM", "28 ธ.ค.", "م 1:00", "a 1:00 م", "\u{200f}1 م"] {
            assert_eq!(marked(same), same);
        }
        assert_eq!(marked("1:00 م"), "\u{200f}1:00 م");
        assert_eq!(marked("a\n(2) ש\nb"), "a\n\u{200f}(2) ש\nb");
    }

    #[test]
    fn a_number_at_the_start_is_there() {
        let mut engine = TextEngine::new();
        // Without fonts there are no letters at all.
        if engine.families().is_empty() {
            return;
        }
        let style = TextStyle::new(15.0).max_lines(1);
        assert!(measure(&mut engine, "1:00 م", &style).glyphs.len() >= 6);
    }
}
