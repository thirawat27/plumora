//! How busy the computer is.

use alovira::access::{AccessNode, Role};
use alovira::{TextStyle, Ui, icons};
use plumora_busy::Beat;
use plumora_files::shown;
use plumora_look::CALLS;
use plumora_look::words::to_say;

use super::card::{Card, HEAD, NAME, PAD};

const VALUE: TextStyle = TextStyle::new(12.5).max_lines(1);
const LINE: f32 = 20.0;
const BAR: f32 = 7.0;
/// Above this somebody should look at it.
const FULL: f32 = 0.9;

pub fn show(ui: &mut Ui, card: &Card, beat: Option<&Beat>) {
    let area = card.area;
    card.head(ui, icons::DISPLAY, &card.say("This computer"));
    let room = card.place(area, PAD, HEAD, area.width() - 2.0 * PAD, area.height() - HEAD - 0.75 * PAD);
    let beat = beat.copied().unwrap_or_default();
    let part = |(used, all): (u64, u64)| (all > 0).then_some(used as f32 / all as f32);
    let sizes = |(used, all): (u64, u64)| {
        let (used, all) = (shown(used), shown(all));
        card.desktop.words.fill("{used} of {all}", &[("used", &used), ("all", &all)])
    };
    let percent = beat.processor.map(|part| format!("{:.0}%", 100.0 * part));
    let rows = [
        (to_say("Processor"), beat.processor, percent),
        (to_say("Memory"), part(beat.memory), part(beat.memory).map(|_| sizes(beat.memory))),
        (to_say("Disk"), part(beat.disk), part(beat.disk).map(|_| sizes(beat.disk))),
    ];
    let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
    let one = room.height() / rows.len() as f32;
    for (number, (name, part, value)) in rows.into_iter().enumerate() {
        let top = number as f32 * one + (one - LINE - 4.0 - BAR) / 2.0;
        let line = card.place(room, 0.0, top.round(), room.width(), LINE);
        let (name, value) = (card.say(name), value.unwrap_or_else(|| "–".into()));
        let wide = card.text_at_end(ui, line, &value, &VALUE, quiet);
        card.text(ui, card.place(line, 0.0, 0.0, line.width() - wide - 10.0, LINE), &name, &NAME, ink);
        let id = ui.name(("bar", number));
        let now = part.unwrap_or(0.0);
        // The processor is often busy for a moment, and nobody has to do anything then.
        let color = if number > 0 && now > FULL { CALLS } else { accent };
        let bar = card.place(line, 0.0, LINE + 4.0, line.width(), BAR);
        // They jump: gliding would draw the whole desktop again all the time.
        card.bar(ui, bar, now, color);
        ui.describe(|| AccessNode::new(id, Role::Meter, bar, name.as_str()).value(value.clone()));
    }
}
