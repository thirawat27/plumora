//! Icons of old programs: a text with a line for each color, and then one for each row of pixels.

use std::collections::HashMap;

/// Nobody has larger icons of this kind.
const LONGEST: usize = 512;
const MOST_COLORS: usize = 65536;
/// Those that are used by their names. What has another one is not worth a list of hundreds.
const NAMES: [(&str, u32); 12] = [
    ("black", 0),
    ("white", 0xFF_FF_FF),
    ("red", 0xFF_00_00),
    ("green", 0x00_FF_00),
    ("blue", 0x00_00_FF),
    ("yellow", 0xFF_FF_00),
    ("gray", 0xBE_BE_BE),
    ("grey", 0xBE_BE_BE),
    ("darkgray", 0xA9_A9_A9),
    ("lightgray", 0xD3_D3_D3),
    ("navy", 0x00_00_80),
    ("orange", 0xFF_A5_00),
];

/// The size, and the pixels row by row: red, green, blue and opacity. Nothing if it is broken or something else.
pub(crate) fn pixels(bytes: &[u8]) -> Option<((u32, u32), Vec<u8>)> {
    if !bytes.trim_ascii_start().starts_with(b"/* XPM") {
        return None;
    }
    // Everything that counts stands in quotes, and nothing in there has any.
    let mut lines = bytes.split(|byte| *byte == b'"').skip(1).step_by(2);
    let head = std::str::from_utf8(lines.next()?).ok()?;
    let mut numbers = head.split_ascii_whitespace().map_while(|word| word.parse::<usize>().ok());
    let [wide, high, colors, letters] = [(); 4].map(|()| numbers.next().unwrap_or(0));
    if wide.min(high).min(colors).min(letters) == 0 || wide.max(high) > LONGEST || colors > MOST_COLORS || letters > 8 {
        return None;
    }
    let mut known: HashMap<&[u8], [u8; 4]> = HashMap::new();
    for _ in 0..colors {
        let (key, text) = lines.next()?.split_at_checked(letters)?;
        known.insert(key, color(std::str::from_utf8(text).ok()?)?);
    }
    let mut all = Vec::with_capacity(4 * wide * high);
    for _ in 0..high {
        let row = lines.next()?.get(..wide * letters)?;
        for key in row.chunks(letters) {
            all.extend(known.get(key)?);
        }
    }
    Some(((wide as u32, high as u32), all))
}

/// Of `c #8DB0CE`, or of several ways to say it, of which the one for colored screens begins with a `c`.
fn color(text: &str) -> Option<[u8; 4]> {
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    let at = words.iter().position(|word| *word == "c").or_else(|| words.iter().position(|word| *word == "g"))?;
    let word = words.get(at + 1)?.to_lowercase();
    if word == "none" {
        return Some([0; 4]);
    }
    let Some(digits) = word.strip_prefix('#') else {
        let (_, known) = NAMES.iter().find(|(name, _)| *name == word)?;
        let [_, red, green, blue] = known.to_be_bytes();
        return Some([red, green, blue, 255]);
    };
    let long = digits.len() / 3;
    if !digits.is_ascii() || long == 0 || digits.len() != 3 * long {
        return None;
    }
    // The first two digits of each part count, and a single one counts twice.
    let part = |at: usize| {
        let part = &digits[at * long..][..long.min(2)];
        let value = u8::from_str_radix(part, 16).ok()?;
        Some(if long == 1 { value * 17 } else { value })
    };
    Some([part(0)?, part(1)?, part(2)?, 255])
}

#[cfg(test)]
mod tests {
    use super::{color, pixels};

    const ICON: &str = "/* XPM */\nstatic char * a_xpm[] = {\n\"3 2 3 1\",\n\" \tc None\",\n\".\tc #8DB0CE\",\n\
                        \"+\ts border m white c #F00\",\n/* rows */\n\" .+\",\n\"+. \"};\n";

    #[test]
    fn an_old_icon_has_its_pixels() {
        let (none, blue, red) = ([0; 4], [0x8D, 0xB0, 0xCE, 255], [255, 0, 0, 255]);
        let wanted = [none, blue, red, red, blue, none].concat();
        assert_eq!(pixels(ICON.as_bytes()), Some(((3, 2), wanted)));
    }

    #[test]
    fn what_is_broken_is_no_icon() {
        for end in 0..ICON.len() - 6 {
            assert_eq!(pixels(&ICON.as_bytes()[..end]), None, "{end}");
        }
        assert_eq!(pixels(ICON.replace("3 2 3 1", "99999 2 3 1").as_bytes()), None);
        assert_eq!(pixels(ICON.replace(" .+", " .?").as_bytes()), None);
        assert_eq!(pixels(b"\"1 1 1 1\" \". c red\" \".\""), None);
    }

    #[test]
    fn colors_are_said_in_many_ways() {
        assert_eq!(color(" m black c #FFFF80000000"), Some([255, 128, 0, 255]));
        assert_eq!((color(" c White"), color(" g gray")), (Some([255; 4]), Some([0xBE, 0xBE, 0xBE, 255])));
        assert_eq!([" c nobody-knows", " c #12", " c #ä1", " c", ""].map(color), [None; 5]);
    }
}
