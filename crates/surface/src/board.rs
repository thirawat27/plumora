//! What the keys of a keyboard on the screen write. It has the layouts of the person, and more signs than any of them.

use std::collections::{BTreeSet, HashMap};
use std::fmt::{self, Debug, Formatter};
use std::ops::RangeInclusive;

use xkbcommon::xkb::{self, Keycode, Keymap, Keysym, LayoutIndex};

use crate::combination::Held;
use crate::keyboard::Key;

/// The keys of a real keyboard that write something, from its first line to its last, in the numbers of the kernel.
const LINES: [RangeInclusive<u32>; 4] = [2..=13, 16..=27, 30..=40, 44..=53];
/// It lies at the end of the second line, or of the third.
const BACKSLASH: u32 = 43;
/// For signs that no layout has. Between them lie keys that only help others, such as Alt for old programs.
const SPARE: [RangeInclusive<u32>; 2] = [208..=255, 140..=194];

const SHIFT: u32 = 1;
const CAPS: u32 = 1 << 1;
const CTRL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
const LOGO: u32 = 1 << 6;

/// One key that is pressed, with all that is held for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stroke {
    pub(crate) key: u32,
    pub(crate) held: u32,
    pub(crate) layout: u32,
}

/// A key in one layout: what it writes alone, with Shift, and with other keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cap {
    pub signs: Vec<(char, Stroke)>,
}

pub struct Board {
    pub(crate) text: String,
    names: Vec<String>,
    lines: Vec<[Vec<Cap>; LINES.len()]>,
    signs: HashMap<(u32, char), Stroke>,
}

impl Debug for Board {
    fn fmt(&self, to: &mut Formatter) -> fmt::Result {
        to.debug_tuple("Board").field(&self.names).finish()
    }
}

impl Stroke {
    /// A key that writes nothing. Nothing if it is one of those that do.
    pub fn of(key: Key) -> Option<Self> {
        let key = match key {
            Key::Char(' ') => 57,
            Key::Char(_) => return None,
            Key::Escape => 1,
            Key::Backspace => 14,
            Key::Tab => 15,
            Key::Enter => 28,
            Key::Home => 102,
            Key::Up => 103,
            Key::PageUp => 104,
            Key::Left => 105,
            Key::Right => 106,
            Key::End => 107,
            Key::Down => 108,
            Key::PageDown => 109,
            Key::Function(number @ 1..=10) => 58 + u32::from(number),
            Key::Function(number) => 76 + u32::from(number),
            Key::Delete => 111,
        };
        Some(Self { key, held: 0, layout: 0 })
    }

    /// Whether only Shift is held for it.
    pub fn is_shifted(self) -> bool {
        self.held == SHIFT
    }

    /// Together with these.
    #[must_use]
    pub fn with(mut self, held: Held) -> Self {
        for (is, bit) in [(held.shift, SHIFT), (held.ctrl, CTRL), (held.alt, ALT), (held.logo, LOGO)] {
            self.held |= if is { bit } else { 0 };
        }
        self
    }

    /// For programs that look which layout is chosen even when the key writes nothing.
    #[must_use]
    pub fn in_layout(self, layout: usize) -> Self {
        Self { layout: u32::try_from(layout).unwrap_or_default(), ..self }
    }
}

impl Board {
    /// In the words of the window manager: one or more layouts with commas, and as many variants. Nothing if the computer
    /// does not know one of them. `more` can be written in every layout.
    pub fn new(layouts: &str, variants: &str, more: impl IntoIterator<Item = char>) -> Option<Self> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keys = Keymap::new_from_names(&context, "", "", layouts, variants, None, xkb::KEYMAP_COMPILE_NO_FLAGS)?;
        let known = signs(&keys);
        let is_everywhere = |sign| (0..keys.num_layouts()).all(|layout| known.contains_key(&(layout, sign)));
        let missing: BTreeSet<char> = more.into_iter().filter(|sign| !is_everywhere(*sign)).collect();
        let text = with_more(keys.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1), &keys, &missing)?;
        let keys =
            Keymap::new_from_string(&context, text.clone(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS)?;
        let layouts = 0..keys.num_layouts();
        Some(Self {
            text,
            names: layouts.clone().map(|layout| keys.layout_get_name(layout).to_string()).collect(),
            lines: layouts.map(|layout| LINES.map(|line| caps(&keys, layout, line))).collect(),
            signs: signs(&keys),
        })
    }

    /// Of the layouts, such as `English (US)`.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The keys that write something, from the line with the numbers to the lowest.
    pub fn lines(&self, layout: usize) -> &[Vec<Cap>] {
        self.lines.get(layout).map_or(&[], |lines| lines)
    }

    /// What the keys that write this text in one layout write in another. Nothing if one of them writes nothing there.
    pub fn other(&self, text: &str, from: usize, to: usize) -> Option<String> {
        let to = u32::try_from(to).ok()?;
        let other = |stroke: Stroke| {
            let same = |(at, known): &(&(u32, char), &Stroke)| {
                at.0 == to && (known.key, known.held) == (stroke.key, stroke.held)
            };
            // Another key may be the easier one for the same sign, but each key has its own signs in its caps.
            let caps = self.lines.get(to as usize)?.iter().flatten().flat_map(|cap| &cap.signs);
            let sign = caps.clone().find(|(_, known)| (known.key, known.held) == (stroke.key, stroke.held));
            sign.map(|(sign, _)| *sign).or_else(|| self.signs.iter().find(same).map(|(at, _)| at.1))
        };
        text.chars().map(|sign| if sign == ' ' { Some(sign) } else { other(self.stroke(from, sign)?) }).collect()
    }

    /// How to write this sign.
    pub fn stroke(&self, layout: usize, sign: char) -> Option<Stroke> {
        self.signs.get(&(u32::try_from(layout).ok()?, sign)).copied()
    }
}

/// The kernel and XKB count from different numbers.
fn code(key: u32) -> Keycode {
    Keycode::new(key + 8)
}

fn caps(keys: &Keymap, layout: LayoutIndex, line: RangeInclusive<u32>) -> Vec<Cap> {
    let more = (*line.start() == *LINES[1].start()).then_some(BACKSLASH);
    let cap = |key| Cap { signs: written(keys, layout, key).collect() };
    line.chain(more).map(cap).filter(|cap| !cap.signs.is_empty()).collect()
}

/// What a key writes, first without anything that is held.
fn written(keys: &Keymap, layout: LayoutIndex, key: u32) -> impl Iterator<Item = (char, Stroke)> {
    (0..keys.num_levels_for_key(code(key), layout)).filter_map(move |level| {
        let [symbol] = keys.key_get_syms_by_level(code(key), layout, level) else { return None };
        let sign = sign_of(*symbol)?;
        let mut masks = [0; 8];
        let count = keys.key_get_mods_for_level(code(key), layout, level, &mut masks);
        // Nobody has to turn Caps Lock on for it.
        let held =
            masks[..count].iter().copied().filter(|mask| mask & CAPS == 0).min_by_key(|mask| mask.count_ones())?;
        Some((sign, Stroke { key, held, layout }))
    })
}

/// What only turns the direction of other signs cannot be shown on a key.
fn is_seen(sign: char) -> bool {
    !sign.is_control()
        && !matches!(sign, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Also for a key that writes nothing until the next one.
fn sign_of(symbol: Keysym) -> Option<char> {
    let dead = match symbol {
        Keysym::dead_grave => '`',
        Keysym::dead_acute => '´',
        Keysym::dead_circumflex => '^',
        Keysym::dead_tilde => '~',
        Keysym::dead_diaeresis => '¨',
        Keysym::dead_cedilla => '¸',
        Keysym::dead_caron => 'ˇ',
        Keysym::dead_abovering => '°',
        Keysym::dead_macron => '¯',
        Keysym::dead_breve => '˘',
        Keysym::dead_abovedot => '˙',
        Keysym::dead_doubleacute => '˝',
        Keysym::dead_ogonek => '˛',
        _ => return symbol.key_char().filter(|sign| is_seen(*sign) && !symbol.is_keypad_key()),
    };
    Some(dead)
}

/// How each sign is written in each layout. The easiest way counts.
pub(crate) fn signs(keys: &Keymap) -> HashMap<(u32, char), Stroke> {
    let mut all: HashMap<(u32, char), Stroke> = HashMap::new();
    for layout in 0..keys.num_layouts() {
        let (first, last) = (keys.min_keycode().raw().max(8) - 8, keys.max_keycode().raw() - 8);
        for (sign, stroke) in (first..=last).flat_map(|key| written(keys, layout, key)) {
            let known = all.entry((layout, sign)).or_insert(stroke);
            if stroke.held.count_ones() < known.held.count_ones() {
                *known = stroke;
            }
        }
    }
    all
}

/// Puts signs on keys that no keyboard has. Four of them share one.
pub(crate) fn with_more(mut text: String, keys: &Keymap, more: &BTreeSet<char>) -> Option<String> {
    let mut spare = SPARE.into_iter().flatten().filter_map(|key| keys.key_get_name(code(key)));
    let more: Vec<char> = more.iter().copied().collect();
    let mut lines = String::new();
    for pair in more.chunks(4) {
        let names: Vec<_> = pair.iter().map(|sign| format!("U{:04X}", u32::from(*sign))).collect();
        // More of them have no place on a keyboard.
        let Some(key) = spare.next() else { break };
        lines += &format!("key <{key}> {{ type= \"FOUR_LEVEL\", [ {} ] }};\n", names.join(", "));
    }
    // The signs are the last part, and the end of all comes after its own.
    let end = text.rfind("};").and_then(|end| text[..end].rfind("};"))?;
    text.insert_str(end, &lines);
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::{Board, CTRL, Held, Key, SHIFT, Stroke};

    fn first(board: &Board, layout: usize, line: usize) -> String {
        board.lines(layout)[line].iter().map(|cap| cap.signs[0].0).collect()
    }

    #[test]
    fn the_keys_write_what_the_layouts_say() {
        let board = Board::new("us,th", ",", ['é', 'É', '€', 'a']).unwrap();
        assert_eq!(board.names(), ["English (US)", "Thai"]);
        assert_eq!(
            [0, 1, 2, 3].map(|line| first(&board, 0, line)),
            ["1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./"]
        );
        assert!(first(&board, 1, 2).starts_with("ฟหกด"));
        assert_eq!(board.stroke(0, 'a'), Some(Stroke { key: 30, held: 0, layout: 0 }));
        assert_eq!(board.stroke(0, 'A'), Some(Stroke { key: 30, held: SHIFT, layout: 0 }));
        assert_eq!(board.stroke(1, 'ฟ'), Some(Stroke { key: 30, held: 0, layout: 1 }));
        // Nobody has to change the layout for what is always there.
        assert!((0..2).all(|layout| "éÉ€a".chars().all(|sign| board.stroke(layout, sign).is_some())));
        assert_eq!(board.stroke(0, 'ก'), None);
        assert!(Board::new("there-is-none", "", []).is_none());
    }

    #[test]
    fn a_key_that_waits_for_the_next_one_has_a_sign_too() {
        let board = Board::new("de", "", []).unwrap();
        assert!(first(&board, 0, 0).ends_with("ß´") && first(&board, 0, 1).contains('ü'));
        assert_eq!(board.stroke(0, '@').unwrap().key, 16);
    }

    #[test]
    fn what_nobody_sees_is_on_no_key() {
        let board = Board::new("ara,ir", ",", []).unwrap();
        let all = (0..2).flat_map(|layout| board.lines(layout)).flatten().flat_map(|cap| &cap.signs);
        let unseen: Vec<char> = all.map(|(sign, _)| *sign).filter(|sign| !super::is_seen(*sign)).collect();
        assert!(unseen.is_empty(), "{unseen:?}");
    }

    #[test]
    fn a_key_can_be_pressed_with_others() {
        let held = Held { ctrl: true, ..Held::default() };
        let enter = Stroke::of(Key::Enter).unwrap();
        assert_eq!(enter.with(held).in_layout(1), Stroke { key: 28, held: CTRL, layout: 1 });
        assert_eq!(Stroke::of(Key::Char('a')), None);
    }
}
