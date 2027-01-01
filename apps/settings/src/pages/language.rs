//! The language of the desktop and of all programs, from the next login on.

use std::process::Command;

use alovira::Ui;
use plumora_look::settings::{FORMATS, LANGUAGE, Setting, Text};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, one_of_said, row};

const LANGUAGE_NAME: &str = to_say("Language");
const FORMATS_NAME: &str = to_say("Dates, numbers and money as in");

pub const FINDS: &[&str] = &[LANGUAGE_NAME, FORMATS_NAME, to_say("Region")];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let known = here.computer.languages.get_or_insert_with(read).clone();
    card(ui, here, |ui, here| {
        choose(ui, here, LANGUAGE_NAME, &LANGUAGE, &known, to_say("That of the system"));
        choose(ui, here, FORMATS_NAME, &FORMATS, &known, to_say("As the language"));
    });
    let text =
        here.say("This counts from the next login on. Languages that are missing here have to be installed first.");
    here.note(ui, &text);
}

fn choose(
    ui: &mut Ui,
    here: &mut Here,
    name: &'static str,
    setting: &Setting<Text>,
    known: &[(String, String)],
    usual: &str,
) {
    let name = here.say(name);
    let now = here.desktop.settings.get(setting);
    let mut names = vec![here.say(usual)];
    names.extend(known.iter().map(|(_, name)| name.clone()));
    let is_usual = now == setting.kind.0;
    let mut place =
        if is_usual { 0 } else { known.iter().position(|(id, _)| *id == now).map_or(usize::MAX, |place| place + 1) };
    row(ui, here, &name, "", |ui, here| {
        if one_of_said(ui, &name, &mut place, &names) {
            let id = place.checked_sub(1).map_or(setting.kind.0, |place| known[place].0.as_str());
            here.set_text(setting, id);
        }
    });
}

/// What the desktop itself speaks.
const OURS: [&str; 15] = [
    "ar_EG", "de_DE", "en_US", "es_ES", "fr_FR", "hi_IN", "id_ID", "ja_JP", "ko_KR", "pt_BR", "ru_RU", "th_TH",
    "vi_VN", "zh_CN", "zh_TW",
];

/// Those that are installed. Where the system has no list, any of them works: then it is those of the desktop itself.
fn read() -> Vec<(String, String)> {
    let listed = Command::new("locale").arg("-a").output().map(|out| out.stdout).unwrap_or_default();
    let mut all = installed(&String::from_utf8_lossy(&listed));
    if all.is_empty() {
        all = installed(&OURS.map(|name| format!("{name}.UTF-8")).join("\n"));
    }
    all
}

fn installed(text: &str) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = text
        .lines()
        .filter_map(|line| {
            let (place, end) = line.trim().split_once('.')?;
            let end = end.split_once('@').map_or((end, ""), |(end, kind)| (end, kind));
            if !["utf8", "UTF-8"].contains(&end.0) || !place.contains('_') {
                return None;
            }
            let kind = if end.1.is_empty() { String::new() } else { format!("@{}", end.1) };
            let (code, country) = place.split_once('_')?;
            let name = NAMES.iter().find(|(known, _)| *known == code).map_or(code, |(_, name)| name);
            Some((format!("{place}.UTF-8{kind}"), format!("{name} ({country}{kind})")))
        })
        .collect();
    all.sort_by(|(_, one), (_, other)| one.cmp(other));
    all.dedup();
    all
}

/// Each in its own words, so that everybody finds their own.
const NAMES: [(&str, &str); 48] = [
    ("ar", "العربية"),
    ("bg", "Български"),
    ("bn", "বাংলা"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("es", "Español"),
    ("et", "Eesti"),
    ("eu", "Euskara"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fil", "Filipino"),
    ("fr", "Français"),
    ("gl", "Galego"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hr", "Hrvatski"),
    ("hu", "Magyar"),
    ("id", "Indonesia"),
    ("is", "Íslenska"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("km", "ខ្មែរ"),
    ("ko", "한국어"),
    ("lo", "ລາວ"),
    ("lt", "Lietuvių"),
    ("lv", "Latviešu"),
    ("ms", "Melayu"),
    ("my", "မြန်မာ"),
    ("nb", "Norsk bokmål"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("sk", "Slovenčina"),
    ("sl", "Slovenščina"),
    ("sr", "Српски"),
    ("sv", "Svenska"),
    ("ta", "தமிழ்"),
    ("th", "ไทย"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("vi", "Tiếng Việt"),
    ("zh", "中文"),
];

#[cfg(test)]
mod tests {
    use super::installed;

    #[test]
    fn only_languages_in_unicode_are_offered() {
        let text = "C\nC.utf8\nPOSIX\nde_DE\nde_DE.iso88591\nsr_RS.utf8@latin\nth_TH.utf8\nxx_YY.utf8\n";
        let is = [("xx_YY.UTF-8", "xx (YY)"), ("sr_RS.UTF-8@latin", "Српски (RS@latin)"), ("th_TH.UTF-8", "ไทย (TH)")];
        assert_eq!(installed(text), is.map(|(id, name)| (id.to_string(), name.to_string())));
    }
}
