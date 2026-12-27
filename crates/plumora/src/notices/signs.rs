//! What programs put beside their icons on the bar: a number, how far something is, and that they need the
//! person. Most of them know it as the launcher of Unity.

use super::wire;

const MOST: usize = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sign {
    /// Who has sent it, on the bus.
    from: String,
    count: u32,
    has_count: bool,
    part: f32,
    has_part: bool,
    pub is_urgent: bool,
}

impl Sign {
    pub fn count(&self) -> Option<u32> {
        (self.has_count && self.count > 0).then_some(self.count)
    }

    /// How far something is, from 0 to 1.
    pub fn part(&self) -> Option<f32> {
        self.has_part.then_some(self.part)
    }
}

/// With the names of the files of the programs.
#[derive(Default)]
pub struct Signs(Vec<(String, Sign)>);

impl Signs {
    pub fn all(&self) -> &[(String, Sign)] {
        &self.0
    }

    /// Takes a new sign. Says whether anything is different now.
    pub fn take(&mut self, new: &wire::Sign, from: &str) -> bool {
        let name = new.program.strip_prefix("application://").unwrap_or(new.program);
        let name = name.strip_suffix(".desktop").unwrap_or(name);
        if name.is_empty() || name.len() > 200 || name.contains(char::is_control) {
            return false;
        }
        let place = self.0.iter().position(|(known, _)| known == name);
        let Some(place) = place.or_else(|| {
            (self.0.len() < MOST).then(|| {
                self.0.push((name.to_string(), Sign::default()));
                self.0.len() - 1
            })
        }) else {
            return false;
        };
        let sign = &mut self.0[place].1;
        let before = sign.clone();
        sign.from = from.to_string();
        if let Some(count) = new.count {
            sign.count = count.clamp(0, i64::from(u32::MAX)) as u32;
        }
        if let Some(part) = new.part.filter(|part| part.is_finite()) {
            // Nobody sees less than a percent.
            sign.part = (part.clamp(0.0, 1.0) * 100.0).round() as f32 / 100.0;
        }
        sign.has_count = new.has_count.unwrap_or(sign.has_count);
        sign.has_part = new.has_part.unwrap_or(sign.has_part);
        sign.is_urgent = new.is_urgent.unwrap_or(sign.is_urgent);
        *sign != before
    }

    /// A program has left the bus, and its signs go with it.
    pub fn left(&mut self, from: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|(_, sign)| sign.from != from);
        self.0.len() != before
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_changes_only_what_it_says() {
        let mut signs = Signs::default();
        let new = || wire::Sign { program: "application://org.a.Mail.desktop", ..Default::default() };
        assert!(signs.take(&wire::Sign { count: Some(3), has_count: Some(true), ..new() }, ":1.2"));
        assert!(signs.take(&wire::Sign { part: Some(0.504), has_part: Some(true), ..new() }, ":1.2"));
        assert!(!signs.take(&wire::Sign { part: Some(0.501), ..new() }, ":1.2"));
        let (name, sign) = &signs.all()[0];
        assert_eq!((name.as_str(), sign.count(), sign.part()), ("org.a.Mail", Some(3), Some(0.5)));
        assert!(signs.take(&wire::Sign { has_count: Some(false), part: Some(f64::NAN), ..new() }, ":1.2"));
        assert_eq!((signs.all()[0].1.count(), signs.all()[0].1.part()), (None, Some(0.5)));
        assert!(!signs.left(":1.3") && signs.left(":1.2") && signs.all().is_empty());
        for number in 0..1_000 {
            signs.take(&wire::Sign { program: &number.to_string(), ..Default::default() }, ":1.2");
        }
        assert_eq!(signs.all().len(), MOST);
    }
}
