//! The settings of the notices.

use toml_edit::Value;

use crate::kinds::{Choice, Kind, Number, Switch};
use crate::setting::Setting;

/// Nobody wants to be disturbed.
pub static QUIET: Setting<Switch> = Setting { name: "notices.quiet", kind: Switch(false) };

/// The same every day between two hours.
pub static QUIET_HOURS: Setting<Switch> = Setting { name: "notices.quiet_hours", kind: Switch(false) };
pub static QUIET_FROM: Setting<Number> =
    Setting { name: "notices.quiet_from", kind: Number { usual: 22, least: 0, most: 23 } };
pub static QUIET_UNTIL: Setting<Number> =
    Setting { name: "notices.quiet_until", kind: Number { usual: 7, least: 0, most: 23 } };

/// What is private does not pop up while others see the screen, or in a video.
pub static QUIET_SHOWN: Setting<Switch> = Setting { name: "notices.quiet_shown", kind: Switch(true) };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeCorner {
    /// Below, where lines end in the language of the desktop.
    Usual,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Where they pop up.
pub static NOTICE_CORNER: Setting<Choice<NoticeCorner>> = Setting {
    name: "notices.corner",
    kind: Choice(&[
        ("usual", NoticeCorner::Usual),
        ("top-left", NoticeCorner::TopLeft),
        ("top-right", NoticeCorner::TopRight),
        ("bottom-left", NoticeCorner::BottomLeft),
        ("bottom-right", NoticeCorner::BottomRight),
    ]),
};

/// How long they stay, in seconds.
pub static NOTICE_SECONDS: Setting<Number> =
    Setting { name: "notices.seconds", kind: Number { usual: 6, least: 2, most: 60 } };

/// Whether they show over a window that fills its screen. Urgent ones always do.
pub static NOTICE_FULLSCREEN: Setting<Switch> = Setting { name: "notices.fullscreen", kind: Switch(false) };

/// Which programs may pop up, apart from those for which it is as usual.
pub static NOTICE_PROGRAMS: Setting<Rules> = Setting { name: "notices.programs", kind: Rules };

/// What becomes of the notices of a program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    #[default]
    Usual,
    /// Also while nobody wants to be disturbed.
    Always,
    /// Without popping up.
    List,
    Never,
}

const RULES: [(&str, Rule); 4] =
    [("usual", Rule::Usual), ("always", Rule::Always), ("list", Rule::List), ("never", Rule::Never)];

/// Lines such as `org.gnome.Geary = list`, and none twice for the same program.
pub struct Rules;

impl Kind for Rules {
    type Is = Vec<(String, Rule)>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let mut rules = Self::Is::new();
        for value in value.as_array()? {
            // A program can call itself anything.
            let (name, word) = value.as_str()?.rsplit_once('=')?;
            let (name, word) = (name.trim(), word.trim());
            let (_, rule) = RULES.into_iter().find(|(known, _)| *known == word)?;
            if name.is_empty() || name.contains(['\n', '\r']) {
                return None;
            }
            if !rules.iter().any(|(known, _)| known == name) {
                rules.push((name.into(), rule));
            }
        }
        Some(rules)
    }

    fn write(&self, is: &Self::Is) -> Value {
        let word = |rule: &Rule| RULES.iter().find(|(_, one)| one == rule).unwrap_or(&RULES[0]).0;
        is.iter().map(|(name, rule)| format!("{name} = {}", word(rule))).collect::<toml_edit::Array>().into()
    }

    /// With commas between them, or as it stands in the file.
    fn typed(&self, word: &str) -> Option<Self::Is> {
        match word.parse::<Value>() {
            Ok(value) if value.is_array() => self.read(&value),
            _ => self.read(&word.split(',').collect::<toml_edit::Array>().into()),
        }
    }

    fn allowed(&self) -> String {
        let words = RULES.map(|(word, _)| word).join(", ");
        format!("programs with one of {words} behind each, such as org.gnome.Geary=list,firefox=never")
    }
}

#[cfg(test)]
mod tests {
    use super::{Rule, Rules};
    use crate::kinds::Kind;

    #[test]
    fn a_rule_is_read_as_it_is_written() {
        let rules = Rules.typed("org.a.Mail=list, a = b=never,org.a.Mail=always").unwrap();
        assert_eq!(rules, [("org.a.Mail".to_string(), Rule::List), ("a = b".to_string(), Rule::Never)]);
        assert_eq!(Rules.read(&Rules.write(&rules)), Some(rules.clone()));
        assert_eq!(Rules.typed(&Rules.write(&rules).to_string()), Some(rules));
        assert_eq!(Rules.typed("[]"), Some(Vec::new()));
        for wrong in ["mail", "mail=loud", "=never", "[1]"] {
            assert_eq!(Rules.typed(wrong), None, "{wrong}");
        }
    }
}
