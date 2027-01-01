//! What stands on the wallpaper beside the icons and the clock.

use toml_edit::Value;

use crate::kinds::Kind;
use crate::setting::Setting;

/// More notes nobody finds again.
pub const MOST_NOTES: u8 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing {
    /// A month.
    Calendar,
    /// The next events.
    Coming,
    Music,
    /// How busy the computer is.
    Computer,
    /// The note with this number. The first one is 1.
    Note(u8),
}

const NAMES: [(&str, Thing); 5] = [
    ("calendar", Thing::Calendar),
    ("coming", Thing::Coming),
    ("music", Thing::Music),
    ("computer", Thing::Computer),
    ("note", Thing::Note(1)),
];

impl Thing {
    /// What it is called in files, such as `calendar` or `note-2`.
    pub fn word(self) -> String {
        let name = NAMES.iter().find(|(_, thing)| *thing == self).map(|(name, _)| (*name).to_string());
        name.unwrap_or_else(|| match self {
            Self::Note(number) => format!("note-{number}"),
            _ => String::new(),
        })
    }

    pub fn of_word(word: &str) -> Option<Self> {
        if let Some((_, thing)) = NAMES.iter().find(|(name, _)| *name == word) {
            return Some(*thing);
        }
        let number = word.strip_prefix("note-")?;
        let is_plain = number.bytes().all(|it| it.is_ascii_digit()) && !number.starts_with('0');
        let number = number.parse().ok().filter(|number| is_plain && (1..=MOST_NOTES).contains(number))?;
        Some(Self::Note(number))
    }

    pub fn is_note(self) -> bool {
        matches!(self, Self::Note(_))
    }
}

/// Some of them, and none twice.
pub struct Things;

impl Kind for Things {
    type Is = Vec<Thing>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let mut all = Vec::new();
        for value in value.as_array()? {
            let word = value.as_str()?.trim();
            if word.is_empty() {
                continue;
            }
            let thing = Thing::of_word(word)?;
            if !all.contains(&thing) {
                all.push(thing);
            }
        }
        Some(all)
    }

    fn write(&self, is: &Self::Is) -> Value {
        is.iter().map(|thing| thing.word()).collect::<toml_edit::Array>().into()
    }

    /// With commas between them, or as it stands in the file.
    fn typed(&self, word: &str) -> Option<Self::Is> {
        match word.parse::<Value>() {
            Ok(value) if value.is_array() => self.read(&value),
            _ => self.read(&word.split(',').collect::<toml_edit::Array>().into()),
        }
    }

    fn allowed(&self) -> String {
        let words = NAMES.map(|(name, _)| name).join(", ");
        format!("some of {words}, and note-2 to note-{MOST_NOTES}, with commas between them")
    }
}

/// Which things are there.
pub static DESKTOP_THINGS: Setting<Things> = Setting { name: "desktop.things", kind: Things };

#[cfg(test)]
mod tests {
    use super::{MOST_NOTES, Thing, Things};
    use crate::kinds::Kind;

    #[test]
    fn things_are_read_as_they_are_written() {
        let all = vec![Thing::Calendar, Thing::Coming, Thing::Music, Thing::Computer, Thing::Note(1), Thing::Note(20)];
        assert_eq!(Things.read(&Things.write(&all)), Some(all));
        assert_eq!(Things.typed("note-2, music,note-2"), Some(vec![Thing::Note(2), Thing::Music]));
        assert_eq!(Things.typed("note, note-1"), Some(vec![Thing::Note(1)]));
        assert_eq!((Things.typed("[]"), Things.typed(""), Things.usual()), (Some(vec![]), Some(vec![]), vec![]));
    }

    #[test]
    fn nobody_can_have_what_there_is_not() {
        for word in ["weather", "note-0", "note-21", "note-02", "note-+3", "note-", "Calendar"] {
            assert_eq!(Things.typed(word), None, "{word}");
        }
        assert_eq!(MOST_NOTES, 20);
    }
}
