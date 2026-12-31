//! Writes texts as somebody in a hurry would type them: small letters without accents, and usual digits.

/// Each letter, with all that stand for it once their accents are gone.
const PLAIN: [(&str, &str); 33] = [
    ("a", "àáâãäåāăąǎạảấầẩẫậắằẳẵặ"),
    ("c", "çćĉċč"),
    ("d", "ďđð"),
    ("e", "èéêëēĕėęěẹẻẽếềểễệ"),
    ("g", "ĝğġģ"),
    ("h", "ĥħ"),
    ("i", "ìíîïĩīĭįıǐỉị"),
    ("j", "ĵ"),
    ("k", "ķ"),
    ("l", "ĺļľŀł"),
    ("n", "ñńņňŉ"),
    ("o", "òóôõöøōŏőơǒọỏốồổỗộớờởỡợ"),
    ("r", "ŕŗř"),
    ("s", "śŝşšș"),
    ("t", "ţťŧț"),
    ("u", "ùúûüũūŭůűųưǔụủứừửữự"),
    ("w", "ŵ"),
    ("y", "ýÿŷỳỵỷỹ"),
    ("z", "źżž"),
    ("ss", "ß"),
    ("ae", "æ"),
    ("oe", "œ"),
    ("th", "þ"),
    ("α", "ά"),
    ("ε", "έ"),
    ("η", "ή"),
    ("ι", "ίϊΐ"),
    ("ο", "ό"),
    ("υ", "ύϋΰ"),
    ("ω", "ώ"),
    ("σ", "ς"),
    ("е", "ё"),
    ("и", "й"),
];

/// The same for letters of Arabic that people write in more than one way.
const ARABIC: [(char, char); 10] = [
    ('أ', 'ا'),
    ('إ', 'ا'),
    ('آ', 'ا'),
    ('ٱ', 'ا'),
    ('ى', 'ي'),
    ('ی', 'ي'),
    ('ئ', 'ي'),
    ('ؤ', 'و'),
    ('ة', 'ه'),
    ('ک', 'ك'),
];

/// Two texts that look the same to somebody in a hurry are the same after this.
pub fn fold(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    // One letter in two parts, as some keyboards write it.
    for letter in text.replace("\u{e4d}\u{e32}", "\u{e33}").chars().flat_map(char::to_lowercase) {
        if is_mark(letter) {
            continue;
        }
        if letter.is_ascii() {
            all.push(letter);
        } else if let Some(digit) = digit(letter) {
            all.push(digit);
        } else if let Some((_, plain)) = ARABIC.iter().find(|(written, _)| *written == letter) {
            all.push(*plain);
        } else if let Some((plain, _)) = PLAIN.iter().find(|(_, written)| written.contains(letter)) {
            all.push_str(plain);
        } else {
            all.push(letter);
        }
    }
    all
}

/// What stands above or below a letter and is often left out.
fn is_mark(sign: char) -> bool {
    matches!(sign,
        // Accents that follow their letter.
        '\u{300}'..='\u{36f}'
        // The vowels of Arabic, and the line that makes a word longer.
        | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}'
        // The tones of Thai, and its signs for a short vowel and for a letter that nobody speaks.
        | '\u{e47}'..='\u{e4c}'
        // Nothing to see at all.
        | '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{feff}')
}

/// The digits of Thai, Arabic and Persian as the usual ones.
pub(crate) fn digit(sign: char) -> Option<char> {
    let zero = match sign {
        '๐'..='๙' => '๐',
        '٠'..='٩' => '٠',
        '۰'..='۹' => '۰',
        _ => return None,
    };
    char::from_digit(u32::from(sign) - u32::from(zero), 10)
}

#[cfg(test)]
mod tests {
    use super::fold;

    #[test]
    fn accents_and_large_letters_do_not_count() {
        for (written, plain) in [
            ("Éditeur de Texte", "editeur de texte"),
            ("e\u{301}te\u{301}", "ete"),
            ("Straße", "strasse"),
            ("İstanbul", "istanbul"),
            ("Trình duyệt", "trinh duyet"),
            ("Ёлка", "елка"),
        ] {
            assert_eq!(fold(written), plain);
        }
    }

    #[test]
    fn thai_and_arabic_are_the_same_however_they_are_typed() {
        assert_eq!(fold("เครื่องคิดเลข"), fold("เครืองคิดเลข"));
        assert_eq!(fold("น\u{e4d}\u{e32}"), fold("นำ"));
        assert_eq!(fold("الإعدادات"), fold("الاعدادات"));
        assert_eq!(fold("مُحَرِّر"), fold("محرر"));
        assert_eq!(fold("๑๒ ٣٤ ۵"), "12 34 5");
    }
}
