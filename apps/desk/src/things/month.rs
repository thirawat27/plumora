//! A month, with today in it.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Rect, ResponseExt, TextStyle, Ui, Weight, icons, vec2};
use jiff::ToSpan;
use jiff::civil::Date;
use plumora_look::words::{first_cell, to_say};
use plumora_look::{button, layout, second_calendar, told_text};

use super::card::{Card, HEAD, PAD, SMALL, TITLE};

const DAYS: f32 = 22.0;
const WEEKS: usize = 6;
/// The names of the days, and when they are long.
const NAME: f32 = 11.5;
const LEAST: f32 = 9.5;
const NUMBER: TextStyle = TextStyle::new(13.5).max_lines(1);
const TODAY: TextStyle = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
const BESIDE: TextStyle = TextStyle::new(9.5).weight(Weight::Medium).max_lines(1);

const fn names(size: f32) -> TextStyle {
    TextStyle::new(size).weight(Weight::Medium).max_lines(1)
}

/// Its first day. Nothing for the one that is now.
#[derive(Default)]
pub struct Month(Option<Date>);

impl Month {
    pub fn show(&mut self, ui: &mut Ui, card: &mut Card, today: Date) {
        let area = card.area;
        let month = self.0.unwrap_or_else(|| today.first_of_month());
        let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        self.show_head(ui, card, (month, today));

        let first = card.desktop.words.language().first_day();
        let wide = (area.width() - 1.5 * PAD) / 7.0;
        let high = ((area.height() - HEAD - DAYS - 0.6 * PAD) / WEEKS as f32).floor();
        let cell =
            |column: usize, top: f32, high: f32| card.place(area, 0.75 * PAD + column as f32 * wide, top, wide, high);
        let days: Vec<_> =
            first.cycle_forward().take(7).map(|day| card.desktop.words.weekday(day).to_string()).collect();
        let widest = days.iter().map(|day| layout(ui, day, &names(NAME), None).size.x).fold(1.0, f32::max);
        // In some languages they are long, and all of them are as large.
        let style = names((NAME * (wide - 6.0) / widest).clamp(LEAST, NAME));
        for (column, day) in days.iter().enumerate() {
            card.text_in(ui, cell(column, HEAD, DAYS), day, &style, quiet);
        }
        let second = second_calendar(&card.desktop.settings);
        let mut day = first_cell(month, first);
        for at in 0..7 * WEEKS {
            let place = cell(at % 7, HEAD + DAYS + (at / 7) as f32 * high, high);
            let beside = second.and_then(|second| card.desktop.words.beside(day, second));
            let (is_today, is_in) = (day == today, day.month() == month.month());
            if is_today {
                let side = if beside.is_some() { vec2(wide.min(high) + 2.0, high - 2.0) } else { vec2(30.0, 30.0) };
                let around = Rect::from_center_size(place.center(), side.min(vec2(wide, high - 1.0)));
                ui.painter().fill(around, Corners::Round(10.0), accent);
            }
            let fade = if is_in { 1.0 } else { 0.45 };
            let (style, color) = match is_today {
                true => (&TODAY, Color::WHITE),
                false => (&NUMBER, if is_in { ink } else { quiet.fade(fade) }),
            };
            // The number leaves room for the other calendar.
            let upper = if beside.is_some() { card.place(place, 0.0, high / 2.0 - 16.0, wide, 18.0) } else { place };
            card.text_in(ui, upper, &day.day().to_string(), style, color);
            if let Some(beside) = &beside {
                let color = match (is_today, beside.is_holy) {
                    (true, _) => Color::WHITE,
                    (false, true) => accent.fade(fade),
                    (false, false) => quiet.fade(fade),
                };
                let lower = card.place(place, 1.0, high / 2.0 + 1.0, wide - 2.0, 12.0);
                card.text_in(ui, lower, &beside.short, &BESIDE, color);
            }
            if is_today {
                told_text(ui, "today", place, &card.desktop.words.long_date(day));
            }
            day = day.tomorrow().unwrap_or(day);
        }
    }

    fn show_head(&mut self, ui: &mut Ui, card: &Card, (month, today): (Date, Date)) {
        let (area, ink) = (card.area, ui.surface.text());
        let title = card.desktop.words.month(month);
        let whole = card.place(area, PAD - 8.0, 8.0, area.width() - 2.0 * SMALL - 1.5 * PAD, SMALL);
        let text = card.place(whole, 8.0, 0.0, whole.width() - 8.0, SMALL);
        if self.0.is_some() {
            let tip = card.say("Back to today");
            let response = button(ui, "back", whole, false);
            ui.describe(|| AccessNode::new(response.id, Role::Button, whole, &tip).value(title.clone()));
            if response.tooltip(ui, &tip).clicked {
                self.0 = None;
                ui.ctx.request_repaint();
            }
        } else {
            told_text(ui, "month", whole, &title);
        }
        card.text(ui, text, &title, &TITLE, ink);
        let (back, on) = if card.is_mirrored {
            (icons::CHEVRON_RIGHT, icons::CHEVRON_LEFT)
        } else {
            (icons::CHEVRON_LEFT, icons::CHEVRON_RIGHT)
        };
        for (at, icon, tip, months) in [(2.0, back, to_say("Previous month"), -1), (1.0, on, to_say("Next month"), 1)] {
            let place = card.place(area, area.width() - 0.5 * PAD - at * SMALL, 8.0, SMALL, SMALL);
            if card.sign(ui, place, (icon, 17.0), &card.say(tip), ink) {
                let other = month.checked_add(months.months()).unwrap_or(month);
                self.0 = Some(other).filter(|other| *other != today.first_of_month());
                ui.ctx.request_repaint();
            }
        }
    }
}
