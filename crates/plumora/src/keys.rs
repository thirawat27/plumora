//! What the keys type, in every layout that the session has.

use alovira::input::Modifiers;
use std::ffi::{CStr, c_char};
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;
use xkbcommon_dl::{
    XkbCommon, xkb_context, xkb_context_flags, xkb_keymap, xkb_keymap_compile_flags, xkb_keymap_format,
    xkb_keysym_flags, xkb_rule_names, xkb_state, xkb_state_component, xkbcommon_option,
};

/// The keymap of the compositor, and which of its keys are held.
pub struct Keys {
    library: &'static XkbCommon,
    context: *mut xkb_context,
    keymap: *mut xkb_keymap,
    state: *mut xkb_state,
    /// The layouts, as people call them.
    names: Vec<String>,
}

/// The codes of X11 start so much later than those of the kernel.
const LATER: u32 = 8;

impl Keys {
    pub fn read(file: OwnedFd, size: u32) -> Option<Self> {
        let mut text = vec![0; size as usize];
        std::fs::File::from(file).read_exact_at(&mut text, 0).ok()?;
        Self::new(&text)
    }

    fn new(text: &[u8]) -> Option<Self> {
        let length = text.iter().position(|byte| *byte == 0).unwrap_or(text.len());
        Self::made(|library, context| {
            // SAFETY: the library reads `length` bytes of `text` and keeps none of them.
            unsafe {
                (library.xkb_keymap_new_from_buffer)(
                    context,
                    text.as_ptr().cast(),
                    length,
                    xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1,
                    xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
                )
            }
        })
    }

    /// The keymap that the session was started with, for a computer without a keyboard.
    pub fn of_session() -> Option<Self> {
        Self::made(|library, context| {
            let flags = xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS;
            // SAFETY: without names the library takes those of the environment, `XKB_DEFAULT_LAYOUT`
            // and the like, as labwc does.
            unsafe { (library.xkb_keymap_new_from_names)(context, std::ptr::null(), flags) }
        })
    }

    fn made(keymap: impl FnOnce(&XkbCommon, *mut xkb_context) -> *mut xkb_keymap) -> Option<Self> {
        let library = xkbcommon_option()?;
        // SAFETY: each object is only made from one that is not null, and `drop` gives back what was
        // made.
        unsafe {
            let context = (library.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            let mut keys = Self {
                library,
                context,
                keymap: std::ptr::null_mut(),
                state: std::ptr::null_mut(),
                names: Vec::new(),
            };
            if context.is_null() {
                return None;
            }
            keys.keymap = keymap(library, context);
            if keys.keymap.is_null() {
                return None;
            }
            keys.state = (library.xkb_state_new)(keys.keymap);
            if keys.state.is_null() {
                return None;
            }
            // As the library writes it: a text that was given may only include the layouts.
            keys.names = names(&keys.keymap()?);
            Some(keys)
        }
    }

    /// The keymap as text, for the keyboard on the screen. A zero ends it.
    pub fn keymap(&self) -> Option<Vec<u8>> {
        unsafe extern "C" {
            fn free(memory: *mut std::ffi::c_void);
        }
        let format = xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1;
        // SAFETY: `new` returns only with a keymap. The text ends with a zero and belongs to whoever has
        // asked for it.
        unsafe {
            let text = (self.library.xkb_keymap_get_as_string)(self.keymap, format);
            if text.is_null() {
                return None;
            }
            let copy = CStr::from_ptr(text).to_bytes_with_nul().to_vec();
            free(text.cast_mut().cast());
            Some(copy)
        }
    }

    /// Whether it is that of a real keyboard. A tool that types brings one with only its own letters.
    pub fn is_whole(&self) -> bool {
        const SPACE: (u32, u32) = (57, 0x20);
        const ENTER: (u32, u32) = (28, 0xFF0D);
        [SPACE, ENTER].iter().all(|(code, symbol)| self.symbol(code + LATER, 0, 0) == Some(*symbol))
    }

    /// The code that a key has on most keyboards, for those that do something: what is on it counts, not where it
    /// is. Caps Lock can be Escape, and a tool that types numbers its own keys from one, the code of Escape.
    pub fn usual_code(&self, code: u32) -> u32 {
        #[rustfmt::skip]
        const CODES: [(u32, u32); 18] = [
            (0xFF1B, 1), (0xFF08, 14), (0xFF09, 15), (0xFF0D, 28), (0x20, 57), (0xFFBF, 60), (0xFFC2, 63),
            (0xFFC7, 68), (0xFF50, 102), (0xFF52, 103), (0xFF55, 104), (0xFF51, 105), (0xFF53, 106), (0xFF57, 107),
            (0xFF54, 108), (0xFF56, 109), (0xFFFF, 111), (0xFF67, 127),
        ];
        const NONE: u32 = 0;
        let symbol = self.symbol(code + LATER, 0, 0);
        match CODES.iter().find(|(known, _)| Some(*known) == symbol) {
            Some((_, usual)) => *usual,
            // The others of a real keyboard, such as those with the numbers.
            None if self.is_whole() && !CODES.iter().any(|(_, usual)| *usual == code) => code,
            None => NONE,
        }
    }

    /// Takes over which modifiers are held, and which layout is on.
    pub fn hold(&mut self, held: u32, latched: u32, locked: u32, layout: u32) {
        // SAFETY: `new` returns only with a state.
        unsafe { (self.library.xkb_state_update_mask)(self.state, held, latched, locked, 0, 0, layout) };
    }

    /// Which of them are held.
    pub fn modifiers(&self) -> Modifiers {
        let is_held = |name: &CStr| {
            let held = xkb_state_component::XKB_STATE_MODS_EFFECTIVE;
            // SAFETY: `new` returns only with a state, and the name ends with a zero.
            unsafe { (self.library.xkb_state_mod_name_is_active)(self.state, name.as_ptr(), held) > 0 }
        };
        let ctrl = is_held(c"Control");
        Modifiers { shift: is_held(c"Shift"), ctrl, alt: is_held(c"Mod1"), command: ctrl }
    }

    /// The text of a key, from its code in the kernel.
    pub fn text(&self, code: u32) -> Option<String> {
        let mut text = [0_u8; 64];
        // SAFETY: the library writes at most `text.len()` bytes.
        let length = unsafe {
            let start = text.as_mut_ptr().cast::<c_char>();
            (self.library.xkb_state_key_get_utf8)(self.state, code + LATER, start, text.len())
        };
        let text = std::str::from_utf8(text.get(..usize::try_from(length).ok()?)?).ok()?;
        (!text.is_empty() && !text.contains(char::is_control)).then(|| text.to_string())
    }

    /// The letter that a key has in a shortcut such as Ctrl+C: as its name, but first what the layout has that is
    /// on now.
    pub fn letter_of_shortcut(&self, code: u32) -> Option<char> {
        let on = xkb_state_component::XKB_STATE_LAYOUT_EFFECTIVE;
        // SAFETY: `new` returns only with a state.
        let on = unsafe { (self.library.xkb_state_serialize_layout)(self.state, on) };
        let typed = self.letter(code + LATER, on, 0).filter(char::is_ascii_alphanumeric);
        typed.or_else(|| self.name(code)?.parse().ok()).filter(char::is_ascii_alphanumeric)
    }

    /// The same for a secret, into memory of whoever asks: no copy stays anywhere else. Says how long it is.
    /// `accents` waits for the letter below an accent, if there is a table of them.
    pub fn text_into(&self, code: u32, accents: Option<&Accents>, text: &mut [u8]) -> usize {
        let start = text.as_mut_ptr().cast::<c_char>();
        let written = match accents.map(|accents| accents.feed(self, code)) {
            Some(Fed::Waits) => return 0,
            // SAFETY: the library writes at most `text.len()` bytes, and a zero after the last one.
            Some(Fed::Done) => unsafe {
                let accents = accents.map_or(std::ptr::null_mut(), |accents| accents.state);
                (xkbcommon_dl::xkbcommon_compose_handle().xkb_compose_state_get_utf8)(
                    accents,
                    start,
                    text.len(),
                )
            },
            // SAFETY: as above.
            _ => unsafe {
                (self.library.xkb_state_key_get_utf8)(self.state, code + LATER, start, text.len())
            },
        };
        let length = usize::try_from(written).unwrap_or(0);
        // One that does not fit is cut, and one with Ctrl is no letter.
        let is_letter = length < text.len()
            && std::str::from_utf8(&text[..length]).is_ok_and(|text| !text.contains(char::is_control));
        if is_letter { length } else { 0 }
    }

    /// The symbol of a key as it is now, by the numbers of X11: a keymap can have Backspace elsewhere.
    pub fn symbol_now(&self, code: u32) -> u32 {
        // SAFETY: `new` returns only with a state.
        unsafe { (self.library.xkb_state_key_get_one_sym)(self.state, code + LATER) }
    }

    /// Another one with the same keymap, on which nothing is held.
    pub fn again(&self) -> Option<Self> {
        Self::new(&self.keymap()?)
    }

    /// Whether a key comes again while it is held. Those such as Shift do not.
    pub fn repeats(&self, code: u32) -> bool {
        // SAFETY: `new` returns only with a keymap.
        unsafe { (self.library.xkb_keymap_key_repeats)(self.keymap, code + LATER) != 0 }
    }

    /// The name of the layout that is on, if there is more than one.
    pub fn layout(&self) -> Option<String> {
        let on = xkb_state_component::XKB_STATE_LAYOUT_EFFECTIVE;
        // SAFETY: `new` returns only with a state.
        let on = unsafe { (self.library.xkb_state_serialize_layout)(self.state, on) };
        self.names.get(on as usize).filter(|_| self.names.len() > 1).cloned()
    }

    /// The names of all layouts, in their order.
    pub fn names(&self) -> Vec<String> {
        // SAFETY: `new` returns only with a keymap.
        let count = unsafe { (self.library.xkb_keymap_num_layouts)(self.keymap) };
        (0..count as usize).map(|index| self.names.get(index).cloned().unwrap_or_default()).collect()
    }

    /// What a key is called in a shortcut, by its code in the kernel: its letter in the first layout that has
    /// Latin ones, so that it is the same while somebody types Thai.
    pub fn name(&self, code: u32) -> Option<String> {
        const DIGITS: std::ops::RangeInclusive<u32> = 2..=11;
        // SAFETY: `new` returns only with a keymap.
        let count = unsafe { (self.library.xkb_keymap_num_layouts)(self.keymap) };
        let symbols: Vec<u32> =
            (0..count).filter_map(|layout| self.symbol(code + LATER, layout, 0)).collect();
        let is_plain = |symbol: &u32| matches!(*symbol, 0x20 | 0x30..=0x39 | 0x61..=0x7A | 0xFE00..=0xFFFF | 0x1000_0000..);
        if let Some(symbol) = symbols.iter().copied().find(is_plain) {
            return self.name_of(symbol);
        }
        // Where the digits need Shift, people still call the keys after them.
        if DIGITS.contains(&code) && self.is_whole() {
            return Some(((code - 1) % 10).to_string());
        }
        if let Some(symbol) = symbols.into_iter().find(|symbol| (0x21..=0xFF).contains(symbol)) {
            return self.name_of(symbol);
        }
        // The compositor finds this key in the same way.
        let latin = Self::latin()?;
        latin.name_of(latin.symbol(code + LATER, 0, 0)?)
    }

    fn latin() -> Option<Self> {
        Self::made(|library, context| {
            let none = std::ptr::null();
            let names = xkb_rule_names {
                rules: none,
                model: none,
                layout: c"us".as_ptr(),
                variant: none,
                options: none,
            };
            // SAFETY: the library only reads the names, which live until it returns.
            unsafe {
                let flags = xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS;
                (library.xkb_keymap_new_from_names)(context, &names, flags)
            }
        })
    }

    fn name_of(&self, symbol: u32) -> Option<String> {
        let mut text = [0_u8; 64];
        // SAFETY: the library writes at most `text.len()` bytes.
        let length = unsafe {
            (self.library.xkb_keysym_get_name)(symbol, text.as_mut_ptr().cast::<c_char>(), text.len())
        };
        let name = std::str::from_utf8(text.get(..usize::try_from(length).ok()?)?).ok()?;
        (!name.is_empty()).then(|| name.to_string())
    }

    /// Whether Ctrl, Super, Alt and Shift are held.
    pub fn held(&self) -> [bool; 4] {
        // SAFETY: `new` returns only with a state, and each name ends with a zero.
        [c"Control", c"Mod4", c"Mod1", c"Shift"].map(|name| unsafe {
            (self.library.xkb_state_mod_name_is_active)(
                self.state,
                name.as_ptr(),
                xkb_state_component::XKB_STATE_MODS_EFFECTIVE,
            ) == 1
        })
    }

    /// The only symbol of a key in a layout, by its code in X11. The level says with which modifiers.
    fn symbol(&self, key: u32, layout: u32, level: u32) -> Option<u32> {
        let mut symbols = std::ptr::null();
        // SAFETY: `new` returns only with a keymap, and the call only reads it. The list of symbols
        // belongs to the keymap and has as many entries as the library says.
        unsafe {
            let ask = &self.library.xkb_keymap_key_get_syms_by_level;
            (ask(self.keymap, key, layout, level, &mut symbols) == 1).then(|| *symbols)
        }
    }

    /// The letter of a key, as above.
    fn letter(&self, key: u32, layout: u32, level: u32) -> Option<char> {
        // SAFETY: it takes a number and gives back one.
        let letter = unsafe { (self.library.xkb_keysym_to_utf32)(self.symbol(key, layout, level)?) };
        char::from_u32(letter).filter(|c| !c.is_control() && *c != ' ')
    }

    /// What is printed on a key, by its code in the kernel: what it types in a layout with nothing (0),
    /// Shift (1), AltGr (2) or both (3).
    pub fn sign(&self, code: u32, layout: u32, level: u32) -> Option<String> {
        let key = code + LATER;
        // SAFETY: `new` returns only with a keymap.
        let levels = unsafe { (self.library.xkb_keymap_num_levels_for_key)(self.keymap, key, layout) };
        // A key that knows nothing of a modifier types the same with it.
        let level = [level, level & 1, 0].into_iter().find(|level| *level < levels)?;
        let sign = dead(self.symbol(key, layout, level)?).or_else(|| self.letter(key, layout, level))?;
        Some(if is_mark(sign) { format!("\u{25CC}{sign}") } else { sign.to_string() })
    }

    /// The letters of each layout, all in the same order of the keys: first without Shift, then
    /// with it. Keys that type nothing in one of the layouts are left out.
    pub fn layouts(&self) -> Vec<String> {
        let library = self.library;
        // SAFETY: `new` returns only with a keymap, and the calls only read it.
        let (count, first, last) = unsafe {
            (
                (library.xkb_keymap_num_layouts)(self.keymap),
                (library.xkb_keymap_min_keycode)(self.keymap),
                (library.xkb_keymap_max_keycode)(self.keymap),
            )
        };
        let mut layouts = vec![String::new(); count as usize];
        for key in first..=last {
            for level in 0..2 {
                let letters: Option<Vec<char>> =
                    (0..count).map(|layout| self.letter(key, layout, level)).collect();
                for (layout, letter) in layouts.iter_mut().zip(letters.into_iter().flatten()) {
                    layout.push(letter);
                }
            }
        }
        layouts
    }
}

/// The letter of a key by the name that xkb has for it, such as `Udiaeresis`.
pub fn letter_of(name: &str) -> Option<char> {
    let library = xkbcommon_option()?;
    let name = std::ffi::CString::new(name).ok()?;
    // SAFETY: the library reads the name up to its zero, and gives back numbers.
    let letter = unsafe {
        let symbol = (library.xkb_keysym_from_name)(name.as_ptr(), xkb_keysym_flags::XKB_KEYSYM_NO_FLAGS);
        (library.xkb_keysym_to_utf32)(symbol)
    };
    char::from_u32(letter).filter(|letter| !letter.is_control() && !letter.is_whitespace())
}

/// Joins accents with the letter that comes after them, as the locale has it.
pub struct Accents {
    state: *mut xkbcommon_dl::xkb_compose_state,
}

enum Fed {
    /// It is an accent, or the end of nothing.
    Waits,
    /// They have become a letter.
    Done,
    /// It has nothing to do with them.
    Plain,
}

impl Accents {
    pub fn of_session() -> Option<Self> {
        use xkbcommon_dl::{xkb_compose_compile_flags, xkb_compose_state_flags};
        let (plain, library) = (xkbcommon_option()?, xkbcommon_dl::xkbcommon_compose_option()?);
        let named = |name: &&str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(named)?;
        let locale = std::ffi::CString::new(locale).ok()?;
        // SAFETY: each object is only made from one that is not null. Each keeps what it was made from, so that
        // the first ones can be given back at once.
        unsafe {
            let context = (plain.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            if context.is_null() {
                return None;
            }
            let flags = xkb_compose_compile_flags::XKB_COMPOSE_COMPILE_NO_FLAGS;
            let table = (library.xkb_compose_table_new_from_locale)(context, locale.as_ptr(), flags);
            (plain.xkb_context_unref)(context);
            if table.is_null() {
                return None;
            }
            let flags = xkb_compose_state_flags::XKB_COMPOSE_STATE_NO_FLAGS;
            let state = (library.xkb_compose_state_new)(table, flags);
            (library.xkb_compose_table_unref)(table);
            (!state.is_null()).then_some(Self { state })
        }
    }

    fn feed(&self, keys: &Keys, code: u32) -> Fed {
        use xkbcommon_dl::{xkb_compose_feed_result as Result, xkb_compose_status as Status};
        let library = xkbcommon_dl::xkbcommon_compose_handle();
        // SAFETY: both have a state as long as they live.
        unsafe {
            let symbol = (keys.library.xkb_state_key_get_one_sym)(keys.state, code + LATER);
            // Shift and the like change nothing there: what was joined last still stands in it.
            if (library.xkb_compose_state_feed)(self.state, symbol) == Result::XKB_COMPOSE_FEED_IGNORED {
                return Fed::Plain;
            }
            match (library.xkb_compose_state_get_status)(self.state) {
                Status::XKB_COMPOSE_COMPOSING | Status::XKB_COMPOSE_CANCELLED => Fed::Waits,
                Status::XKB_COMPOSE_COMPOSED => Fed::Done,
                Status::XKB_COMPOSE_NOTHING => Fed::Plain,
            }
        }
    }

    /// Forgets an accent that waits.
    pub fn reset(&self) {
        // SAFETY: as above.
        unsafe { (xkbcommon_dl::xkbcommon_compose_handle().xkb_compose_state_reset)(self.state) };
    }
}

impl Drop for Accents {
    fn drop(&mut self) {
        // SAFETY: nothing uses it after this.
        unsafe { (xkbcommon_dl::xkbcommon_compose_handle().xkb_compose_state_unref)(self.state) };
    }
}

/// The accent of a dead key, which waits for the letter below it. The symbols stand one after the other.
fn dead(symbol: u32) -> Option<char> {
    const FIRST: u32 = 0xFE50;
    #[rustfmt::skip]
    const ACCENTS: [char; 32] = [
        '`', '´', '^', '~', '¯', '˘', '˙', '¨', '˚', '˝', 'ˇ', '¸', '˛', '\u{37A}', '゛', '゜',
        '\u{323}', '\u{309}', '\u{31B}', '\u{335}', '\u{313}', '\u{314}', '\u{30F}', '\u{325}',
        '\u{331}', '\u{32D}', '\u{330}', '\u{32E}', '\u{324}', '\u{311}', '\u{326}', '¤',
    ];
    ACCENTS.get(symbol.checked_sub(FIRST)? as usize).copied()
}

/// Whether a letter stands on, below or around another one, such as the tones of Thai. Alone nobody could
/// read it.
fn is_mark(letter: char) -> bool {
    let code = letter as u32;
    match code {
        // Latin, Hebrew, Arabic with Syriac and Thaana.
        0x300..=0x36F | 0x591..=0x5BD | 0x5BF | 0x5C1..=0x5C7 => code != 0x5C3 && code != 0x5C6,
        0x610..=0x61A | 0x64B..=0x65F | 0x670 | 0x730..=0x74A | 0x7A6..=0x7B0 => true,
        // The scripts of India share one order, in blocks of 128.
        0x900..=0xD7F => {
            matches!(code % 0x80, 0..=3 | 0x3C | 0x3E..=0x4D | 0x51..=0x57 | 0x62 | 0x63)
                && !matches!(code, 0x980 | 0xD54..=0xD56)
        }
        0xD81..=0xD83 | 0xDCA..=0xDDF | 0xDF2 | 0xDF3 => true,
        // Thai and Lao.
        0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0xEB1 | 0xEB4..=0xEBC | 0xEC8..=0xECE => true,
        // Tibetan, Burmese and Khmer.
        0xF18 | 0xF19 | 0xF35 | 0xF37 | 0xF39 | 0xF71..=0xF84 | 0xF90..=0xFBC => true,
        0x102B..=0x103E | 0x1056..=0x1059 | 0x17B4..=0x17D3 | 0x17DD => true,
        _ => false,
    }
}

/// The library has no function for them. They are lines such as `name[1]="Thai";`.
fn names(keymap: &[u8]) -> Vec<String> {
    let keymap = String::from_utf8_lossy(keymap);
    let lines = keymap.lines().filter_map(|line| line.trim_start().strip_prefix("name["));
    lines.filter_map(|line| Some(line.split('"').nth(1)?.to_string())).collect()
}

impl Drop for Keys {
    fn drop(&mut self) {
        // SAFETY: nothing uses the three objects after this; the library ignores null.
        unsafe {
            (self.library.xkb_state_unref)(self.state);
            (self.library.xkb_keymap_unref)(self.keymap);
            (self.library.xkb_context_unref)(self.context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYMAP: &[u8] = br#"xkb_keymap {
        xkb_keycodes { <AD01> = 24; <LFSH> = 50; };
        xkb_types { include "basic" };
        xkb_compat { include "basic" };
        xkb_symbols { include "us(basic)+th:2" };
    };"#;

    #[test]
    fn keys_type_what_is_printed_on_them() {
        // Computers without the library or its layouts cannot tell.
        let Some(mut keys) = Keys::new(KEYMAP) else { return eprintln!("no xkbcommon here") };
        let mut typed = |shift: u32, layout: u32| {
            keys.hold(shift, 0, 0, layout);
            keys.text(16).unwrap_or_default()
        };
        assert_eq!([typed(0, 0), typed(1, 0), typed(0, 1)], ["q", "Q", "ๆ"]);
        assert_eq!(keys.text(1), None);
        assert!(keys.repeats(16));
        assert_eq!(keys.layouts(), ["qQ", "ๆ๐"]);
        // This one has no Enter: its first key is a letter, whatever its code.
        assert_eq!([keys.usual_code(16), keys.usual_code(1)], [0, 0]);
    }

    #[test]
    fn what_is_on_a_key_counts_and_not_where_it_is() {
        let text = "xkb_keymap { xkb_keycodes { include \"evdev+aliases(qwerty)\" }; xkb_types { include \"complete\" };
            xkb_compat { include \"complete\" }; xkb_symbols { include \"pc+us+inet(evdev)+capslock(swapescape)\" }; };";
        let Some(keys) = Keys::new(text.as_bytes()) else { return eprintln!("no xkbcommon here") };
        // Caps Lock is Escape, and Escape is Caps Lock.
        assert_eq!([58, 1].map(|code| keys.usual_code(code)), [1, 0]);
        // Enter, that of the numbers, up, and a letter.
        assert_eq!([28, 96, 103, 30].map(|code| keys.usual_code(code)), [28, 96, 103, 30]);
    }

    #[test]
    fn a_key_has_its_latin_name_in_every_layout() {
        let named = |symbols: &str| {
            let text = format!(
                "xkb_keymap {{ xkb_keycodes {{ include \"evdev+aliases(qwerty)\" }}; xkb_types {{ include \"complete\" }};
                xkb_compat {{ include \"complete\" }}; xkb_symbols {{ include \"pc+{symbols}+inet(evdev)\" }}; }};"
            );
            let keys = Keys::new(text.as_bytes())?;
            // Q, 1, the key after the letters, the space, Print, F5, volume and Super.
            let codes = [16, 2, 12, 57, 99, 63, 115, 125];
            Some(codes.map(|code| keys.name(code).unwrap_or_default()).join(" "))
        };
        let Some(both) = named("us+th:2") else { return eprintln!("no xkbcommon here") };
        let rest = "space Print F5 XF86AudioRaiseVolume Super_L";
        assert_eq!(both, format!("q 1 minus {rest}"));
        for (symbols, wanted) in
            [("th+us:2", "q 1 minus"), ("th", "q 1 minus"), ("fr", "a 1 parenright"), ("de", "q 1 ssharp")]
        {
            assert_eq!(named(symbols).unwrap(), format!("{wanted} {rest}"), "{symbols}");
        }
        assert_eq!(
            [letter_of("ssharp"), letter_of("minus"), letter_of("Print")],
            [Some('ß'), Some('-'), None]
        );
    }

    #[test]
    fn a_broken_keymap_is_no_keymap() {
        assert!(Keys::new(b"nothing").is_none());
    }

    #[test]
    fn the_keyboard_on_the_screen_shows_what_the_real_one_types() {
        const WHOLE: &[u8] = br#"xkb_keymap {
            xkb_keycodes { include "evdev+aliases(qwerty)" };
            xkb_types { include "complete" };
            xkb_compat { include "complete" };
            xkb_symbols { include "pc+us+th:2+de:3+inet(evdev)" };
        };"#;
        let Some(mut keys) = Keys::new(WHOLE) else { return eprintln!("no xkbcommon here") };
        let sign = |keys: &Keys, code, layout, level| keys.sign(code, layout, level).unwrap_or_default();
        // Q, and H with a tone and a vowel sign in Thai.
        let levels = |keys: &Keys, code, layout| [0, 1].map(|level| sign(keys, code, layout, level));
        assert_eq!([levels(&keys, 16, 0), levels(&keys, 35, 0)], [["q", "Q"], ["h", "H"]]);
        assert_eq!([levels(&keys, 16, 1), levels(&keys, 35, 1)], [["ๆ", "๐"], ["◌้", "◌็"]]);
        // The keys for accents of a German keyboard.
        assert_eq!([sign(&keys, 13, 2, 0), sign(&keys, 13, 2, 1), sign(&keys, 41, 2, 0)], ["´", "`", "^"]);
        // What is shown is what the modifiers give that are told with the key.
        for (level, held) in [(0, 0), (1, 1), (2, 1 << 7), (3, 1 | 1 << 7)] {
            for layout in 0..3 {
                keys.hold(held, 0, 0, layout);
                for code in (2..=13).chain(16..=27).chain(30..=40).chain(44..=53) {
                    if let Some(typed) = keys.text(code) {
                        let shown = sign(&keys, code, layout, level);
                        assert_eq!(shown.trim_start_matches('◌'), typed, "{code} {layout} {level}");
                    }
                }
            }
        }
        // The text of the keymap gives the same one again.
        let again = Keys::new(&keys.keymap().unwrap()).unwrap();
        assert_eq!((again.names(), again.layouts()), (keys.names(), keys.layouts()));
        assert_eq!(keys.names().len(), 3);
        assert!(keys.is_whole());
        // One with a few letters only is that of a tool which types them.
        assert!(!Keys::new(KEYMAP).unwrap().is_whole());
    }

    #[test]
    fn accents_and_marks_can_be_read() {
        assert_eq!([0xFE50, 0xFE51, 0xFE52, 0xFE53, 0xFE57].map(dead), ['`', '´', '^', '~', '¨'].map(Some));
        assert_eq!([dead(0x61), dead(0xFE70)], [None, None]);
        for mark in ['ั', 'ิ', 'ู', '็', '่', '์', '\u{301}', '\u{64E}', '\u{93F}', '\u{94D}', '\u{9BF}']
        {
            assert!(is_mark(mark), "{mark:?}");
        }
        for letter in ['a', 'ก', 'ะ', 'า', 'ำ', 'เ', 'ๆ', '๐', '฿', '´', 'ا', 'क', 'ॐ', 'ক', 'ৎ']
        {
            assert!(!is_mark(letter), "{letter:?}");
        }
    }

    #[test]
    fn an_accent_is_typed_once_with_its_letter() {
        let text = "xkb_keymap { xkb_keycodes { include \"evdev+aliases(qwerty)\" }; xkb_types { include \"complete\" };
            xkb_compat { include \"complete\" }; xkb_symbols { include \"pc+us(intl)\" }; };";
        let (Some(keys), Some(accents)) = (Keys::new(text.as_bytes()), Accents::of_session()) else {
            return eprintln!("no xkbcommon or no table of accents here");
        };
        let (acute, e, shift) = (40, 18, 42);
        let typed = |code: u32| {
            let mut text = [0; 64];
            let length = keys.text_into(code, Some(&accents), &mut text);
            String::from_utf8(text[..length].to_vec()).unwrap()
        };
        assert_eq!([typed(acute), typed(e)], ["", "é"]);
        // Shift for the letter after it types nothing, and above all not the last letter again.
        assert_eq!([typed(shift), typed(e)], ["", "e"]);
        // An accent also waits while Shift goes down for a capital letter.
        assert_eq!([typed(acute), typed(shift), typed(e)], ["", "", "é"]);
    }
}
