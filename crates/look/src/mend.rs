//! Writes anew what was typed with the wrong layout: somebody marks it, and it becomes what the same keys write in another
//! layout of theirs.

use std::sync::Arc;
use std::time::{Duration, Instant};

use plumora_settings::layouts;
use plumora_surface::{Board, marked};
use plumora_words::to_say;

use crate::desktop::Desktop;

/// Of what is marked, in bytes. Nobody writes more without looking.
const MOST: u64 = 2000;
/// What stays marked somewhere is not written again for so long.
const AGAIN: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Mender(Option<(String, Instant)>);

impl Mender {
    /// Says why it could not, as a text to translate.
    pub fn mend(&mut self, desktop: &mut Desktop) -> Result<(), &'static str> {
        let text = marked(MOST).map_err(|error| {
            plumora_base::complain!("plumora: nobody knows what is marked: {error}");
            NOTHING
        })?;
        let text = text.filter(|text| !text.trim().is_empty()).ok_or(NOTHING)?;
        if self.0.as_ref().is_some_and(|(before, when)| *before == text && when.elapsed() < AGAIN) {
            return Err(NOTHING);
        }
        let wanted = layouts(&desktop.settings);
        let board = Board::new(&wanted.0, &wanted.1, []).filter(|board| board.names().len() > 1).ok_or(ALONE)?;
        let (new, layout) = mended(&board, &text).ok_or(UNKNOWN)?;
        let strokes: Vec<_> = new.chars().filter_map(|sign| stroke(&board, layout, sign)).collect();
        desktop.take_board(Some(Arc::new(board)));
        for stroke in strokes {
            desktop.press(stroke, true);
            desktop.press(stroke, false);
        }
        desktop.take_board(None);
        self.0 = Some((text, Instant::now()));
        Ok(())
    }
}

const NOTHING: &str = to_say("Mark the text first that was typed with the wrong layout.");
const ALONE: &str = to_say("There is only one keyboard layout. Add another one in the settings.");
const UNKNOWN: &str = to_say("The marked text cannot be typed with one of your keyboard layouts.");

fn stroke(board: &Board, layout: usize, sign: char) -> Option<plumora_surface::Stroke> {
    if sign == ' ' {
        return plumora_surface::Stroke::of(plumora_surface::Key::Char(' ')).map(|stroke| stroke.in_layout(layout));
    }
    board.stroke(layout, sign)
}

/// What the same keys write in the next layout after the one in which the text can be typed, and which one that is.
fn mended(board: &Board, text: &str) -> Option<(String, usize)> {
    let count = board.names().len();
    let pairs = (0..count).flat_map(|from| (1..count).map(move |way| (from, (from + way) % count)));
    let mut all = pairs.filter_map(|(from, to)| Some((board.other(text, from, to)?, to)));
    all.find(|(new, _)| new != text)
}

#[cfg(test)]
mod tests {
    use plumora_surface::Board;

    use super::{mended, stroke};

    #[test]
    fn the_same_keys_write_it_in_the_other_layout() {
        let board = Board::new("us,th", ",", []).unwrap();
        let of = |text: &str| mended(&board, text);
        assert_eq!(of("l;ylfu"), Some(("สวัสดี".into(), 1)));
        assert_eq!(of("้ำสสน ไนพสก"), Some(("hello world".into(), 0)));
        assert_eq!(of("Hello"), Some(("็ำสสน".into(), 1)));
        // One half in each of them was meant so.
        assert_eq!(of("hello สวัสดี"), None);
        assert_eq!(of("a\nb"), None);
        assert!("สวัสดี ครับ".chars().all(|sign| stroke(&board, 1, sign).is_some()));
    }

    #[test]
    fn three_layouts_and_one() {
        let board = Board::new("us,ara,th", ",,", []).unwrap();
        assert_eq!(mended(&board, "ฟหก"), Some(("asd".into(), 0)));
        assert_eq!(mended(&board, "شسي"), Some(("ฟหก".into(), 2)));
        assert_eq!(mended(&Board::new("us", "", []).unwrap(), "asd"), None);
    }
}
