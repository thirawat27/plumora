//! What is planned next, day by day.

use alovira::access::{AccessNode, Role};
use alovira::{Corners, TextStyle, Ui, Weight, icons};
use jiff::civil::Date;
use plumora_look::hours;
use plumora_look::link::Happening;

use super::card::{Card, HEAD, NAME, NOTE, PAD};

const DAY: TextStyle = TextStyle::new(12.0).weight(Weight::Semibold).max_lines(1);
const DAY_HIGH: f32 = 17.0;
const ROW: f32 = 35.0;
/// Between two days, at least.
const GAP: f32 = 2.0;

/// The days with their events, as many as there is room for. What has begun before is there today.
fn days(coming: &[Happening], today: Date, room: f32) -> Vec<(Date, Vec<&Happening>)> {
    let mut all: Vec<(Date, Vec<&Happening>)> = Vec::new();
    let mut used = 0.0;
    for it in coming {
        let day = it.is.from.date().max(today);
        let is_new = all.last().is_none_or(|(last, _)| *last != day);
        let more = if is_new { DAY_HIGH + if all.is_empty() { 0.0 } else { GAP } } else { 0.0 };
        used += more + ROW;
        if used > room {
            break;
        }
        match all.last_mut().filter(|_| !is_new) {
            Some((_, planned)) => planned.push(it),
            None => all.push((day, vec![it])),
        }
    }
    all
}

pub fn show(ui: &mut Ui, card: &Card, coming: &[Happening], today: Date) {
    let area = card.area;
    card.head(ui, icons::CALENDAR_CLOCK, &card.say("Next events"));
    let room = card.place(area, PAD, HEAD - 5.0, area.width() - 2.0 * PAD, area.height() - HEAD + 2.0);
    if coming.is_empty() {
        return card.nothing(ui, room, icons::CALENDAR_CHECK, &card.say("Nothing is planned"));
    }
    let words = &card.desktop.words;
    let hours = hours(&card.desktop.settings, words);
    let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
    let days = days(coming, today, room.height());
    // What is left over goes between the days.
    let used: f32 = days.iter().map(|(_, planned)| DAY_HIGH + planned.len() as f32 * ROW).sum();
    let gap = ((room.height() - used) / days.len() as f32).clamp(GAP, 9.0);
    let mut top = 0.0;
    for (number, (day, planned)) in days.into_iter().enumerate() {
        top += if number > 0 { gap } else { 0.0 };
        card.text(ui, card.place(room, 0.0, top, room.width(), DAY_HIGH), &words.near(day, today), &DAY, quiet);
        top += DAY_HIGH;
        for (number, it) in planned.into_iter().enumerate() {
            let place = card.place(room, 0.0, top, room.width(), ROW);
            let time = words.span(it.is.from, it.is.until, it.is.is_whole, hours);
            let about = if it.place.is_empty() { time } else { format!("{time} · {}", it.place) };
            let title = if it.is.title.is_empty() { card.say("Without a title") } else { it.is.title.clone() };
            ui.painter().fill(card.place(place, 0.0, 3.0, 3.5, ROW - 6.0), Corners::Capsule, accent);
            let wide = place.width() - 13.0;
            card.text(ui, card.place(place, 13.0, 0.0, wide, 19.0), &title, &NAME, ink);
            card.text(ui, card.place(place, 13.0, 18.0, wide, 17.0), &about, &NOTE, quiet);
            let id = ui.name((day, number));
            ui.describe(|| AccessNode::new(id, Role::ListItem, place, title.as_str()).value(about.clone()));
            top += ROW;
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use plumora_look::link::{Draft, EventId, Happening};

    use super::days;

    #[test]
    fn events_stand_below_their_days_as_far_as_there_is_room() {
        let at = |day: i8, hour: i8| Happening {
            event: EventId::default(),
            place: String::new(),
            is: Draft::at(format!("{day}-{hour}"), date(2026, 12, day).at(hour, 0, 0, 0)),
        };
        let all = [at(27, 23), at(28, 9), at(30, 8), at(30, 10), at(31, 8)];
        let today = date(2026, 12, 28);
        let of = |room| days(&all, today, room).iter().map(|(day, all)| (day.day(), all.len())).collect::<Vec<_>>();
        assert_eq!(of(500.0), [(28, 2), (30, 2), (31, 1)]);
        assert_eq!(of(160.0), [(28, 2), (30, 1)]);
        // No day without what is planned on it.
        assert_eq!(of(120.0), [(28, 2)]);
        assert!(of(10.0).is_empty() && days(&[], today, 500.0).is_empty());
    }
}
