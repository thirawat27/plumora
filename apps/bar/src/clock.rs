//! What the clock of the bar says.

use std::time::Duration;

use jiff::ZonedDateTime;
use plumora_look::settings::{BAR_SECONDS, HOURS, Hours, Settings};

pub struct Now {
    time: ZonedDateTime,
    seconds: bool,
    twelve: bool,
}

impl Now {
    pub fn read(settings: &Settings) -> Self {
        Self::at(ZonedDateTime::now(), settings)
    }

    fn at(time: ZonedDateTime, settings: &Settings) -> Self {
        // The usual of English will come from the words, as soon as there are some.
        Self { time, seconds: settings.get(&BAR_SECONDS), twelve: settings.get(&HOURS) == Hours::Twelve }
    }

    pub fn time(&self) -> String {
        let form = match (self.twelve, self.seconds) {
            (false, false) => "%H:%M",
            (false, true) => "%H:%M:%S",
            (true, false) => "%-I:%M %p",
            (true, true) => "%-I:%M:%S %p",
        };
        self.time.strftime(form).to_string()
    }

    pub fn date(&self) -> String {
        self.time.strftime("%A, %-d %B %Y").to_string()
    }

    /// Until it says something else, and never nothing.
    pub fn rest(&self) -> Duration {
        let (whole, second) = if self.seconds { (1, 0) } else { (60, self.time.second().unsigned_abs().into()) };
        let gone = Duration::new(second, self.time.subsec_nanosecond().unsigned_abs());
        Duration::from_secs(whole).saturating_sub(gone).max(Duration::from_millis(1))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use plumora_look::settings::Settings;

    use super::Now;

    fn at(text: &str, settings: &str) -> Now {
        Now::at(text.parse().unwrap(), &Settings::read(settings))
    }

    #[test]
    fn it_says_the_time_and_the_date() {
        let now = at("2026-12-28T09:05:59.75+07:00[Asia/Bangkok]", "");
        assert_eq!((now.time().as_str(), now.date().as_str()), ("09:05", "Monday, 28 December 2026"));
        assert_eq!(now.rest(), Duration::from_millis(250));
        assert_eq!(at("2026-01-01T00:00:00+07:00[Asia/Bangkok]", "").rest(), Duration::from_secs(60));
    }

    #[test]
    fn it_can_show_seconds_and_twelve_hours() {
        let now = at("2026-12-28T00:05:07.25+07:00[Asia/Bangkok]", "bar.seconds = true\ntime.hours = \"12\"");
        assert_eq!((now.time().as_str(), now.rest()), ("12:05:07 AM", Duration::from_millis(750)));
        let now = at("2026-12-28T13:05:07+07:00[Asia/Bangkok]", "time.hours = \"12\"");
        assert_eq!((now.time().as_str(), now.rest()), ("1:05 PM", Duration::from_secs(53)));
    }
}
