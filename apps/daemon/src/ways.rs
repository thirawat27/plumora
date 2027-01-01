//! What the settings say about the notices, about what is old, and about how programs of others look.

use plumora_files::Rules;
use plumora_guests::Look;
use plumora_notices::{Way, Ways};
use plumora_settings::{
    ACCENT, BUTTONS, CLEAN_DOWNLOADS, CLEAN_KEPT, CLEAN_TRASH, CONTRAST, DARK, End, FILL_BUTTON, FONT, GUESTS,
    HIDE_BUTTON, ICONS, NOTICE_PROGRAMS, NOTICE_SECONDS, POINTER_SIZE, POINTER_THEME, QUIET, QUIET_FROM, QUIET_HOURS,
    QUIET_SHOWN, QUIET_UNTIL, Rule, STILL, Settings,
};
use plumora_words::Language;

pub fn ways(settings: &Settings) -> Ways {
    let hour = |setting| settings.get(setting) as u8;
    let way = |rule| match rule {
        Rule::Usual => Way::Usual,
        Rule::Always => Way::Always,
        Rule::List => Way::List,
        Rule::Never => Way::Nothing,
    };
    Ways {
        is_quiet: settings.get(&QUIET),
        hours: settings.get(&QUIET_HOURS).then(|| (hour(&QUIET_FROM), hour(&QUIET_UNTIL))),
        while_shown: settings.get(&QUIET_SHOWN),
        seconds: settings.get(&NOTICE_SECONDS) as u32,
        programs: settings.get(&NOTICE_PROGRAMS).into_iter().map(|(name, rule)| (name, way(rule))).collect(),
    }
}

pub fn old(settings: &Settings) -> Rules {
    let days = |setting| settings.get(setting) as u32;
    Rules { trash: days(&CLEAN_TRASH), downloads: days(&CLEAN_DOWNLOADS), kept: days(&CLEAN_KEPT) }
}

/// Nothing if they are to look as they do elsewhere.
pub fn look(settings: &Settings) -> Option<Look> {
    let accent = settings.get(&ACCENT);
    let is_dark = settings.get(&DARK);
    let color = accent.colors()[usize::from(is_dark)];
    let part = |place: u32| f64::from(color >> place & 0xFF) / 255.0;
    let pointer = settings.get(&POINTER_THEME);
    let is_from_right = Language::of_session().is_from_right();
    let at_start = match settings.get(&BUTTONS) {
        End::Usual => false,
        end => (end == End::Left) != is_from_right,
    };
    settings.get(&GUESTS).then(|| Look {
        is_dark,
        accent: (ACCENT.kind.name(&accent), [part(16), part(8), part(0)]),
        contrast: settings.get(&CONTRAST),
        is_still: settings.get(&STILL),
        font: settings.get(&FONT),
        icons: settings.get(&ICONS),
        pointer: (pointer != POINTER_THEME.kind.0).then_some(pointer),
        pointer_size: settings.get(&POINTER_SIZE),
        buttons: (at_start, settings.get(&HIDE_BUTTON), settings.get(&FILL_BUTTON)),
    })
}

#[cfg(test)]
mod tests {
    use plumora_notices::{Way, Ways};
    use plumora_settings::Settings;

    use super::{look, ways};

    #[test]
    fn programs_of_others_look_the_same() {
        let look = look(&Settings::read("[look]\naccent = \"blue\"\n")).unwrap();
        assert_eq!((look.accent.0, look.accent.1[2], look.pointer), ("blue", 228.0 / 255.0, None));
        assert_eq!(super::look(&Settings::read("[look]\nprograms = false\n")), None);
    }

    #[test]
    fn nothing_chosen_is_as_usual() {
        assert_eq!(ways(&Settings::read("")), Ways::default());
        let text = "[notices]\nquiet_hours = true\nquiet_from = 23\nseconds = 9\nprograms = [\"mail = never\"]";
        let wanted = Ways {
            is_quiet: false,
            hours: Some((23, 7)),
            while_shown: true,
            seconds: 9,
            programs: vec![("mail".to_string(), Way::Nothing)],
        };
        assert_eq!(ways(&Settings::read(text)), wanted);
    }
}
