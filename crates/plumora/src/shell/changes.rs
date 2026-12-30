//! The settings by their names, for programs: `plumora setting <name> <value>`.

use super::settings::OTHERS;
use super::*;
use crate::setting::{Kind, Setting};
use crate::system::{self, Hands};
use crate::themes;

/// Before the names of the settings of mouse and keyboard.
const INPUT: &str = "input-";

/// Before the names of what happens, each with its sound.
const SOUND: &str = "sound-";

fn is_sound(value: &str) -> bool {
    use undora_shared::events::Sound;
    match Sound::from_text(value) {
        Some(Sound::File(file)) => file.is_file(),
        known => known.is_some(),
    }
}

/// Each as `name=value`.
pub fn all() -> String {
    let hands = Hands::read().text();
    let hands = hands.lines().map(|line| format!("{INPUT}{line}\n"));
    let others = OTHERS.iter().filter_map(|other| {
        let now = other.now?;
        Some(format!("{}={}\n", other.setting.about.name, now()))
    });
    Style::read().text() + &hands.chain(others).collect::<String>()
}

/// Whether a setting can have this value. This does not ask what the others are now: the desktop, which
/// draws meanwhile, would wait for the programs that know it.
pub fn check(name: &str, value: &str) -> Result<(), String> {
    let other = OTHERS.iter().find(|other| other.now.is_some() && other.setting.about.name == name);
    let (is_known, is_possible) = match (other, name.strip_prefix(INPUT)) {
        // A list of minutes is the only one here that has no kind of its own.
        (Some(_), _) if name.starts_with("idle-") => (true, system::read_minutes(value).is_some()),
        (Some(other), _) => {
            (true, other.setting.can_be(value) && (!name.starts_with(SOUND) || is_sound(value)))
        }
        (None, Some(name)) => {
            let is_known = system::INPUT.iter().any(|setting| setting.about.name == name);
            (is_known, Hands::read().with(name, value).is_some())
        }
        (None, None) => {
            let is_known = style::LOOK.iter().any(|setting| setting.about.name == name);
            let new = Style::read().with(name, value);
            (is_known, new.is_some_and(|new| is_there(name, value, &new)))
        }
    };
    if !is_known {
        return Err(format!("there is no setting {name}"));
    }
    if is_possible { Ok(()) } else { Err(format!("{name} cannot be {value:?}")) }
}

/// Whether the pictures and themes that a setting names are on this computer.
fn is_there(name: &str, value: &str, new: &Style) -> bool {
    let is_file = |path: &Path| path.is_absolute() && path.is_file();
    let is_theme = |kind: themes::Kind| value.is_empty() || kind.is_there(value);
    match name {
        "picture" | "picture-evening" => value.is_empty() || is_file(Path::new(value)),
        "pictures" => new.pictures.paths().all(is_file),
        "icon-theme" => is_theme(themes::Kind::Icons),
        "program-theme" => is_theme(themes::Kind::Programs),
        "pointer-theme" => is_theme(themes::Kind::Pointers),
        _ => true,
    }
}

/// The switches among them, by their names and their words.
pub(super) fn switches() -> Vec<(String, Word)> {
    fn of<T>(table: &'static [Setting<T>], start: &str) -> Vec<(String, Word)> {
        let switches = table.iter().filter(|setting| matches!(setting.kind, Kind::Switch(..)));
        switches.map(|setting| (format!("{start}{}", setting.about.name), setting.about.word)).collect()
    }
    let others =
        OTHERS.iter().filter(|other| other.now.is_some() && matches!(other.setting.kind, Kind::Switch(..)));
    let others = others.map(|other| (other.setting.about.name.to_string(), other.setting.about.word));
    let dark = (DARK.to_string(), Word::DarkMode);
    let mut all: Vec<(String, Word)> = std::iter::once(dark).chain(others).collect();
    all.extend(of(style::LOOK, ""));
    all.extend(of(system::INPUT, INPUT));
    all
}

/// The look is no setting in a table, but people turn it like one.
const DARK: &str = "dark";

pub fn is_switch(name: &str) -> bool {
    switches().iter().any(|(known, _)| known == name)
}

impl Shell {
    /// Turns a switch the other way.
    pub fn turn_switch(&mut self, name: &str) {
        if name == DARK {
            return self.set_dark(!self.dark);
        }
        if !is_switch(name) {
            return;
        }
        let other = OTHERS.iter().find(|other| other.setting.about.name == name).and_then(|other| other.now);
        let (name, known) = (name.to_string(), name.to_string());
        // Some of them have to be asked of other programs.
        let now = move || match other {
            Some(now) => now(),
            None => {
                let line = |text: &str| Some(text.strip_prefix(&name)?.strip_prefix('=')?.to_string());
                let hands = Hands::read().text();
                let hands = hands.lines().map(|line| format!("{INPUT}{line}"));
                let style = Style::read().text();
                let mut all = style.lines().map(str::to_string).chain(hands);
                all.find_map(|text| line(&text)).unwrap_or_default()
            }
        };
        // Two different ones are two wishes, and none of them makes the other one old.
        self.worker.ask(&format!("switch {known}"), now, move |shell, now| {
            shell.change_setting(&known, if now == "yes" { "no" } else { "yes" });
        });
    }

    pub fn change_setting(&mut self, name: &str, value: &str) {
        if check(name, value).is_err() {
            return;
        }
        // What the hand has just changed comes first, else one of the two is lost.
        self.settle(true);
        if let Some(name) = name.strip_prefix(INPUT) {
            if let Some(hands) = Hands::read().with(name, value) {
                hands.set();
                self.follow_hands(&hands);
            }
        } else if let Some(style) = self.style.with(name, value) {
            self.take_style(style);
        } else {
            self.change_other(name, value);
        }
        // The window for the settings shows what is so now.
        if self.open == Some(View::Settings) {
            self.read_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_takes_only_what_is_possible() {
        let style = Style::default();
        assert_eq!(style.with("gap", "12").unwrap().gap, 12);
        assert_eq!(style.with("accent", "#2F6FE0").unwrap().accent, 0x2f6fe0);
        assert_eq!(style.with("tiling", "halves").unwrap().tiling, 1);
        assert_eq!(Hands::default().with("speed", "0.5").unwrap().speed, 0.5);
        for (name, value) in [
            ("gap", "400"),
            ("gap", "-1"),
            ("gap", "many"),
            ("clock", "maybe"),
            ("tiling", "spiral"),
            ("accent", "blue"),
            ("nothing", "yes"),
            ("gap", "1\npicture=/etc/passwd"),
            ("font", "a\"/><b"),
        ] {
            assert_eq!(style.with(name, value), None, "{name}={value}");
        }
        assert_eq!(Hands::default().with("caps", "caps:super"), None);
        assert_eq!(Hands::default().with("layouts", "us,$(x)"), None);
    }

    #[test]
    fn every_setting_takes_its_own_value() {
        let style = Style::default();
        for (name, value) in style.text().lines().filter_map(|line| line.split_once('=')) {
            assert_eq!(style.with(name, value).as_ref(), Some(&style), "{name}={value}");
        }
        let hands = Hands { layouts: vec!["us".to_string()], ..Hands::default() };
        for (name, value) in hands.text().lines().filter_map(|line| line.split_once('=')) {
            assert_eq!(hands.with(name, value).as_ref(), Some(&hands), "{name}={value}");
        }
    }
}
