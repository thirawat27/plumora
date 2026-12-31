//! The clock of a bar.

use std::sync::Arc;
use std::time::Duration;

use alovira::text::TextLayout;
use alovira::{Rect, TextStyle, Ui, Weight, vec2};
use jiff::ZonedDateTime;
use plumora_look::settings::{BAR_DATE, BAR_SECONDS, HOURS, Hours, Settings};

use crate::rail::{BUTTON, Rail};

const BOLD: TextStyle = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
const DATE: TextStyle = TextStyle::new(12.0).max_lines(1);
/// In one line on a small bar, where they have to be larger to be read.
const BOLD_IN_LINE: TextStyle = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
const DATE_IN_LINE: TextStyle = TextStyle::new(16.0).max_lines(1);
const BESIDE: f32 = 12.0;

/// What a bar shows of the time.
pub struct Shown {
    time: Arc<TextLayout>,
    date: Option<Arc<TextLayout>>,
    is_upright: bool,
    in_line: bool,
}

impl Shown {
    pub fn new(ui: &mut Ui, settings: &Settings, rail: &Rail, lines: usize) -> Self {
        let mut now = Now::read(settings);
        now.seconds &= !rail.is_upright;
        ui.ctx.request_repaint_after(now.rest());
        let in_line = lines == 1;
        let (bold, plain) = if in_line { (BOLD_IN_LINE, DATE_IN_LINE) } else { (BOLD, DATE) };
        let (time, date) = match (rail.is_upright, in_line) {
            (true, _) => (now.short_time(), now.day()),
            (_, true) => (now.time(), now.short_date()),
            _ => (now.time(), now.date()),
        };
        let date = settings.get(&BAR_DATE).then(|| ui.layout_text(&date, &plain, None));
        Self { time: ui.layout_text(&time, &bold, None), date, is_upright: rail.is_upright, in_line }
    }

    /// How much of the bar it needs.
    pub fn long(&self) -> f32 {
        let date = self.date.as_ref().map_or(vec2(0.0, 0.0), |date| date.size);
        match (self.is_upright, self.in_line) {
            (true, _) => (self.time.size.y + date.y).max(BUTTON),
            (_, true) if date.x > 0.0 => self.time.size.x + BESIDE + date.x + 2.0 * BESIDE,
            _ => self.time.size.x.max(date.x) + 2.0 * BESIDE,
        }
    }

    pub fn show(&self, ui: &mut Ui, place: Rect) {
        let (text, quiet) = (ui.surface.text(), ui.surface.secondary());
        let (time, right) = (&self.time, place.max.x - BESIDE);
        let across = |high: f32| (place.center().y - high / 2.0).round();
        let Some(date) = &self.date else {
            let left = if self.is_upright { place.center().x - time.size.x / 2.0 } else { right - time.size.x };
            return ui.painter().text(vec2(left, across(time.size.y)), time, text);
        };
        if self.in_line {
            ui.painter().text(vec2(place.min.x + BESIDE, across(date.size.y)), date, quiet);
            return ui.painter().text(vec2(right - time.size.x, across(time.size.y)), time, text);
        }
        let top = across(time.size.y + date.size.y);
        let left = |long: f32| if self.is_upright { place.center().x - long / 2.0 } else { right - long };
        ui.painter().text(vec2(left(time.size.x), top), time, text);
        ui.painter().text(vec2(left(date.size.x), top + time.size.y), date, quiet);
    }
}

struct Now {
    time: ZonedDateTime,
    seconds: bool,
    twelve: bool,
}

impl Now {
    fn read(settings: &Settings) -> Self {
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

    /// As narrow as it can be.
    pub fn short_time(&self) -> String {
        self.time.strftime(if self.twelve { "%-I:%M" } else { "%H:%M" }).to_string()
    }

    pub fn short_date(&self) -> String {
        self.time.strftime("%a %-d %b %Y").to_string()
    }

    pub fn day(&self) -> String {
        self.time.strftime("%a %-d").to_string()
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
