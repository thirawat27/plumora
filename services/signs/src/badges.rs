//! The numbers on the buttons of programs, which most of them know from the launcher of Unity.

use std::collections::HashMap;

use plumora_link::Badge;
use zbus::Variant;

/// The interface of the signal, and the program that shows what it says.
pub const NAME: &str = "com.canonical.Unity.LauncherEntry";
pub const LAUNCHER: &str = "com.canonical.Unity";

/// More programs than these do not count something.
const MOST: usize = 60;

#[derive(Default)]
pub struct Badges(Vec<Kept>);

struct Kept {
    program: String,
    /// Who has sent it, on the bus.
    from: String,
    count: u32,
    has_count: bool,
    done: u8,
    has_done: bool,
    calls: bool,
}

impl Badges {
    /// Only those on which there is something to see.
    pub fn all(&self) -> Vec<Badge> {
        let badge = |kept: &Kept| Badge {
            program: kept.program.clone(),
            count: Some(kept.count).filter(|count| kept.has_count && *count > 0),
            done: kept.has_done.then_some(kept.done),
            calls: kept.calls,
        };
        let is_seen = |badge: &Badge| badge.count.is_some() || badge.done.is_some() || badge.calls;
        self.0.iter().map(badge).filter(is_seen).collect()
    }

    /// A program tells only what has changed.
    pub fn take(&mut self, program: &str, values: &HashMap<String, Variant<'_>>, from: &str) {
        let program = program.strip_prefix("application://").unwrap_or(program);
        let program = program.strip_suffix(".desktop").unwrap_or(program);
        if program.is_empty() || program.len() > 200 || program.contains(char::is_control) {
            return;
        }
        let place = self.0.iter().position(|kept| kept.program == program).unwrap_or(self.0.len());
        if place == MOST {
            return;
        }
        if place == self.0.len() {
            let program = program.to_string();
            let new = Kept {
                program,
                from: String::new(),
                count: 0,
                has_count: false,
                done: 0,
                has_done: false,
                calls: false,
            };
            self.0.push(new);
        }
        let kept = &mut self.0[place];
        kept.from = from.to_string();
        for (name, value) in values {
            match (name.as_str(), value) {
                ("count", Variant::I64(count)) => kept.count = (*count).clamp(0, i64::from(u32::MAX)) as u32,
                ("count", Variant::I32(count)) => kept.count = (*count).max(0) as u32,
                ("count-visible", Variant::Bool(is)) => kept.has_count = *is,
                ("progress", Variant::F64(part)) if part.is_finite() => {
                    kept.done = (part.clamp(0.0, 1.0) * 100.0).round() as u8;
                }
                ("progress-visible", Variant::Bool(is)) => kept.has_done = *is,
                ("urgent", Variant::Bool(is)) => kept.calls = *is,
                _ => {}
            }
        }
    }

    /// A program has left the bus, and what it said goes with it.
    pub fn left(&mut self, from: &str) {
        self.0.retain(|kept| kept.from != from);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use plumora_link::Badge;
    use zbus::Variant;

    use super::{Badges, MOST};

    fn values(all: Vec<(&str, Variant<'static>)>) -> HashMap<String, Variant<'static>> {
        all.into_iter().map(|(name, value)| (name.to_string(), value)).collect()
    }

    #[test]
    fn a_program_tells_only_what_has_changed() {
        let mut badges = Badges::default();
        let mail = "application://mail.desktop";
        badges.take(mail, &values(vec![("count", Variant::new(3_i64)), ("count-visible", Variant::new(true))]), ":1.1");
        badges.take(
            mail,
            &values(vec![("progress", Variant::new(0.256)), ("progress-visible", Variant::new(true))]),
            ":1.1",
        );
        let is = Badge { program: "mail".into(), count: Some(3), done: Some(26), calls: false };
        assert_eq!(badges.all(), [is]);
        let hides = vec![("count-visible", Variant::new(false)), ("progress-visible", Variant::new(false))];
        badges.take(mail, &values(hides), ":1.1");
        assert_eq!(badges.all(), []);
        badges.take(mail, &values(vec![("urgent", Variant::new(true))]), ":1.1");
        assert!(badges.all()[0].calls);
        badges.left(":1.1");
        assert_eq!(badges.all(), []);
    }

    #[test]
    fn nonsense_does_no_harm() {
        let mut badges = Badges::default();
        let odd = vec![
            ("count", Variant::new(-4_i64)),
            ("count-visible", Variant::new(true)),
            ("progress", Variant::new(f64::NAN)),
        ];
        badges.take("a", &values(odd), ":1.1");
        badges.take("", &values(vec![("urgent", Variant::new(true))]), ":1.1");
        assert_eq!(badges.all(), []);
        for number in 0..500 {
            badges.take(&format!("p{number}"), &values(vec![("urgent", Variant::new(true))]), ":1.2");
        }
        assert!(badges.all().len() < MOST + 1);
    }
}
