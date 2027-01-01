//! Which keys there are, and where each of them stands.

use plumora_surface::{Board, Cap, Key, Stroke};

use super::signs::{LESS, MORE};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Letters,
    /// Numbers, and what is written often.
    Signs,
    /// What is written seldom, and the keys that write nothing.
    Others,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// What it writes alone, with Shift, and with other keys.
    Sign(Vec<(char, Stroke)>),
    Key(Key),
    Space,
    Shift,
    Ctrl,
    Alt,
    To(Page),
    Language,
    Hide,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub part: Part,
    /// How many keys fit in it.
    pub wide: f32,
}

/// With fewer of them the line of the numbers has nothing that a language needs.
const NEEDED: usize = 5;

/// What the keys at the sides of the lowest line of letters need.
const SIDE: f32 = 1.4;

/// Whether a language is written with it. Signs that only wait for a letter do not count.
fn is_letter(sign: char) -> bool {
    let is_mark = matches!(sign, '\u{2b0}'..='\u{2ff}');
    (sign.is_alphabetic() || sign > '\u{2ff}') && !is_mark && !sign.is_numeric()
}

fn has_letter(cap: &Cap) -> bool {
    cap.signs.first().is_some_and(|(sign, _)| is_letter(*sign))
}

/// The keys with letters, and what lies between them. What only stands beside them has its place on another
/// page, and so has a letter behind it, as `ç` in Spain.
fn letters(line: &[Cap]) -> &[Cap] {
    let first = line.iter().position(has_letter).unwrap_or(line.len());
    let is_end = |place: &usize| has_letter(&line[*place]) && (*place == first || has_letter(&line[place - 1]));
    let last = (first..line.len()).rev().find(is_end).map_or(first, |last| last + 1);
    &line[first..last]
}

/// What a key writes now.
pub fn shown(signs: &[(char, Stroke)], is_shifted: bool) -> Option<(char, Stroke)> {
    let with_shift = signs.iter().find(|(_, stroke)| is_shifted && stroke.is_shifted());
    with_shift.or(signs.first()).copied()
}

fn cell(part: Part, wide: f32) -> Cell {
    Cell { part, wide }
}

/// From the first line to the last, and how wide the widest is.
pub fn rows(board: &Board, layout: usize, page: Page) -> (Vec<Vec<Cell>>, f32) {
    let signs = |line: &str| -> Vec<Cell> {
        let of = |sign| Some(cell(Part::Sign(vec![(sign, board.stroke(layout, sign)?)]), 1.0));
        line.chars().filter_map(of).collect()
    };
    let mut rows: Vec<Vec<Cell>> = match page {
        Page::Letters => {
            let lines = board.lines(layout);
            let has_letters = |line: &&Vec<Cap>| {
                let needed =
                    |cap: &&Cap| cap.signs.first().is_some_and(|(sign, _)| !sign.is_ascii() && is_letter(*sign));
                line.iter().filter(needed).count() >= NEEDED
            };
            let first = lines.first().filter(has_letters);
            let all = first.into_iter().chain(lines.iter().skip(1)).map(|line| letters(line));
            all.map(|line| line.iter().map(|cap| cell(Part::Sign(cap.signs.clone()), 1.0)).collect()).collect()
        }
        Page::Signs => MORE.map(signs).into(),
        Page::Others => {
            let keys = [Key::Left, Key::Up, Key::Down, Key::Right, Key::Home, Key::End, Key::Delete].map(Part::Key);
            let held =
                [Part::Key(Key::Escape), Part::Key(Key::Tab), Part::Ctrl, Part::Alt].map(|part| cell(part, 1.25));
            let first = held.into_iter().chain(keys.map(|part| cell(part, 1.0))).collect();
            [vec![first], LESS.map(signs).into()].concat()
        }
    };
    let wide = |row: &Vec<Cell>| row.iter().map(|cell| cell.wide).sum::<f32>();
    let last = rows.last().map_or(0.0, wide);
    let all = rows.iter().map(wide).fold(last + 2.0 * SIDE, f32::max).max(10.0);
    let side = 0.5 * (all - last);
    if let Some(last) = rows.last_mut() {
        let before = match page {
            Page::Letters => Part::Shift,
            Page::Signs => Part::To(Page::Others),
            Page::Others => Part::To(Page::Signs),
        };
        last.insert(0, cell(before, side));
        last.push(cell(Part::Key(Key::Backspace), side));
    }
    rows.push(lowest(board, page, all, signs));
    (rows, all)
}

fn lowest(board: &Board, page: Page, all: f32, signs: impl Fn(&str) -> Vec<Cell>) -> Vec<Cell> {
    let mut row = vec![cell(Part::To(if page == Page::Letters { Page::Signs } else { Page::Letters }), 1.4)];
    if board.names().len() > 1 {
        row.push(cell(Part::Language, 1.0));
    }
    row.extend(signs(","));
    let mut after = signs(".");
    after.push(cell(Part::Key(Key::Enter), 1.6));
    after.push(cell(Part::Hide, 1.0));
    let taken: f32 = row.iter().chain(&after).map(|cell| cell.wide).sum();
    row.push(cell(Part::Space, all - taken));
    row.extend(after);
    row
}

#[cfg(test)]
mod tests {
    use plumora_surface::Board;

    use super::{Cell, Page, Part, rows};
    use crate::keypad::signs::all;

    fn written(row: &[Cell]) -> String {
        let of = |cell: &Cell| match &cell.part {
            Part::Sign(signs) => Some(signs[0].0),
            _ => None,
        };
        row.iter().filter_map(of).collect()
    }

    #[test]
    fn each_language_has_the_keys_that_it_needs() {
        for (layout, wanted) in [
            ("us", &["qwertyuiop", "asdfghjkl", "zxcvbnm"][..]),
            ("de", &["qwertzuiopü", "asdfghjklöä", "yxcvbnm"]),
            ("fr", &["azertyuiop", "qsdfghjklmù", "wxcvbn"]),
            ("es", &["qwertyuiop", "asdfghjklñ", "zxcvbnm"]),
            ("ru", &["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"]),
        ] {
            let (rows, _) = rows(&Board::new(layout, "", all()).unwrap(), 0, Page::Letters);
            assert_eq!(rows[..rows.len() - 1].iter().map(|row| written(row)).collect::<Vec<_>>(), wanted, "{layout}");
        }
        // Thai has letters on the keys of the numbers.
        let (rows, wide) = rows(&Board::new("us,th", ",", all()).unwrap(), 1, Page::Letters);
        assert_eq!((rows.len(), written(&rows[0]).chars().count(), wide), (5, 12, 13.0));
    }

    #[test]
    fn no_line_is_wider_than_the_others_may_be() {
        for layout in ["us,th", "ara", "de", "vn", "in", "jp", "il", "gr"] {
            let board = Board::new(layout, "", all()).unwrap();
            for layout in 0..board.names().len() {
                for page in [Page::Letters, Page::Signs, Page::Others] {
                    let (rows, all) = rows(&board, layout, page);
                    let wide = |row: &Vec<Cell>| row.iter().map(|cell| cell.wide).sum::<f32>();
                    assert!(rows.iter().all(|row| wide(row) < all + 0.01 && row.iter().all(|cell| cell.wide >= 1.0)));
                    assert!((wide(&rows[rows.len() - 1]) - all).abs() < 0.01, "{:?} {page:?}", board.names());
                }
            }
        }
    }
}
