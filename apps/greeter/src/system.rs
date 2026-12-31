//! What the computer says about its keyboard and its language, in the files that nearly every distribution has. The login
//! screen has nobody else who tells it.

use std::fs;

/// Each has the same words behind other names. The first one that is there counts.
const KEYBOARDS: [&str; 3] = ["/etc/X11/xorg.conf.d/00-keyboard.conf", "/etc/default/keyboard", "/etc/vconsole.conf"];
const LANGUAGES: [&str; 2] = ["/etc/locale.conf", "/etc/default/locale"];
/// One of these says in which language everything is.
const SPOKEN: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// In the words of XKB, such as `us,th`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keyboard {
    pub layout: String,
    pub variant: String,
    pub options: String,
}

/// Nothing if somebody has already told XKB, or nobody knows.
pub fn keyboard() -> Option<Keyboard> {
    if std::env::var_os("XKB_DEFAULT_LAYOUT").is_some_and(|it| !it.is_empty()) {
        return None;
    }
    KEYBOARDS.iter().filter_map(|place| fs::read_to_string(place).ok()).find_map(|text| read_keyboard(&text))
}

/// For the variables of the programs. Nothing if they have a language already.
pub fn language() -> Vec<(String, String)> {
    let has_one = SPOKEN.iter().any(|name| std::env::var_os(name).is_some_and(|it| !it.is_empty()));
    let text = LANGUAGES.iter().filter(|_| !has_one).find_map(|place| fs::read_to_string(place).ok());
    text.map(|text| read_language(&text)).unwrap_or_default()
}

/// `XKBLAYOUT="us,th"`, or `Option "XkbLayout" "us,th"` as an X server reads it.
fn read_keyboard(text: &str) -> Option<Keyboard> {
    let of_server = |line: &str| {
        let mut words = line.strip_prefix("Option")?.split('"').skip(1).step_by(2);
        Some((words.next()?.to_uppercase(), words.next()?.to_string()))
    };
    let mut keyboard = Keyboard::default();
    for (name, value) in text.lines().map(str::trim).filter_map(|line| of_server(line).or_else(|| set(line))) {
        // It becomes a line of another file.
        if !value.chars().all(|sign| sign.is_ascii_alphanumeric() || "_-,:() +".contains(sign)) {
            continue;
        }
        match name.as_str() {
            "XKBLAYOUT" => keyboard.layout = value,
            "XKBVARIANT" => keyboard.variant = value,
            "XKBOPTIONS" => keyboard.options = value,
            _ => {}
        }
    }
    (!keyboard.layout.is_empty()).then_some(keyboard)
}

fn read_language(text: &str) -> Vec<(String, String)> {
    let is_language = |name: &str| name.starts_with("LC_") || ["LANG", "LANGUAGE"].contains(&name);
    text.lines().map(str::trim).filter_map(set).filter(|(name, _)| is_language(name)).collect()
}

/// `NAME="value"`, as a shell reads it.
fn set(line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once('=')?;
    let value = value.trim();
    let bare = ['"', '\''].iter().find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote));
    Some((name.trim().to_string(), bare.unwrap_or(value).to_string()))
}

#[cfg(test)]
mod tests {
    use super::{Keyboard, read_keyboard, read_language};

    #[test]
    fn the_keyboard_is_known_from_every_kind_of_file() {
        let is = Some(Keyboard {
            layout: "us,th".into(),
            variant: "dvorak,".into(),
            options: "grp:alt_shift_toggle".into(),
        });
        let server = "Section \"InputClass\"\n  Identifier \"keyboard\"\n  Option \"XkbLayout\" \"us,th\"\n\
                      \tOption \"XkbVariant\" \"dvorak,\"\n Option \"XkbOptions\" \"grp:alt_shift_toggle\"\nEndSection\n";
        assert_eq!(read_keyboard(server), is);
        let shell = "# a comment\nXKBMODEL=pc105\nXKBLAYOUT=\"us,th\"\nXKBVARIANT='dvorak,'\n\
                     XKBOPTIONS=grp:alt_shift_toggle\n";
        assert_eq!(read_keyboard(shell), is);
        for none in ["", "KEYMAP=us\n", "XKBLAYOUT=\n", "XKBLAYOUT=\"us=x\"\n", "Option \"XkbLayout\"\n"] {
            assert_eq!(read_keyboard(none), None, "{none}");
        }
    }

    #[test]
    fn only_the_language_is_taken() {
        let text = "LANG=\"th_TH.UTF-8\"\n#LC_ALL=C\nPATH=/x\nLC_TIME=en_GB.UTF-8\n";
        let all = [("LANG", "th_TH.UTF-8"), ("LC_TIME", "en_GB.UTF-8")];
        assert_eq!(read_language(text), all.map(|(name, value)| (name.to_string(), value.to_string())));
    }
}
