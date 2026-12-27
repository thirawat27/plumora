//! How hard a new password is to guess, while it is typed. Nothing of it is kept.

use super::*;

/// Words that everybody tries first, also with other signs in the place of some letters.
const KNOWN: [&str; 40] = [
    "password", "passwort", "passwd", "qwerty", "qwertz", "azerty", "letmein", "welcome", "admin", "login",
    "iloveyou", "love", "monkey", "dragon", "master", "sunshine", "princess", "football", "baseball",
    "shadow", "superman", "batman", "pokemon", "hello", "secret", "summer", "winter", "spring", "autumn",
    "michael", "computer", "linux", "debian", "plumora", "undora", "sawasdee", "thailand", "internet",
    "google", "abc123",
];
/// What stands beside each other on a keyboard.
const BESIDE: [&str; 5] = ["qwertyuiop", "asdfghjkl", "zxcvbnm", "qwertz", "azerty"];

/// The words for it, from the weakest on.
const LEVELS: [Word; 4] = [Word::PasswordWeak, Word::PasswordFair, Word::PasswordGood, Word::PasswordStrong];

type Kind = fn(char) -> bool;

/// About how many questions with yes or no lead to it.
fn bits(password: &str, name: &str) -> f32 {
    let plain: Vec<char> = password.chars().map(plain).collect();
    let mut rest: Vec<char> = password.chars().collect();
    let mut bits = 0.0;
    let name = name.to_lowercase();
    let own = [name.as_str()].into_iter().filter(|name| name.chars().count() > 2);
    for word in KNOWN.into_iter().chain(own) {
        let word: Vec<char> = word.chars().map(self::plain).collect();
        while let Some(at) = plain
            .windows(word.len())
            .enumerate()
            .position(|(at, part)| part == word && rest[at..at + word.len()].iter().all(|c| *c != '\0'))
        {
            rest[at..at + word.len()].fill('\0');
            bits += 6.0;
        }
    }
    let kinds: [(Kind, f32); 4] = [
        (|c| c.is_ascii_lowercase(), 26.0),
        (|c| c.is_ascii_uppercase(), 26.0),
        (|c| c.is_ascii_digit(), 10.0),
        (|c| c.is_ascii() && !c.is_ascii_alphanumeric() && c != '\0', 33.0),
    ];
    let has = |kind: &Kind| rest.iter().any(|c| kind(*c));
    let mut signs: f32 = kinds.iter().filter(|(kind, _)| has(kind)).map(|(_, count)| count).sum();
    if rest.iter().any(|c| !c.is_ascii()) {
        signs += 60.0;
    }
    // People choose words and not any letters.
    let each = signs.max(1.0).log2() * 0.75;
    let mut before = None;
    let mut seen = 0;
    for (index, letter) in rest.iter().enumerate().filter(|(_, letter)| **letter != '\0') {
        let is_expected = before.is_some_and(|before| follows(before, *letter));
        // What was there already is easy to say again.
        let is_again = index >= 4 && rest[..index].windows(4).any(|part| rest[index - 3..=index] == *part);
        bits += if is_expected || is_again { 1.0 } else { each };
        before = Some(*letter);
        seen += 1;
    }
    if seen == 0 { bits.min(12.0) } else { bits }
}

/// Without the signs that some write in the place of a letter.
fn plain(letter: char) -> char {
    match letter {
        '0' => 'o',
        '1' | '!' => 'i',
        '3' => 'e',
        '4' | '@' => 'a',
        '5' | '$' => 's',
        '7' => 't',
        other => other.to_lowercase().next().unwrap_or(other),
    }
}

/// The same letter, the next one, or the one beside it on the keyboard.
fn follows(before: char, letter: char) -> bool {
    let (before, letter) = (before.to_ascii_lowercase(), letter.to_ascii_lowercase());
    let is_near = (before as i64 - letter as i64).abs() <= 1;
    let is_beside = |row: &&str| {
        let place = |wanted: char| row.chars().position(|c| c == wanted);
        place(before).zip(place(letter)).is_some_and(|(one, other)| one.abs_diff(other) == 1)
    };
    is_near || BESIDE.iter().any(is_beside)
}

/// A place in `LEVELS`.
fn level(password: &str, name: &str) -> usize {
    // Longer ones are strong already, and somebody can paste a whole book.
    let password: String = password.chars().take(100).collect();
    match bits(&password, name) {
        bits if bits < 30.0 => 0,
        bits if bits < 44.0 => 1,
        bits if bits < 58.0 => 2,
        _ => 3,
    }
}

impl Asked {
    /// Whether a new password is typed there: it is asked twice.
    pub(super) fn is_new_password(&self, index: usize) -> bool {
        let is_secret = |index: usize| self.page.fields.get(index).is_some_and(|field| field.secret);
        is_secret(index) && is_secret(index + 1)
    }
}

impl Shell {
    /// Shows it at the end of the line above the field.
    pub(super) fn show_strength(&self, ui: &mut Ui, line: Rect, password: &str) {
        const PART: f32 = 22.0;
        if password.is_empty() {
            return;
        }
        let level = level(password, &std::env::var("USER").unwrap_or_default());
        let theme = &ui.ctx.theme;
        let color = [theme.danger, theme.warning, theme.success, theme.success][level];
        let (quiet, ground) = (ui.surface.secondary(), ui.surface.strong_fill());
        let parts = LEVELS.len() as f32 * (PART + 3.0);
        for index in 0..LEVELS.len() {
            let left = line.max.x - parts + (PART + 3.0) * index as f32;
            let part = self.turn(line, rect(left, line.center().y - 2.0, PART, 4.0));
            ui.painter().fill(part, Corners::Capsule, if index <= level { color } else { ground });
        }
        let text = self.turn(line, rect(line.min.x, line.min.y, line.width() - parts - 8.0, line.height()));
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, text, self.say(LEVELS[level]), TextStyle::new(12.0).max_lines(1), quiet, side);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_everybody_tries_first_is_weak() {
        let known =
            ["a", "password", "P@ssw0rd", "qwertyuiop", "abcdefgh1234", "aaaaaaaaaaaaaaaa", "20262026"];
        for password in known.into_iter().chain(["mali1234", "hunter2", "love", "\u{0}"]) {
            assert_eq!(level(password, "mali"), 0, "{password}: {}", bits(password, "mali"));
        }
    }

    #[test]
    fn a_long_one_is_strong() {
        for password in ["correct horse battery staple", "g7#Kw!p2Zq9&", "แมวสามตัวกินปลาที่บ้าน"]
        {
            assert_eq!(level(password, "mali"), 3, "{password}: {}", bits(password, "mali"));
        }
        assert_eq!(level(&"x9".repeat(1 << 20), ""), 3);
    }

    #[test]
    fn more_letters_make_it_better() {
        let all = ["Vog", "Vogel7", "Vogel7hau", "Vogel7haus!t", "Vogel7haus!tuermW"].map(|it| level(it, ""));
        assert!(all.is_sorted() && all[0] == 0 && all[4] == 3, "{all:?}");
    }
}
