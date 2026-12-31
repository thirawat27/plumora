//! The form of .desktop files, which the files of themes have, too.

use std::collections::HashMap;

/// The parts of a file by their names. Lines that make no sense are left out.
pub struct Entry<'a>(HashMap<&'a str, Part<'a>>);

/// The lines of one part, as they are written.
#[derive(Default)]
pub struct Part<'a>(HashMap<&'a str, &'a str>);

impl<'a> Entry<'a> {
    pub fn read(text: &'a str) -> Self {
        let mut parts: HashMap<&str, Part> = HashMap::new();
        let mut now = None;
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|it| !it.starts_with('#')) {
            if let Some(name) = line.strip_prefix('[') {
                now = name.strip_suffix(']');
            } else if let (Some(name), Some((key, value))) = (now, line.split_once('=')) {
                parts.entry(name).or_default().0.insert(key.trim_end(), value.trim_start());
            }
        }
        Self(parts)
    }

    pub fn part(&self, name: &str) -> Option<&Part<'a>> {
        self.0.get(name)
    }
}

impl<'a> Part<'a> {
    pub fn raw(&self, key: &str) -> Option<&'a str> {
        self.0.get(key).copied()
    }

    /// Empty is the same as nothing.
    pub fn text(&self, key: &str) -> Option<String> {
        self.raw(key).map(plain).filter(|it| !it.is_empty())
    }

    pub fn number(&self, key: &str) -> Option<u32> {
        self.raw(key)?.parse().ok()
    }

    pub fn yes(&self, key: &str) -> bool {
        matches!(self.raw(key), Some("true" | "1"))
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        self.raw(key).map(list).unwrap_or_default()
    }

    /// What it says in the first of these languages that it knows.
    pub fn local(&self, key: &str, languages: &[&str]) -> Option<&'a str> {
        let own = languages.iter().find_map(|it| self.raw(&format!("{key}[{it}]")).filter(|it| !it.is_empty()));
        own.or_else(|| self.raw(key))
    }
}

/// A `\` begins a sign that cannot be written.
pub fn plain(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut signs = value.chars();
    while let Some(sign) = signs.next() {
        if sign != '\\' {
            text.push(sign);
            continue;
        }
        match signs.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') | None => text.push('\\'),
            // The rules of `Exec` have more of them.
            Some(other) => text.extend(['\\', other]),
        }
    }
    text
}

/// The other way round, for a value in one line.
pub fn written(text: &str) -> String {
    text.replace('\\', "\\\\")
}

/// The same in one line, for people.
pub fn shown(value: &str) -> String {
    plain(value).replace(char::is_control, " ").trim().to_string()
}

/// Words with a `;` behind each. One that belongs to a word is written `\;`.
pub fn list(value: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut signs = value.chars();
    while let Some(sign) = signs.next() {
        let word = words.last_mut().expect("there is always one");
        match sign {
            ';' => words.push(String::new()),
            '\\' => match signs.next() {
                Some(';') => word.push(';'),
                other => word.extend(['\\'].into_iter().chain(other)),
            },
            _ => word.push(sign),
        }
    }
    words.iter().map(|it| shown(it)).filter(|it| !it.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_however_somebody_wrote_it() {
        let text = "\u{feff}# x\nLost=1\n[Desktop Entry]\r\nName = A\r\nnonsense\n#Name=B\n\
             Name[th]=ก\n[broken\nName=C\n[b]\nName=D\n=\n";
        let entry = Entry::read(text);
        let part = entry.part("Desktop Entry").unwrap();
        assert_eq!((part.raw("Name"), part.raw("Lost")), (Some("A"), None));
        assert_eq!(part.local("Name", &["th_TH", "th"]), Some("ก"));
        assert_eq!(part.local("Name", &["de"]), Some("A"));
        assert_eq!(entry.part("b").unwrap().raw("Name"), Some("D"));
        assert!(entry.part("broken").is_none());
    }

    #[test]
    fn signs_that_cannot_be_written_are_read() {
        assert_eq!(plain(r"C:\\ and\sD\n\q\"), "C:\\ and D\n\\q\\");
        assert_eq!(shown(r" a\nb\t"), "a b");
        assert_eq!(list(r"a;b\;c;;\\;d"), ["a", "b;c", "\\", "d"]);
        assert!(list("").is_empty());
    }
}
