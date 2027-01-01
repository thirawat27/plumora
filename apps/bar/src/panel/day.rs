//! What is planned on one day.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Icon, Rect, Scroll, TextStyle, Ui, Weight, icons, vec2};
use jiff::civil::Date;
use plumora_look::link::Happening;
use plumora_look::{button, ground, hours, layout, second_calendar, told_text};

use super::here::{Here, NAME, NOTE, PAD, SMALL};

pub const HEAD: f32 = 44.0;
const ROW: f32 = 44.0;
/// The line with what was done last.
const LINE: f32 = 36.0;
pub const TITLE: TextStyle = TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1);
pub const WORD: TextStyle = TextStyle::new(13.0).weight(Weight::Medium).max_lines(1);

/// What was done last, with a way back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Last {
    Deleted,
    /// It could not be kept.
    Failed,
}

/// What somebody wants with it.
pub enum Asks {
    Leave,
    New,
    /// The one with this number in the list.
    Change(usize),
    Back,
}

/// A button to go back, and a title, with a smaller line below it if there is one. Says whether it was clicked.
pub fn head(ui: &mut Ui, here: &Here, area: Rect, (title, about): (&str, &str), room: f32) -> bool {
    let icon = if here.is_mirrored { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
    let is_left = here.sign(ui, here.place(area, PAD - 4.0, 5.0, SMALL, SMALL), icon, &here.say("Back"));
    let ink = ui.surface.text();
    let from = PAD + SMALL;
    let wide = area.width() - from - PAD - room;
    let (top, high) = if about.is_empty() { (5.0, SMALL) } else { (4.0, 20.0) };
    here.text(ui, here.place(area, from, top, wide, high), title, &TITLE, ink);
    if !about.is_empty() {
        let (place, quiet) = (here.place(area, from, 23.0, wide, 17.0), ui.surface.secondary());
        here.text(ui, place, about, &NOTE, quiet);
        told_text(ui, "about", place, about);
    }
    is_left
}

/// A button with a word, as wide as that. The `main` one is what somebody is here for. Says how wide it is, and whether it
/// was clicked.
pub fn word(ui: &mut Ui, here: &Here, end: Rect, text: &str, main: bool) -> (f32, bool) {
    let layout = layout(ui, text, &WORD, None);
    let wide = (layout.size.x + 24.0).min(end.width());
    let place = here.place(end, end.width() - wide, 0.0, wide, end.height());
    let (ground, ink) = if main { (ui.ctx.theme.accent, Color::WHITE) } else { (ui.surface.fill(), ui.surface.text()) };
    ui.painter().fill(place, 10.0, ground);
    let response = button(ui, ("word", text), place, false);
    ui.describe(|| AccessNode::new(response.id, Role::Button, place, text));
    here.text_in(ui, place, text, &WORD, ink);
    (wide, response.clicked)
}

pub fn show(
    ui: &mut Ui,
    here: &mut Here,
    area: Rect,
    (day, planned, is_known, last): (Date, &[&Happening], bool, Option<Last>),
) -> Option<Asks> {
    ground(ui, area);
    let title = here.desktop.words.long_date(day);
    let beside = second_calendar(&here.desktop.settings).and_then(|second| here.desktop.words.beside(day, second));
    let about = beside.map_or_else(String::new, |beside| beside.long);
    let mut asks = head(ui, here, area, (&title, &about), SMALL).then_some(Asks::Leave);
    let new = here.place(area, area.width() - PAD + 4.0 - SMALL, 5.0, SMALL, SMALL);
    if here.sign(ui, new, Icon::Plus, &here.say("New event")) {
        asks = Some(Asks::New);
    }
    let line = if last.is_some() { LINE + PAD - 4.0 } else { 0.0 };
    let list = here.place(area, PAD, HEAD, area.width() - 2.0 * PAD, area.height() - HEAD - line - 4.0);
    let quiet = ui.surface.secondary();
    if planned.is_empty() && is_known {
        here.text_in(ui, list, &here.say("Nothing is planned"), &NAME, quiet);
    }
    let id = ui.name(("planned", day));
    ui.at(id, list, |ui| {
        Scroll::vertical().id("planned").height(list.height()).content_width(list.width()).show(ui, |ui| {
            ui.spacing = 0.0;
            for (number, it) in planned.iter().enumerate() {
                let place = ui.allocate(vec2(ui.available_width(), ROW));
                if one(ui, here, place, number, it) {
                    asks = Some(Asks::Change(number));
                }
            }
        });
    });
    if let Some(last) = last {
        let place = here.place(area, PAD, area.height() - PAD - LINE + 4.0, area.width() - 2.0 * PAD, LINE - 4.0);
        let (text, mut room) = match last {
            Last::Deleted => (here.say("The event is deleted."), 0.0),
            Last::Failed => (here.say("The calendar could not keep this."), 0.0),
        };
        if last == Last::Deleted {
            let (wide, is_clicked) = word(ui, here, place, &here.say("Undo"), false);
            room = wide + PAD;
            if is_clicked {
                asks = Some(Asks::Back);
            }
        }
        here.text(ui, here.place(place, 4.0, 0.0, place.width() - 4.0 - room, place.height()), &text, &NAME, quiet);
    }
    asks
}

/// Says whether somebody opens it.
fn one(ui: &mut Ui, here: &Here, place: Rect, number: usize, it: &Happening) -> bool {
    let words = &here.desktop.words;
    let time = words.span(it.is.from, it.is.until, it.is.is_whole, hours(&here.desktop.settings, words));
    let about = if it.place.is_empty() { time } else { format!("{time} · {}", it.place) };
    let title = if it.is.title.is_empty() { here.say("Without a title") } else { it.is.title.clone() };
    let response = button(ui, ("event", number), place, false);
    ui.describe(|| AccessNode::new(response.id, Role::Button, place, &title).value(about.clone()));
    let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
    ui.painter().fill(here.place(place, 6.0, 8.0, 4.0, ROW - 16.0), Corners::Capsule, accent);
    let wide = place.width() - 26.0;
    here.text(ui, here.place(place, 20.0, 4.0, wide, 19.0), &title, &NAME, ink);
    here.text(ui, here.place(place, 20.0, 23.0, wide, 17.0), &about, &NOTE, quiet);
    response.clicked
}
