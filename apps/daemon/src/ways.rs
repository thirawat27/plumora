//! What the settings say about the notices, and about what is old.

use plumora_files::Rules;
use plumora_notices::{Way, Ways};
use plumora_settings::{
    CLEAN_DOWNLOADS, CLEAN_KEPT, CLEAN_TRASH, NOTICE_PROGRAMS, NOTICE_SECONDS, QUIET, QUIET_FROM, QUIET_HOURS,
    QUIET_UNTIL, Rule, Settings,
};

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
        seconds: settings.get(&NOTICE_SECONDS) as u32,
        programs: settings.get(&NOTICE_PROGRAMS).into_iter().map(|(name, rule)| (name, way(rule))).collect(),
    }
}

pub fn old(settings: &Settings) -> Rules {
    let days = |setting| settings.get(setting) as u32;
    Rules { trash: days(&CLEAN_TRASH), downloads: days(&CLEAN_DOWNLOADS), kept: days(&CLEAN_KEPT) }
}

#[cfg(test)]
mod tests {
    use plumora_notices::{Way, Ways};
    use plumora_settings::Settings;

    use super::ways;

    #[test]
    fn nothing_chosen_is_as_usual() {
        assert_eq!(ways(&Settings::read("")), Ways::default());
        let text = "[notices]\nquiet_hours = true\nquiet_from = 23\nseconds = 9\nprograms = [\"mail = never\"]";
        let wanted = Ways {
            is_quiet: false,
            hours: Some((23, 7)),
            seconds: 9,
            programs: vec![("mail".to_string(), Way::Nothing)],
        };
        assert_eq!(ways(&Settings::read(text)), wanted);
    }
}
