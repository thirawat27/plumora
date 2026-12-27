//! What the messages of each program may do, and when all of them wait.

use super::marks;
use crate::shell::{keep, kept};
use std::path::PathBuf;

const FILE: &str = "message-programs";

/// So many programs are remembered. The oldest that nobody has changed goes first.
const MOST: usize = 60;

/// What the person allows a program.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rule {
    pub is_allowed: bool,
    /// Whether its messages pop up, or only wait in the list.
    pub pops_up: bool,
    pub sounds: bool,
    /// Whether the lock screen shows what they say.
    pub is_public: bool,
    /// Whether they come also when the person wants to be left alone.
    pub breaks_in: bool,
}

impl Default for Rule {
    fn default() -> Self {
        Self { is_allowed: true, pops_up: true, sounds: true, is_public: false, breaks_in: false }
    }
}

/// A part of a rule, and its name in the file.
pub type Part = (&'static str, fn(&mut Rule) -> &mut bool);

pub const PARTS: [Part; 5] = [
    ("allowed", |rule| &mut rule.is_allowed),
    ("popup", |rule| &mut rule.pops_up),
    ("sound", |rule| &mut rule.sounds),
    ("lock-screen", |rule| &mut rule.is_public),
    ("breaks-in", |rule| &mut rule.breaks_in),
];

impl Rule {
    pub fn is(mut self, part: usize) -> bool {
        PARTS.get(part).is_some_and(|(_, value)| *value(&mut self))
    }

    pub fn set(&mut self, part: usize, on: bool) {
        if let Some((_, value)) = PARTS.get(part) {
            *value(self) = on;
        }
    }

    fn text(self) -> String {
        let is_on = |part: &usize| self.is(*part);
        let names: Vec<&str> = (0..PARTS.len()).filter(is_on).map(|part| PARTS[part].0).collect();
        names.join(",")
    }

    fn read(text: &str) -> Self {
        let mut rule = Self::default();
        for (name, value) in PARTS {
            *value(&mut rule) = text.split(',').any(|word| word == name);
        }
        rule
    }
}

/// A program that has sent something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sender {
    /// The name of its file, or what it calls itself.
    pub key: String,
    /// For people.
    pub name: String,
    pub logo: Option<PathBuf>,
}

/// The programs that have sent something, the newest last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules(Vec<(Sender, Rule)>);

impl Rules {
    pub fn load() -> Self {
        kept(FILE).map(|text| Self::read(&text)).unwrap_or_default()
    }

    pub fn save(&self) {
        keep(FILE, &self.text());
    }

    fn read(text: &str) -> Self {
        let line = |line: &str| {
            let mut parts = line.split('\t');
            let (key, name) = (marks::line(parts.next()?, 100), marks::line(parts.next()?, 100));
            let rule = Rule::read(parts.next()?);
            let logo = parts.next().map(PathBuf::from).filter(|logo| logo.is_absolute());
            (!key.is_empty()).then_some((Sender { key, name, logo }, rule))
        };
        Self(text.lines().filter_map(line).take(MOST).collect())
    }

    fn text(&self) -> String {
        let line = |(sender, rule): &(Sender, Rule)| {
            // A path with such a sign would become two lines.
            let logo = sender.logo.as_ref().and_then(|logo| logo.to_str());
            let logo = logo.filter(|logo| !logo.contains(char::is_control)).unwrap_or_default();
            format!("{}\t{}\t{}\t{logo}\n", sender.key, sender.name, rule.text())
        };
        self.0.iter().map(line).collect()
    }

    pub fn of(&self, key: &str) -> Rule {
        self.0.iter().find(|(sender, _)| sender.key == key).map_or(Rule::default(), |(_, rule)| *rule)
    }

    pub fn all(&self) -> &[(Sender, Rule)] {
        &self.0
    }

    /// Remembers a program. Says whether that is new.
    pub fn learn(&mut self, sender: &Sender) -> bool {
        if sender.key.is_empty() {
            return false;
        }
        if let Some((known, _)) = self.0.iter_mut().find(|(known, _)| known.key == sender.key) {
            let is_new = known != sender;
            *known = sender.clone();
            return is_new;
        }
        if self.0.len() >= MOST {
            let Some(old) = self.0.iter().position(|(_, rule)| *rule == Rule::default()) else {
                return false;
            };
            self.0.remove(old);
        }
        self.0.push((sender.clone(), Rule::default()));
        true
    }

    pub fn set(&mut self, key: &str, part: usize, on: bool) {
        if let Some((_, rule)) = self.0.iter_mut().find(|(sender, _)| sender.key == key) {
            rule.set(part, on);
        }
    }
}

/// When messages wait in the list by themselves.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Rest {
    /// From one minute of the day to another, which can be on the next day.
    pub times: Option<(u32, u32)>,
    /// While a program fills the screen.
    pub when_full: bool,
    /// While others see the screen.
    pub when_shared: bool,
}

impl Rest {
    pub fn is_time(&self, minute: u32) -> bool {
        self.times.is_some_and(|(from, to)| {
            if from <= to { (from..to).contains(&minute) } else { minute >= from || minute < to }
        })
    }
}

/// How a message comes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Way {
    pub pops_up: bool,
    pub sounds: bool,
}

impl Way {
    /// What is urgent comes also while the person wants to be left alone, but without a sound.
    pub fn new(rule: Rule, urgency: u8, is_quiet: bool) -> Self {
        let pops_up = rule.pops_up && (!is_quiet || urgency == 2 || rule.breaks_in);
        // What has little to say makes no noise.
        let sounds = pops_up && rule.sounds && urgency > 0 && (!is_quiet || rule.breaks_in);
        Self { pops_up, sounds }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sender(key: &str) -> Sender {
        Sender { key: key.to_string(), name: key.to_uppercase(), logo: None }
    }

    #[test]
    fn a_rule_is_kept_as_words() {
        let mut rules = Rules::default();
        assert!(rules.learn(&sender("org.a.Mail")) && !rules.learn(&sender("org.a.Mail")));
        let logo = Some(PathBuf::from("/a b.png"));
        assert!(rules.learn(&Sender { logo, ..sender("game") }));
        rules.set("game", 1, false);
        rules.set("game", 4, true);
        let text = "org.a.Mail\tORG.A.MAIL\tallowed,popup,sound\t\n\
                    game\tGAME\tallowed,sound,breaks-in\t/a b.png\n";
        assert_eq!(rules.text(), text);
        assert_eq!(Rules::read(text), rules);
        assert_eq!(rules.of("nobody"), Rule::default());
        assert_eq!(Rules::read("\n\t\t\nonly a name\na\tb\n"), Rules::default());
    }

    #[test]
    fn not_every_name_is_remembered() {
        let mut rules = Rules::default();
        rules.learn(&sender("first"));
        rules.set("first", 0, false);
        for number in 0..1_000 {
            rules.learn(&sender(&number.to_string()));
        }
        assert_eq!(rules.all().len(), MOST);
        assert!(!rules.of("first").is_allowed && rules.all().last().unwrap().0.key == "999");
    }

    #[test]
    fn a_night_goes_over_midnight() {
        let rest = |from: u32, to: u32| Rest { times: Some((from * 60, to * 60)), ..Default::default() };
        let is_time = |rest: Rest| [0, 6, 7, 12, 22, 23].map(|hour| rest.is_time(hour * 60));
        assert_eq!(is_time(rest(22, 7)), [true, true, false, false, true, true]);
        assert_eq!(is_time(rest(7, 22)), [false, false, true, true, false, false]);
        assert_eq!(is_time(rest(7, 7)), [false; 6]);
        assert_eq!(is_time(Rest::default()), [false; 6]);
    }

    #[test]
    fn what_is_urgent_comes_through() {
        let (rule, comes) = (Rule::default(), |pops_up, sounds| Way { pops_up, sounds });
        assert_eq!(Way::new(rule, 1, false), comes(true, true));
        assert_eq!(Way::new(rule, 0, false), comes(true, false));
        assert_eq!(Way::new(rule, 1, true), comes(false, false));
        assert_eq!(Way::new(rule, 2, true), comes(true, false));
        assert_eq!(Way::new(Rule { breaks_in: true, ..rule }, 1, true), comes(true, true));
        assert_eq!(Way::new(Rule { pops_up: false, ..rule }, 2, false), comes(false, false));
        assert_eq!(Way::new(Rule { sounds: false, ..rule }, 2, false), comes(true, false));
    }
}
