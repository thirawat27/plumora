//! The calendar of a month.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Rect, ResponseExt, TextStyle, Ui, Weight, icons, vec2};
use jiff::civil::{Date, Weekday};
use jiff::{ToSpan, ZonedDateTime};
use plumora_look::words::{self, to_say};
use plumora_look::{button, ground};

use super::here::{Here, PAD, SMALL};

const HEAD: f32 = 44.0;
const DAYS: f32 = 22.0;
const DAY: f32 = 29.0;
const WEEKS: usize = 6;
/// A month never has more weeks, so nothing moves when another one is shown.
pub const HIGH: f32 = HEAD + DAYS + WEEKS as f32 * DAY + PAD;

const TITLE: TextStyle = TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1);
const NAME: TextStyle = TextStyle::new(11.5).weight(Weight::Medium).max_lines(1);
const NUMBER: TextStyle = TextStyle::new(13.0).max_lines(1);
const TODAY: TextStyle = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);

#[derive(Default)]
pub struct Month {
    /// Its first day. Nothing for the one that is now.
    shown: Option<Date>,
}

impl Month {
    pub fn show(&mut self, ui: &mut Ui, here: &mut Here, area: Rect) {
        self.show_at(ui, here, area, &words::now());
    }

    fn show_at(&mut self, ui: &mut Ui, here: &mut Here, area: Rect, now: &ZonedDateTime) {
        ground(ui, area);
        let today = now.date();
        let month = self.shown.unwrap_or_else(|| today.first_of_month());
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());

        let title = here.desktop.words.month(month);
        let whole = here.place(area, PAD - 4.0, 5.0, area.width() - 3.0 * PAD - 2.0 * SMALL, SMALL);
        let text = here.place(whole, 8.0, 0.0, whole.width() - 8.0, SMALL);
        if self.shown.is_some() {
            let tip = here.say("Back to today");
            let response = button(ui, "today", whole, false);
            ui.describe(|| AccessNode::new(response.id, Role::Button, whole, &tip).value(title.clone()));
            if response.tooltip(ui, &tip).clicked {
                self.shown = None;
                ui.ctx.request_repaint();
            }
        }
        here.text(ui, text, &title, &TITLE, ink);
        let (back, on) = if here.is_mirrored {
            (icons::CHEVRON_RIGHT, icons::CHEVRON_LEFT)
        } else {
            (icons::CHEVRON_LEFT, icons::CHEVRON_RIGHT)
        };
        for (at, icon, tip, months) in [(2.0, back, to_say("Previous month"), -1), (1.0, on, to_say("Next month"), 1)] {
            let place = here.place(area, area.width() - PAD + 4.0 - at * SMALL, 5.0, SMALL, SMALL);
            let tip = here.say(tip);
            if here.sign(ui, place, icon, &tip) {
                let other = month.checked_add(months.months()).unwrap_or(month);
                self.shown = Some(other).filter(|other| *other != today.first_of_month());
                ui.ctx.request_repaint();
            }
        }

        let first = here.desktop.words.language().first_day();
        let wide = (area.width() - 2.0 * PAD) / 7.0;
        let cell = |column: usize, top: f32, high: f32| here.place(area, PAD + column as f32 * wide, top, wide, high);
        for (column, day) in first.cycle_forward().take(7).enumerate() {
            let name = here.desktop.words.weekday(day).to_string();
            here.text_in(ui, cell(column, HEAD, DAYS), &name, &NAME, quiet);
        }
        let mut day = first_cell(month, first);
        for at in 0..7 * WEEKS {
            let place = cell(at % 7, HEAD + DAYS + (at / 7) as f32 * DAY, DAY);
            let number = day.day().to_string();
            if day == today {
                let accent = ui.ctx.theme.accent;
                let around = Rect::from_center_size(place.center(), vec2(34.0, DAY - 3.0));
                ui.painter().fill(around, Corners::Round(10.0), accent);
                here.text_in(ui, place, &number, &TODAY, Color::WHITE);
            } else {
                let ink = if day.month() == month.month() { ink } else { quiet.fade(0.55) };
                here.text_in(ui, place, &number, &NUMBER, ink);
            }
            day = day.tomorrow().unwrap_or(day);
        }
    }
}

/// The day at the beginning of the first week.
fn first_cell(month: Date, first: Weekday) -> Date {
    let before = (month.weekday().to_monday_zero_offset() - first.to_monday_zero_offset()).rem_euclid(7);
    month.checked_sub(before.days()).unwrap_or(month)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Weekday, date};

    use super::first_cell;

    #[test]
    fn a_month_begins_in_its_first_week() {
        // The first of December 2026 is a Tuesday, and that of March 2026 a Sunday.
        assert_eq!(first_cell(date(2026, 12, 1), Weekday::Monday), date(2026, 11, 30));
        assert_eq!(first_cell(date(2026, 12, 1), Weekday::Sunday), date(2026, 11, 29));
        assert_eq!(first_cell(date(2026, 12, 1), Weekday::Saturday), date(2026, 11, 28));
        assert_eq!(first_cell(date(2026, 3, 1), Weekday::Sunday), date(2026, 3, 1));
        assert_eq!(first_cell(date(2026, 3, 1), Weekday::Monday), date(2026, 2, 23));
    }
}
