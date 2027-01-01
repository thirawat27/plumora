//! A note on which somebody writes, right on the desktop.

use alovira::{Color, FieldForm, Rect, TextField, TextStyle, Ui, Weight, icons};
use plumora_look::words::to_say;
use plumora_look::{CALLS, told_heading, told_text};

use super::card::{Card, PAD};
use super::notes::{LONGEST, Note};

/// At least so high is the part with which a note is pulled.
const HEAD: f32 = 32.0;
/// What a field has over, below and beside its text.
const INSIDE: (f32, f32) = (14.0, 11.0);
const LINE: f32 = 3.0;
const TITLE: TextStyle = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);

/// The paper, in light and in dark surroundings.
pub fn paper(is_dark: bool) -> Color {
    if is_dark { Color::hex(0x4A4433) } else { Color::hex(0xFFF4CC) }
}

/// What somebody did with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Did {
    pub changed: bool,
    pub has_keys: bool,
}

/// `begins` is for a note that is new, so that the next letter is already written into it.
pub fn show(ui: &mut Ui, card: &Card, note: &mut Note, begins: bool) -> Did {
    let area = card.area;
    let row = (1.28 * ui.ctx.theme.body_size).ceil();
    // Whole lines only, and the head takes what is left.
    let rows = ((area.height() - HEAD - 2.0 * INSIDE.1 + 6.0) / row).floor().max(2.0);
    let high = rows * row + 2.0 * INSIDE.1;
    // The line at its lower edge is not for paper.
    let field = card.place(area, 0.0, area.height() - high + LINE, area.width(), high);
    let head = Rect::from_min_max(area.min, alovira::vec2(area.max.x, field.min.y + 6.0));
    let (title, color) = match note {
        _ if note.is_strange => (to_say("This note cannot be read"), CALLS),
        _ if note.is_lost => (to_say("This note is not saved"), CALLS),
        _ => (to_say("Note"), ui.surface.secondary()),
    };
    let sign = card.place(head, INSIDE.0, 0.0, 14.0, head.height());
    ui.painter().icon(sign.center(), 14.0, icons::NOTE, color);
    let title = card.say(title);
    let line = card.place(head, INSIDE.0 + 21.0, 0.0, head.width() - INSIDE.0 - 21.0 - PAD, head.height());
    card.text(ui, line, &title, &TITLE, color);
    told_heading(ui, "head", line, &title);
    if note.is_strange {
        let place = card.inner();
        told_text(ui, "strange", place, &title);
        return Did::default();
    }
    let hint = card.say("Write something");
    let form = std::mem::replace(&mut ui.ctx.theme.fields, FieldForm::Line);
    let id = ui.name("text");
    let response = ui.clipped(area, |ui| {
        ui.at(id, field, |ui| {
            let text = TextField::new(hint.as_str(), &mut note.text).name(title.as_str()).rows(rows as usize);
            ui.add(text.width(field.width()).max_length(LONGEST))
        })
    });
    ui.ctx.theme.fields = form;
    let response = response.inner;
    if begins {
        ui.ctx.set_focus(Some(response.id));
        ui.ctx.request_repaint();
    }
    Did { changed: response.changed, has_keys: response.focused }
}
