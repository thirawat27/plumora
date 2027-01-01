//! The language that somebody has chosen, as the system names it.

use jiff::civil::Weekday;

use crate::usual::{self, Hours};

/// Languages that are read from the right, in their usual letters.
const FROM_RIGHT: [&str; 19] = [
    "ar", "azb", "ckb", "dv", "fa", "glk", "he", "iw", "ks", "lrc", "mzn", "nqo", "pnb", "ps", "sd", "syr", "ug", "ur",
    "yi",
];

/// Others that are written in Arabic letters in one country.
const FROM_RIGHT_THERE: [(&str, &str); 2] = [("az", "IR"), ("pa", "PK")];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    code: String,
    /// Empty if it is not known, as is the kind.
    country: String,
    /// What stands behind the `@`, such as `latin`.
    kind: String,
}

impl Language {
    /// That of the programs that are started now.
    pub fn of_session() -> Self {
        Self::from_environment(|name| Some(std::env::var_os(name)?.to_string_lossy().into_owned()))
    }

    /// The first of these that is set counts, as for all other programs.
    pub(crate) fn from_environment(value: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name| value(name).filter(|it| !it.is_empty());
        Self::from_locale(&["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(set).unwrap_or_default())
    }

    /// From a name such as `th_TH.UTF-8`. What is no language, such as `C`, is English.
    pub fn from_locale(locale: &str) -> Self {
        let (place, kind) = locale.split_once('@').unwrap_or((locale, ""));
        let place = place.split('.').next().unwrap_or_default();
        let (code, country) = place.split_once('_').unwrap_or((place, ""));
        // They become the names of files.
        let plain = |text: &str| text.chars().all(|sign| sign.is_ascii_alphanumeric());
        let is_code = (2..=3).contains(&code.len()) && code.chars().all(|sign| sign.is_ascii_lowercase());
        let [code, country, kind] =
            if is_code && plain(country) && plain(kind) { [code, country, kind] } else { ["en", "", ""] };
        Self { code: code.into(), country: country.into(), kind: kind.into() }
    }

    /// Such as `th`.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The names under which files have this language, such as `th_TH` and `th`. The first one that is there fits best;
    /// this is the order for `Name[th]` in a .desktop file.
    pub fn names(&self) -> Vec<String> {
        let Self { code, country, kind } = self;
        let mut names = Vec::new();
        if !country.is_empty() && !kind.is_empty() {
            names.push(format!("{code}_{country}@{kind}"));
        }
        if !country.is_empty() {
            names.push(format!("{code}_{country}"));
        }
        if !kind.is_empty() {
            names.push(format!("{code}@{kind}"));
        }
        names.push(code.clone());
        names
    }

    /// The names of files with what we say, such as `th`. Some languages are written in two ways, or are there as one
    /// country has them; that is closer than English.
    pub(crate) fn files(&self) -> Vec<String> {
        let mut names = self.names();
        let near = match (self.code.as_str(), self.country.as_str(), self.kind.as_str()) {
            ("zh", "TW" | "HK" | "MO", _) | ("zh", _, "hant") => "zh_TW",
            ("zh", ..) => "zh_CN",
            ("pt", ..) => "pt_BR",
            _ => return names,
        };
        if names.iter().all(|name| name != near) {
            names.push(near.into());
        }
        names
    }

    /// Whether it is read from the right. For a screen ask `Words`: it may have to say everything in English.
    pub fn is_from_right(&self) -> bool {
        match self.kind.as_str() {
            "arabic" => true,
            "latin" | "cyrillic" | "devanagari" => false,
            _ => {
                FROM_RIGHT.contains(&self.code.as_str())
                    || FROM_RIGHT_THERE.contains(&(self.code.as_str(), self.country.as_str()))
            }
        }
    }

    /// How people who speak it usually read a clock.
    pub fn hours(&self) -> Hours {
        usual::hours(&self.code, &self.country)
    }

    /// The day with which a week begins.
    pub fn first_day(&self) -> Weekday {
        usual::first_day(&self.code, &self.country)
    }
}
