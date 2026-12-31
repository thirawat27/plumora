//! What the clock of the bar says.

use std::time::Duration;

use jiff::ZonedDateTime;

pub struct Now(ZonedDateTime);

impl Now {
    pub fn read() -> Self {
        Self(ZonedDateTime::now())
    }

    pub fn time(&self) -> String {
        self.0.strftime("%H:%M").to_string()
    }

    pub fn date(&self) -> String {
        self.0.strftime("%A, %-d %B %Y").to_string()
    }

    /// Until the next minute begins, and never nothing.
    pub fn rest(&self) -> Duration {
        const MINUTE: Duration = Duration::from_secs(60);
        let gone = Duration::new(self.0.second().unsigned_abs().into(), self.0.subsec_nanosecond().unsigned_abs());
        MINUTE.saturating_sub(gone).max(Duration::from_millis(1))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Now;

    fn at(text: &str) -> Now {
        Now(text.parse().unwrap())
    }

    #[test]
    fn it_says_the_time_and_the_date() {
        let now = at("2026-12-28T09:05:59.75+07:00[Asia/Bangkok]");
        assert_eq!((now.time().as_str(), now.date().as_str()), ("09:05", "Monday, 28 December 2026"));
        assert_eq!(now.rest(), Duration::from_millis(250));
        assert_eq!(at("2026-01-01T00:00:00+07:00[Asia/Bangkok]").rest(), Duration::from_secs(60));
    }
}
