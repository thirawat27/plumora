//! What each program may do with its messages, and the times at which all of them wait.

use super::*;
use crate::notices::PARTS;

/// For people, in the order of `PARTS`.
const WORDS: [Word; PARTS.len()] =
    [Word::SenderAllowed, Word::SenderPopup, Word::SenderSound, Word::SenderPublic, Word::SenderBreaksIn];

const ALLOWED: usize = 0;
const POPUP: usize = 1;
const SOUND: usize = 2;
const PUBLIC: usize = 3;
const BREAKS_IN: usize = 4;

impl Shell {
    /// The programs that have sent something, the newest first.
    pub(super) fn senders(&self) -> Vec<Row> {
        self.notices.programs.iter().map(|(sender, rule)| Row::Sender(sender.clone(), *rule)).collect()
    }

    fn chosen_sender(&self) -> Option<&(Sender, Rule)> {
        self.notices.programs.iter().find(|(sender, _)| sender.key == self.settings.sender)
    }

    pub(super) fn name_of_sender(&self) -> String {
        self.chosen_sender().map_or_else(|| self.name(Word::Messages), |(sender, _)| sender.name.clone())
    }

    /// What the chosen one may do.
    pub(super) fn sender_cards(&self) -> Vec<Card> {
        let Some((_, rule)) = self.chosen_sender() else { return Vec::new() };
        let card = |parts: &[usize]| {
            let row = |part: &usize| Row::Switch(WORDS[*part], rule.is(*part), Act::SenderPart(*part));
            Card { rows: parts.iter().map(row).collect(), note: None }
        };
        let mut cards = vec![card(&[ALLOWED])];
        if rule.is_allowed {
            // Without a popup there is nothing that could make a sound or break in.
            cards.push(card(if rule.pops_up { &[POPUP, SOUND, BREAKS_IN] } else { &[POPUP] }));
            cards.push(card(&[PUBLIC]));
        }
        cards
    }

    pub(super) fn change_sender(&mut self, part: usize) {
        if let Some((sender, rule)) = self.chosen_sender().cloned() {
            self.notices.set_rule(&sender.key, part, !rule.is(part));
        }
    }

    pub(super) fn show_sender(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        number: (usize, usize),
        sender: &Sender,
        rule: Rule,
    ) {
        let r = spot(ui, ("sender", number), row, false);
        if let Some(logo) = sender.logo.as_deref().and_then(|logo| picture(ui, logo)) {
            let place = self.sign_of(row);
            ui.painter().image(place, 0.0, logo);
        }
        let rest = rect(row.min.x + 42.0, row.min.y, row.width() - 42.0, row.height());
        let end = self.name_of(ui, self.turn(row, rest), &sender.name);
        let state = match rule {
            Rule { is_allowed: false, .. } => Word::Off,
            Rule { pops_up: false, .. } => Word::OnlyInList,
            _ => Word::On,
        };
        self.state_and_arrow(ui, row, end, self.say(state));
        if r.clicked {
            self.settings.sender = sender.key.clone();
            self.settings.list = Some(Act::Sender);
        }
    }

    pub(super) fn quiet_times(&self) -> [Row; 2] {
        let row = |word: Word, minute: u32, act: Act| {
            let time = Now::at(i64::from(minute) * 60).time(self.style.half_days);
            self.slider(word, minute, time, act)
        };
        [
            row(Word::QuietFrom, self.style.quiet_from, Act::QuietFrom),
            row(Word::QuietTo, self.style.quiet_to, Act::QuietTo),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_shows_only_what_makes_a_difference() {
        let sender = Sender { key: "mail".to_string(), name: "Mail".to_string(), logo: None };
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.settings.sender = sender.key.clone();
        let mut parts = |rule: Rule| {
            shell.notices.programs = vec![(sender.clone(), rule)];
            let rows = shell.sender_cards().into_iter().flat_map(|card| card.rows);
            rows.map(|row| match row {
                Row::Switch(_, on, Act::SenderPart(part)) => (part, on),
                _ => panic!("there are only switches"),
            })
            .collect::<Vec<_>>()
        };
        let usual = Rule::default();
        assert_eq!(
            parts(usual),
            [(ALLOWED, true), (POPUP, true), (SOUND, true), (BREAKS_IN, false), (PUBLIC, false)]
        );
        assert_eq!(
            parts(Rule { pops_up: false, ..usual }),
            [(ALLOWED, true), (POPUP, false), (PUBLIC, false)]
        );
        assert_eq!(parts(Rule { is_allowed: false, ..usual }), [(ALLOWED, false)]);
        // It can be forgotten while its page is open.
        shell.notices.programs.clear();
        assert!(shell.sender_cards().is_empty());
        assert_eq!(shell.name_of_sender(), "Notifications");
    }
}
