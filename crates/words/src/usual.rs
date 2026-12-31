//! What is usual where a language is spoken. The tables follow the CLDR of Unicode, version 48.

use jiff::civil::Weekday;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hours {
    Twelve,
    TwentyFour,
}

/// Languages with twelve hours in every country.
const TWELVE: [&str; 21] = [
    "am", "ar", "bn", "ckb", "el", "fil", "gu", "hi", "kn", "ko", "km", "ml", "mr", "ms", "pa", "so", "sq", "ta", "te",
    "ti", "ur",
];

/// Languages with twelve hours in these countries only.
const TWELVE_IN: [(&str, &[&str]); 3] = [
    ("en", &["AG", "AU", "CA", "HK", "IN", "MY", "NZ", "PH", "PK", "SG", "US", "ZM"]),
    (
        "es",
        &[
            "AR", "BO", "CL", "CO", "CR", "CU", "DO", "EC", "GT", "HN", "MX", "NI", "PA", "PE", "PR", "PY", "SV", "US",
            "UY", "VE",
        ],
    ),
    ("zh", &["HK", "MO", "MY", "SG", "TW"]),
];

/// Countries whose weeks begin on Saturday.
const SATURDAY: [&str; 14] = ["AF", "BH", "DJ", "DZ", "EG", "IQ", "IR", "JO", "KW", "LY", "OM", "QA", "SD", "SY"];

/// Countries whose weeks begin on Sunday. Thailand would be one of them, but people there plan from Monday.
const SUNDAY: [&str; 55] = [
    "AG", "AS", "BD", "BR", "BS", "BT", "BW", "BZ", "CA", "CO", "DM", "DO", "ET", "GT", "GU", "HK", "HN", "ID", "IL",
    "IN", "IS", "JM", "JP", "KE", "KH", "KR", "LA", "MH", "MM", "MO", "MT", "MX", "MZ", "NI", "NP", "PA", "PE", "PH",
    "PK", "PR", "PT", "PY", "SA", "SG", "SV", "TT", "TW", "UM", "US", "VE", "VI", "WS", "YE", "ZA", "ZW",
];

/// Where a language is at home, if its name does not say it and it matters here.
const HOME: [(&str, &str); 7] =
    [("ar", "EG"), ("bn", "BD"), ("fa", "IR"), ("he", "IL"), ("hi", "IN"), ("ja", "JP"), ("ko", "KR")];

pub fn hours(code: &str, country: &str) -> Hours {
    let there = |(language, countries): &(&str, &[&str])| *language == code && countries.contains(&country);
    if TWELVE.contains(&code) || TWELVE_IN.iter().any(there) { Hours::Twelve } else { Hours::TwentyFour }
}

pub fn first_day(code: &str, country: &str) -> Weekday {
    let home = HOME.iter().find(|(language, _)| *language == code).map_or("", |(_, home)| *home);
    let country = if country.is_empty() { home } else { country };
    if country == "MV" {
        Weekday::Friday
    } else if SATURDAY.contains(&country) {
        Weekday::Saturday
    } else if SUNDAY.contains(&country) {
        Weekday::Sunday
    } else {
        Weekday::Monday
    }
}
