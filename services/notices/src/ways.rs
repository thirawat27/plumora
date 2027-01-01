//! What somebody has chosen for the notices.

use plumora_link::Sender;

/// What becomes of the notices of a program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Usual,
    /// They pop up also while nobody wants to be disturbed.
    Always,
    /// They are only kept in the list.
    List,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ways {
    /// Nobody wants to be disturbed.
    pub is_quiet: bool,
    /// The same every day, from the first of these hours until the second.
    pub hours: Option<(u8, u8)>,
    /// Also as long as others see the screen.
    pub while_shown: bool,
    /// How long one is on the screen, in seconds.
    pub seconds: u32,
    /// By the names of the programs.
    pub programs: Vec<(String, Way)>,
}

impl Default for Ways {
    fn default() -> Self {
        Self { is_quiet: false, hours: None, while_shown: true, seconds: 6, programs: Vec::new() }
    }
}

impl Ways {
    pub(crate) fn is_quiet_at(&self, hour: u8) -> bool {
        let is_night = self.hours.is_some_and(|(from, until)| {
            if from <= until { (from..until).contains(&hour) } else { hour >= from || hour < until }
        });
        self.is_quiet || is_night
    }

    pub(crate) fn of(&self, sender: &Sender) -> Way {
        let is_it = |name: &str| name.eq_ignore_ascii_case(&sender.program) || name.eq_ignore_ascii_case(&sender.name);
        self.programs.iter().find(|(name, _)| is_it(name)).map(|(_, way)| *way).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::Sender;

    use super::{Way, Ways};

    #[test]
    fn quiet_hours_can_go_over_midnight() {
        let quiet = |hours, hour| Ways { hours, ..Ways::default() }.is_quiet_at(hour);
        assert!([22, 23, 0, 6].iter().all(|hour| quiet(Some((22, 7)), *hour)));
        assert!([7, 12, 21].iter().all(|hour| !quiet(Some((22, 7)), *hour)));
        assert!(quiet(Some((9, 12)), 9) && !quiet(Some((9, 12)), 12) && !quiet(Some((9, 9)), 9));
        assert!(!quiet(None, 3) && Ways { is_quiet: true, ..Ways::default() }.is_quiet_at(12));
    }

    #[test]
    fn a_program_has_its_own_way_by_either_name() {
        let ways = Ways { programs: vec![("org.a.Mail".into(), Way::List)], ..Ways::default() };
        let sender = |program: &str, name: &str| Sender { program: program.into(), name: name.into() };
        assert_eq!(ways.of(&sender("org.a.mail", "Mail")), Way::List);
        assert_eq!(ways.of(&sender("mail-helper", "org.a.Mail")), Way::List);
        assert_eq!(ways.of(&sender("org.a.Mailer", "Mail")), Way::Usual);
    }
}
