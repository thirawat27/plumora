//! Reads and writes numbers.

use crate::fold::digit;

/// So many digits are true for sure after a few steps.
const DIGITS: i32 = 12;
/// From here on not every whole number exists.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// Reads the number at the start, and says how many bytes it takes. Groups of three digits may be apart by a comma, and
/// `1,5` is the same as `1.5`.
pub(crate) fn read(text: &str) -> Option<(f64, usize)> {
    let mut end = 0;
    let mut plain = String::new();
    for (place, sign) in text.char_indices() {
        let sign_is = match sign {
            '٫' => '.',
            '٬' | ',' => ',',
            _ => digit(sign).unwrap_or(sign),
        };
        if !matches!(sign_is, '0'..='9' | '.' | ',') {
            break;
        }
        plain.push(sign_is);
        end = place + sign.len_utf8();
    }
    let number = ungrouped(&plain)?;
    Some((number.parse().ok()?, end))
}

/// The same with only a dot before the parts of one.
fn ungrouped(plain: &str) -> Option<String> {
    if !plain.contains(|sign: char| sign.is_ascii_digit()) {
        return None;
    }
    let is_grouped = |text: &str, by: char| {
        let mut groups = text.split(by);
        let first = groups.next().unwrap_or_default();
        (1..=3).contains(&first.len()) && groups.all(|group| group.len() == 3)
    };
    let (commas, dots) = (plain.matches(',').count(), plain.matches('.').count());
    match (commas, dots) {
        (0, 0 | 1) => Some(plain.to_string()),
        (0, _) => is_grouped(plain, '.').then(|| plain.replace('.', "")),
        (1, 0) if !is_grouped(plain, ',') => Some(plain.replace(',', ".")),
        (_, 0) => is_grouped(plain, ',').then(|| plain.replace(',', "")),
        // The last sign is the one before the parts.
        (_, 1) if plain.rfind('.') > plain.rfind(',') => {
            let (whole, parts) = plain.split_once('.')?;
            is_grouped(whole, ',').then(|| format!("{}.{parts}", whole.replace(',', "")))
        }
        (1, _) => {
            let (whole, parts) = plain.split_once(',')?;
            is_grouped(whole, '.').then(|| format!("{}.{parts}", whole.replace('.', "")))
        }
        _ => None,
    }
}

/// Without the last digits, which are never quite true.
pub(crate) fn write(number: f64) -> String {
    if number == 0.0 {
        return "0".into();
    }
    if number.fract() == 0.0 && number.abs() < EXACT {
        return format!("{number:.0}");
    }
    let size = number.abs().log10().floor() as i32;
    if !(-6..15).contains(&size) {
        let text = format!("{number:.*e}", DIGITS as usize - 1);
        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        return format!("{}e{power}", without_zeros(digits));
    }
    let text = format!("{number:.*}", (DIGITS - 1 - size).max(0) as usize);
    without_zeros(&text).to_string()
}

fn without_zeros(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

#[cfg(test)]
mod tests {
    use super::{read, write};

    #[test]
    fn numbers_are_read_as_people_write_them() {
        for (text, number) in [
            ("12", 12.0),
            ("1.5", 1.5),
            (".5", 0.5),
            ("5.", 5.0),
            ("1,5", 1.5),
            ("1,234", 1234.0),
            ("1,234,567.89", 1_234_567.89),
            ("1.234.567,89", 1_234_567.89),
            ("1.234", 1.234),
            ("0,125", 125.0),
            ("๑๒.๕", 12.5),
            ("١٢٫٥", 12.5),
            ("۱۲", 12.0),
        ] {
            assert_eq!(read(text), Some((number, text.len())), "{text}");
        }
        assert_eq!(read("12 km"), Some((12.0, 2)));
        for wrong in ["", ".", ",", "x", "1.2.3", "1,2,3", "1,23,456.7", "-1"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn numbers_are_written_without_what_is_not_true() {
        for (number, text) in [
            (0.1 + 0.2, "0.3"),
            (36.0, "36"),
            (-0.0, "0"),
            (1.0 / 3.0, "0.333333333333"),
            (1e14 + 1.0, "100000000000001"),
            (2.5e-9, "2.5e-9"),
            (1.0 / 3.0 * 1e20, "3.33333333333e19"),
            (1e300, "1e300"),
            (-1234.5, "-1234.5"),
        ] {
            assert_eq!(write(number), text);
        }
    }
}
