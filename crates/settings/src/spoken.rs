//! The language that somebody has chosen. All programs of the session hear of it.

use crate::file::Settings;
use crate::kinds::Text;
use crate::setting::Setting;
use crate::table::{FORMATS, LANGUAGE};

/// What is written as in the country, and not as in the language.
const OF_COUNTRY: [&str; 5] = ["LC_TIME", "LC_NUMERIC", "LC_MONETARY", "LC_MEASUREMENT", "LC_PAPER"];

/// What is left to the system is not in there.
pub fn spoken(settings: &Settings) -> Vec<(&'static str, String)> {
    let chosen = |setting: &Setting<Text>| {
        let is_name = |text: &str| text.chars().all(|sign| sign.is_ascii_alphanumeric() || "_.@-".contains(sign));
        Some(settings.get(setting)).filter(|is| *is != setting.kind.0 && is_name(is))
    };
    let mut all = Vec::new();
    if let Some(language) = chosen(&LANGUAGE) {
        // The second one may be set too, and would count more. The last one is a list that counts most.
        all.extend([("LANG", language.clone()), ("LC_MESSAGES", language), ("LANGUAGE", String::new())]);
    }
    if let Some(formats) = chosen(&FORMATS) {
        all.extend(OF_COUNTRY.map(|name| (name, formats.clone())));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::spoken;
    use crate::Settings;

    #[test]
    fn only_what_somebody_has_chosen_is_told() {
        assert!(spoken(&Settings::default()).is_empty());
        let settings = Settings::read("[language]\ndesktop = \"th_TH.UTF-8\"\nformats = \"a b; rm\"\n");
        let thai = "th_TH.UTF-8".to_string();
        assert_eq!(spoken(&settings), [("LANG", thai.clone()), ("LC_MESSAGES", thai), ("LANGUAGE", String::new())]);
        let settings = Settings::read("[language]\nformats = \"de_DE.UTF-8\"\n");
        assert_eq!(spoken(&settings).len(), 5);
    }
}
