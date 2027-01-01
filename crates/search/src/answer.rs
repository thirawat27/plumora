//! Answers what is no search: a sum, or how much something is in another unit.

use crate::number::write;
use crate::sum::work_out;
use crate::units::{Unit, called, change};

/// Nobody types a longer one.
const LONGEST: usize = 200;

/// What stands between two units, in all languages of the desktop.
const INTO: [&str; 14] = ["to", "in", "as", "into", "=", "->", "→", "เป็น", "ใน", "เท่ากับ", "กี่", "إلى", "الى", "في"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The number alone.
    pub number: String,
    /// The sign of its unit, if it has one.
    pub unit: Option<&'static str>,
}

/// Nothing for a text that asks for nothing like that, such as a number alone.
pub fn answer(text: &str) -> Option<Answer> {
    let text = text.trim().trim_end_matches(['=', '?', '؟']).trim_end();
    if text.len() > LONGEST {
        return None;
    }
    if let Some((number, _)) = work_out(text).filter(|(_, is_sum)| *is_sum) {
        return Some(Answer { number: write(number), unit: None });
    }
    in_units(text)
}

/// A number or a sum, its unit, and maybe the other unit.
fn in_units(text: &str) -> Option<Answer> {
    let places = text.char_indices().map(|(place, _)| place).skip(1);
    // The sum is as long as it can be, or `2x4 m` would be two of something.
    let (number, rest) = places.filter_map(|place| Some((work_out(&text[..place])?.0, &text[place..]))).last()?;
    // Nobody who begins to type `pictures` wants to know how warm π °C are.
    if !text.contains(char::is_numeric) && !text[..text.len() - rest.len()].ends_with(' ') && !rest.starts_with(' ') {
        return None;
    }
    let (from, to) = units(rest.trim())?;
    let number = change(number, from, to)?;
    Some(Answer { number: write(short(number)), unit: Some(to.sign) })
}

fn units(text: &str) -> Option<(&'static Unit, &'static Unit)> {
    if let Some(from) = called(text) {
        return Some((from, called(from.other)?));
    }
    let mut pairs = INTO.iter().flat_map(|word| {
        let is_apart = word.is_ascii() && word.chars().all(char::is_alphabetic);
        text.match_indices(word).filter_map(move |(place, _)| {
            let (before, after) = (&text[..place], &text[place + word.len()..]);
            // Thai has no spaces there, but `in` is also a part of `min`.
            if is_apart && !(before.ends_with(' ') && after.starts_with(' ')) {
                return None;
            }
            let (from, to) = (called(before)?, called(after)?);
            (from.kind == to.kind).then_some((from, to))
        })
    });
    pairs.next()
}

/// Nobody wants to know a mile to the width of a hair.
fn short(number: f64) -> f64 {
    const DIGITS: i32 = 7;
    if number == 0.0 {
        return number;
    }
    let size = number.abs().log10().floor() as i32;
    let parts = 10f64.powi((DIGITS - 1 - size).max(0));
    let rounded = (number * parts).round() / parts;
    if rounded.is_finite() { rounded } else { number }
}

#[cfg(test)]
mod tests {
    use super::answer;

    fn said(text: &str) -> Option<String> {
        let answer = answer(text)?;
        Some(answer.unit.map(|unit| format!("{} {unit}", answer.number)).unwrap_or(answer.number))
    }

    #[test]
    fn sums_and_units_are_answered() {
        for (text, wanted) in [
            ("12*3", "36"),
            ("12*3 =", "36"),
            ("5 km in mi", "3.106856 mi"),
            ("5km to miles", "3.106856 mi"),
            ("5 km", "3.106856 mi"),
            ("5 in in cm", "12.7 cm"),
            ("5 cm in in", "1.968504 in"),
            ("5 in", "12.7 cm"),
            ("2 ไร่", "3200 m²"),
            ("2 ไร่ เป็น ตารางวา", "800 ตร.ว."),
            ("๒ไร่เป็นงาน", "8 งาน"),
            ("5 กม. ในไมล์", "3.106856 mi"),
            ("٥ كم إلى ميل", "3.106856 mi"),
            ("100 °F", "37.77778 °C"),
            ("-40 c to f", "-40 °F"),
            ("0 K", "-273.15 °C"),
            ("pi m in cm", "314.1593 cm"),
            ("1 GiB in MB", "1073.742 MB"),
            ("2*3 km in m", "6000 m"),
            ("1,500 m = km", "1.5 km"),
            ("90 min in h", "1.5 h"),
            ("6 ' in m", "1.8288 m"),
        ] {
            assert_eq!(said(text).as_deref(), Some(wanted), "{text}");
        }
    }

    #[test]
    fn what_asks_for_nothing_gets_no_answer() {
        for text in [
            "",
            " ",
            "=",
            "?",
            "12",
            "firefox",
            "km",
            "5 km in kg",
            "5 firefox",
            "km in mi",
            "pi",
            "pic",
            "pin",
            "pig",
            "pim",
            "-300 c",
            "5 km in",
            "in in in",
            "7zip",
            "1/0 km",
            "mp3",
            "2 fast 2 furious",
            "🙂 km",
            "3 m in m in m",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
        assert_eq!(said(&"1+".repeat(10_000)), None);
        assert_eq!(said(&"ก".repeat(10_000)), None);
    }
}
