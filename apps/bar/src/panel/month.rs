//! The calendar of a month, with a sign on the days on which something is planned.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Rect, ResponseExt, TextStyle, Ui, Weight, icons, vec2};
use jiff::civil::{Date, Weekday};
use jiff::{ToSpan, ZonedDateTime};
use plumora_look::words::to_say;
use plumora_look::{button, ground, second_calendar};

use super::here::{Here, PAD, SMALL};

const HEAD: f32 = 44.0;
const DAYS: f32 = 22.0;
const DAY: f32 = 29.0;
/// With another calendar below each of them.
const DAY_WITH_TWO: f32 = 38.0;
const WEEKS: usize = 6;
pub const CELLS: usize = 7 * WEEKS;

const TITLE: TextStyle = TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1);
const NAME: TextStyle = TextStyle::new(11.5).weight(Weight::Medium).max_lines(1);
const NUMBER: TextStyle = TextStyle::new(13.0).max_lines(1);
const BESIDE: TextStyle = TextStyle::new(9.5).weight(Weight::Medium).max_lines(1);
const TODAY: TextStyle = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);

/// A month never has more weeks, so nothing moves when another one is shown.
pub fn high(here: &Here) -> f32 {
    HEAD + DAYS + WEEKS as f32 * day_high(here) + PAD
}

fn day_high(here: &Here) -> f32 {
    if second_calendar(&here.desktop.settings).is_some() { DAY_WITH_TWO } else { DAY }
}

#[derive(Default)]
pub struct Month {
    /// Its first day. Nothing for the one that is now.
    shown: Option<Date>,
}

impl Month {
    /// The day at the beginning of the first week that is shown.
    pub fn from(&self, here: &Here, today: Date) -> Date {
        let month = self.shown.unwrap_or_else(|| today.first_of_month());
        first_cell(month, here.desktop.words.language().first_day())
    }

    /// Shows the month of this day.
    pub fn go(&mut self, day: Date, today: Date) {
        self.shown = Some(day.first_of_month()).filter(|month| *month != today.first_of_month());
    }

    /// `marks` says how much is planned on each day. Says which day was clicked.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        here: &mut Here,
        area: Rect,
        (now, marks): (&ZonedDateTime, &[usize; CELLS]),
    ) -> Option<Date> {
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
        let mut chosen = None;
        let (high, second) = (day_high(here), second_calendar(&here.desktop.settings));
        for (at, planned) in marks.iter().copied().enumerate() {
            let place = cell(at % 7, HEAD + DAYS + (at / 7) as f32 * high, high);
            let number = day.day().to_string();
            let around = Rect::from_center_size(
                place.center(),
                vec2(if second.is_some() { wide - 2.0 } else { 34.0 }, high - 3.0),
            );
            let response = button(ui, ("day", at), around, false);
            if response.clicked {
                chosen = Some(day);
            }
            let beside = second.and_then(|second| here.desktop.words.beside(day, second));
            ui.describe(|| {
                let count = here.desktop.words.fill("{number} planned", &[("number", &planned.to_string())]);
                let about = [beside.as_ref().map(|beside| beside.long.clone()), (planned > 0).then_some(count)];
                let about = about.into_iter().flatten().collect::<Vec<_>>().join(", ");
                AccessNode::new(response.id, Role::Button, around, here.desktop.words.long_date(day)).value(about)
            });
            // The number leaves room for the other calendar.
            let upper = if second.is_some() { here.place(place, 0.0, 2.0, wide, 18.0) } else { place };
            if day == today {
                let accent = ui.ctx.theme.accent;
                ui.painter().fill(around, Corners::Round(10.0), accent);
                here.text_in(ui, upper, &number, &TODAY, Color::WHITE);
            } else {
                let ink = if day.month() == month.month() { ink } else { quiet.fade(0.55) };
                here.text_in(ui, upper, &number, &NUMBER, ink);
            }
            if let Some(beside) = beside {
                let ink = match (day == today, beside.is_holy) {
                    (true, _) => Color::WHITE,
                    (false, true) => ui.ctx.theme.accent,
                    (false, false) => quiet,
                };
                let ink = if day.month() == month.month() { ink } else { ink.fade(0.55) };
                here.text_in(ui, here.place(place, 2.0, 18.0, wide - 4.0, 12.0), &beside.short, &BESIDE, ink);
            }
            // One, or some of them.
            let count = planned.min(3);
            for dot in 0..count {
                let x = place.center().x + 5.0 * (dot as f32 - 0.5 * (count as f32 - 1.0));
                let ink = if day == today { Color::WHITE } else { ui.ctx.theme.accent };
                let spot = Rect::from_center_size(vec2(x, place.max.y - 5.0), vec2(3.0, 3.0));
                ui.painter().fill(spot, Corners::Capsule, ink);
            }
            day = day.tomorrow().unwrap_or(day);
        }
        chosen
    }
}

/// The day at the beginning of the first week.
pub fn first_cell(month: Date, first: Weekday) -> Date {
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
