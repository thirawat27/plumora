//! Names of files as people read them.

use std::cmp::Ordering;
use std::ffi::OsStr;

use crate::moves::halves;

/// Without signs that would break a line or turn the order of the others.
pub fn title(name: &OsStr) -> String {
    let is_odd = |sign: char| sign.is_control() || matches!(sign, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    name.to_string_lossy().chars().map(|sign| if is_odd(sign) { '\u{fffd}' } else { sign }).collect()
}

/// What stands before the end of a title, such as `.txt`, and that end.
pub fn parts(title: &str) -> (&str, &str) {
    let end = halves(OsStr::new(title)).1.len();
    title.split_at(title.len() - end)
}

/// `a2` comes before `a10`, and `B` between `a` and `c`.
pub fn as_people_read(one: &str, other: &str) -> Ordering {
    let (one, other) = (one.to_lowercase(), other.to_lowercase());
    let (mut one, mut other) = (one.as_str(), other.as_str());
    loop {
        let (Some(first), Some(second)) = (one.chars().next(), other.chars().next()) else {
            return one.len().cmp(&other.len());
        };
        if first.is_ascii_digit() && second.is_ascii_digit() {
            let (left, right) = (number(&mut one), number(&mut other));
            let order = left.len().cmp(&right.len()).then_with(|| left.cmp(right));
            if order.is_ne() {
                return order;
            }
            continue;
        }
        if first != second {
            return first.cmp(&second);
        }
        (one, other) = (&one[first.len_utf8()..], &other[second.len_utf8()..]);
    }
}

/// Takes the number at the beginning, without the zeros in front of it.
fn number<'a>(text: &mut &'a str) -> &'a str {
    let end = text.find(|sign: char| !sign.is_ascii_digit()).unwrap_or(text.len());
    let (digits, rest) = text.split_at(end);
    *text = rest;
    digits.trim_start_matches('0')
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::as_people_read;

    #[test]
    fn numbers_count_as_numbers() {
        for (one, other) in [("a2", "a10"), ("a", "B"), ("a", "ab"), ("007b", "8"), ("1a", "01b"), ("", "a")] {
            assert_eq!(as_people_read(one, other), Ordering::Less, "{one} {other}");
            assert_eq!(as_people_read(other, one), Ordering::Greater, "{one} {other}");
        }
        assert_eq!(as_people_read("A01", "a1"), Ordering::Equal);
    }
}
