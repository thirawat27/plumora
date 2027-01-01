//! The clock of a bar.

use std::sync::Arc;
use std::time::Duration;

use alovira::text::TextLayout;
use alovira::{Rect, TextStyle, Ui, Weight, vec2};
use jiff::civil::DateTime;
use jiff::{ToSpan, ZonedDateTime};
use plumora_look::link::Happening;
use plumora_look::settings::{BAR_DATE, BAR_EVENT, BAR_SECONDS, Settings};
use plumora_look::words::{self, Hours, Words};
use plumora_look::{Desktop, hours, layout};

use crate::rail::{BUTTON, Rail};

const BOLD: TextStyle = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
const DATE: TextStyle = TextStyle::new(12.0).max_lines(1);
/// In one line on a small bar, where they have to be larger to be read.
const BOLD_IN_LINE: TextStyle = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
const DATE_IN_LINE: TextStyle = TextStyle::new(16.0).max_lines(1);
const BESIDE: f32 = 12.0;
/// A title can be long.
const EVENT: f32 = 190.0;
/// So many minutes after it has begun, it is still the next one for whoever is late.
const LATE: i64 = 10;

/// What a bar shows of the time.
pub struct Shown {
    time: Arc<TextLayout>,
    date: Option<Arc<TextLayout>>,
    /// The whole date and the next event, for its tip.
    pub whole: String,
    /// All of it, for those who hear it.
    pub said: String,
    is_upright: bool,
    is_mirrored: bool,
    in_line: bool,
}

impl Shown {
    pub fn new(ui: &mut Ui, desktop: &Desktop, rail: &Rail, lines: usize, coming: &[Happening]) -> Self {
        let Desktop { settings, words, .. } = desktop;
        let mut now = Now::at(words::now(), settings, words);
        now.seconds &= !rail.is_upright;
        ui.ctx.request_repaint_after(now.rest());
        let in_line = lines == 1;
        let (bold, plain) = if in_line { (BOLD_IN_LINE, DATE_IN_LINE) } else { (BOLD, DATE) };
        let (time, date) = match (rail.is_upright, in_line) {
            (true, _) => (now.short_time(), words.day(now.time.date())),
            (_, true) => (now.time(words), words.short_date(now.time.date())),
            _ => (now.time(words), words.long_date(now.time.date())),
        };
        let (date, whole) = (settings.get(&BAR_DATE).then_some(date), words.long_date(now.time.date()));
        let event = next(coming, now.time.datetime()).filter(|_| settings.get(&BAR_EVENT));
        let event = event.map(|it| format!("{} {}", words.time(it.is.from.time(), now.hours, false), it.is.title));
        let whole = event.iter().fold(whole, |whole, event| format!("{whole} · {event}"));
        let date = event.filter(|_| !rail.is_upright).or(date).map(|date| {
            let laid = layout(ui, &date, &plain, None);
            if laid.size.x > EVENT { layout(ui, &date, &plain, Some(EVENT)) } else { laid }
        });
        Self {
            time: layout(ui, &time, &bold, None),
            date,
            said: format!("{}, {whole}", now.time(words)),
            whole,
            is_upright: rail.is_upright,
            is_mirrored: rail.is_mirrored,
            in_line,
        }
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
        let time = &self.time;
        // They end where the bar ends.
        let left = |long: f32| match (self.is_upright, self.is_mirrored) {
            (true, _) => place.center().x - long / 2.0,
            (_, true) => place.min.x + BESIDE,
            _ => place.max.x - BESIDE - long,
        };
        let across = |high: f32| (place.center().y - high / 2.0).round();
        let Some(date) = &self.date else {
            return ui.painter().text(vec2(left(time.size.x), across(time.size.y)), time, text);
        };
        if self.in_line {
            let start = if self.is_mirrored { place.max.x - BESIDE - date.size.x } else { place.min.x + BESIDE };
            ui.painter().text(vec2(start, across(date.size.y)), date, quiet);
            return ui.painter().text(vec2(left(time.size.x), across(time.size.y)), time, text);
        }
        let top = across(time.size.y + date.size.y);
        ui.painter().text(vec2(left(time.size.x), top), time, text);
        ui.painter().text(vec2(left(date.size.x), top + time.size.y), date, quiet);
    }
}

/// The next one of today that has a time.
fn next(coming: &[Happening], now: DateTime) -> Option<&Happening> {
    let begins = now.checked_sub(LATE.minutes()).unwrap_or(now);
    coming.iter().find(|it| !it.is.is_whole && it.is.from.date() == now.date() && it.is.from > begins)
}

struct Now {
    time: ZonedDateTime,
    seconds: bool,
    hours: Hours,
}

impl Now {
    fn at(time: ZonedDateTime, settings: &Settings, words: &Words) -> Self {
        Self { time, seconds: settings.get(&BAR_SECONDS), hours: hours(settings, words) }
    }

    pub fn time(&self, words: &Words) -> String {
        words.time(self.time.time(), self.hours, self.seconds)
    }

    /// As narrow as it can be.
    pub fn short_time(&self) -> String {
        self.time.strftime(if self.hours == Hours::Twelve { "%-I:%M" } else { "%H:%M" }).to_string()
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

    use plumora_look::link::{Draft, EventId, Happening, Repeat};
    use plumora_look::settings::Settings;
    use plumora_look::words::{Language, Words};

    use super::Now;

    fn at(text: &str, settings: &str) -> Now {
        Now::at(text.parse().unwrap(), &Settings::read(settings), &words("th_TH"))
    }

    fn words(locale: &str) -> Words {
        Words::of(Language::from_locale(locale))
    }

    #[test]
    fn it_says_the_time() {
        let now = at("2026-12-28T09:05:59.75+07:00[Asia/Bangkok]", "");
        assert_eq!((now.time(&words("th")), now.short_time()), ("09:05".to_string(), "09:05".to_string()));
        assert_eq!(now.rest(), Duration::from_millis(250));
        assert_eq!(at("2026-01-01T00:00:00+07:00[Asia/Bangkok]", "").rest(), Duration::from_secs(60));
    }

    #[test]
    fn the_next_event_is_one_of_today() {
        let it = |hour, day, is_whole| {
            let from = jiff::civil::datetime(2026, 12, day, hour, 0, 0, 0);
            let (title, repeats) = (format!("{day} {hour}"), Repeat::Never);
            let is = Draft { title, from, until: from, is_whole, repeats, reminder: None };
            Happening { event: EventId::default(), place: String::new(), is }
        };
        let coming = [it(0, 28, true), it(9, 28, false), it(12, 28, false), it(8, 29, false)];
        let at = |hour, minute| {
            let now = jiff::civil::datetime(2026, 12, 28, hour, minute, 0, 0);
            super::next(&coming, now).map(|it| it.is.title.clone())
        };
        assert_eq!([at(7, 0), at(9, 9)], [Some("28 9".to_string()), Some("28 9".to_string())]);
        assert_eq!([at(9, 10), at(12, 30)], [Some("28 12".to_string()), None]);
    }

    #[test]
    fn it_can_show_seconds_and_twelve_hours() {
        let now = at("2026-12-28T00:05:07.25+07:00[Asia/Bangkok]", "bar.seconds = true\ntime.hours = \"12\"");
        assert_eq!((now.time(&words("en")).as_str(), now.rest()), ("12:05:07 AM", Duration::from_millis(750)));
        let now = at("2026-12-28T13:05:07+07:00[Asia/Bangkok]", "time.hours = \"12\"");
        assert_eq!((now.time(&words("en")).as_str(), now.rest()), ("1:05 PM", Duration::from_secs(53)));
        assert_eq!(now.short_time(), "1:05");
    }
}
