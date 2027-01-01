//! The signs that are the same in every language, and what else a key has when it is held.

/// The page with the numbers.
pub const MORE: [&str; 3] = ["1234567890", "@#$%&-+()/", "*\"':;!?_="];
/// The page behind it, below the keys that write nothing.
pub const LESS: [&str; 2] = ["~`|^\\{}[]<>", "€£¥฿₫©°•"];

/// A key, and what is chosen from while it is held. Large letters have the same in large.
const HELD: [(char, &str); 40] = [
    ('a', "àáâäæãåā"),
    ('c', "çćč"),
    ('d', "ðđď"),
    ('e', "èéêëēėę"),
    ('g', "ğ"),
    ('i', "ìíîïīįı"),
    ('l', "ł"),
    ('n', "ñńň"),
    ('o', "òóôöœøõō"),
    ('r', "ř"),
    ('s', "ßśšş"),
    ('t', "þť"),
    ('u', "ùúûüūů"),
    ('w', "ŵ"),
    ('y', "ýÿŷ"),
    ('z', "źżž"),
    ('0', "°∅"),
    ('1', "¹½¼¾"),
    ('2', "²"),
    ('3', "³"),
    ('$', "€£¥฿₫₩₹¢"),
    ('%', "‰"),
    ('&', "§"),
    ('-', "–—·"),
    ('+', "±"),
    ('(', "[{<"),
    (')', "]}>"),
    ('/', "\\÷"),
    ('*', "×•†"),
    ('"', "“”„«»"),
    ('\'', "‘’‚‹›"),
    ('!', "¡"),
    ('?', "¿"),
    ('=', "≠≈∞"),
    ('.', "…,:;!?"),
    (',', ".:;!?"),
    ('<', "≤«"),
    ('>', "≥»"),
    ('©', "®™"),
    ('•', "→←↑↓"),
];

fn large(sign: char) -> Option<char> {
    let mut all = sign.to_uppercase();
    all.next().filter(|large| *large != sign && all.next().is_none())
}

/// What else can be written with the key that writes this.
pub fn held(sign: char) -> Vec<char> {
    let of = |sign: char| HELD.iter().find(|(key, _)| *key == sign).map(|(_, more)| more.chars());
    if let Some(more) = of(sign) {
        return more.collect();
    }
    let small = sign.to_lowercase().next().filter(|small| *small != sign && small.is_ascii());
    small.and_then(of).map(|more| more.filter_map(large).collect()).unwrap_or_default()
}

/// Everything that has to be written in every layout.
pub fn all() -> impl Iterator<Item = char> {
    let more = HELD.iter().flat_map(|(_, more)| more.chars());
    let more = more.clone().chain(more.filter_map(large));
    MORE.iter().chain(&LESS).flat_map(|line| line.chars()).chain(",.".chars()).chain(more)
}

#[cfg(test)]
mod tests {
    use plumora_surface::Board;

    use super::{all, held};

    #[test]
    fn a_key_that_is_held_has_the_same_in_small_and_in_large() {
        assert_eq!((held('n'), held('N')), ("ñńň".chars().collect(), "ÑŃŇ".chars().collect::<Vec<_>>()));
        assert!(held('ก').is_empty() && held('ß').is_empty());
    }

    #[test]
    fn all_of_it_can_be_written_in_every_layout() {
        for layout in ["us", "th", "ara", "de", "ru", "jp"] {
            let board = Board::new(layout, "", all()).unwrap();
            assert_eq!(all().find(|sign| board.stroke(0, *sign).is_none()), None, "{layout}");
        }
    }
}
