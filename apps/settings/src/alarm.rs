//! An alarm while somebody writes it.

use plumora_look::settings::Alarm;
use plumora_look::words::read_time;

/// One that somebody makes or changes.
#[derive(Clone)]
pub struct Edited {
    /// How it was. Nothing for a new one.
    pub was: Option<Alarm>,
    pub is: Alarm,
    /// What stands in the field for the time.
    pub typed: String,
}

impl Edited {
    pub fn of(was: Option<Alarm>) -> Self {
        let is = was.clone().or_else(|| Alarm::at(7, 0, "")).unwrap_or_default();
        Self { typed: format!("{:02}:{:02}", is.hour, is.minute), was, is }
    }

    /// Nothing while the time is none.
    pub fn to(&self) -> Option<Alarm> {
        let time = read_time(&self.typed)?;
        let (hour, minute) = (time.hour(), time.minute());
        let is_same = (hour, minute) == (self.is.hour, self.is.minute);
        // The day of one that rings once goes with its time: the daemon finds the next one.
        let date = self.is.date.filter(|_| is_same);
        Some(Alarm { hour, minute, is_off: false, date, ..self.is.clone() })
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::Alarm;

    use super::Edited;

    #[test]
    fn one_with_another_time_gets_another_day() {
        let mut edited = Edited::of(Alarm::read("07:30 2027-01-03 off = Flight"));
        assert_eq!(edited.to().map(|to| to.write()).as_deref(), Some("07:30 2027-01-03 = Flight"));
        edited.typed = "8:05".into();
        assert_eq!(edited.to().map(|to| to.write()).as_deref(), Some("08:05 = Flight"));
        for wrong in ["", "x", "25:00", "8:05 mon", "8:05=x"] {
            edited.typed = wrong.into();
            assert_eq!(edited.to(), None, "{wrong}");
        }
    }
}
