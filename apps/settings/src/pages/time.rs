//! How the time is written.

use alovira::{TextStyle, Ui, Weight, vec2};
use jiff::ZonedDateTime;
use plumora_look::layout;
use plumora_look::settings::{BAR_DATE, BAR_SECONDS, HOURS, Hours};
use plumora_look::words::{self, to_say};

use crate::here::Here;
use crate::rows::{card, choice, fact, switch};

const CLOCK: &str = to_say("Hours");
const SECONDS: &str = to_say("Seconds");
const DATE: &str = to_say("Date below the time");
const ZONE: &str = to_say("Time zone");

pub const FINDS: &[&str] = &[CLOCK, SECONDS, DATE, ZONE];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let now = ZonedDateTime::now();
    let settings = &here.desktop.settings;
    let hours = match settings.get(&HOURS) {
        Hours::Usual => here.desktop.words.language().hours(),
        Hours::Twelve => words::Hours::Twelve,
        Hours::TwentyFour => words::Hours::TwentyFour,
    };
    let with_seconds = settings.get(&BAR_SECONDS);
    let time = here.desktop.words.time(now.time(), hours, with_seconds);
    let date = here.desktop.words.long_date(now.date());
    card(ui, here, |ui, _| {
        ui.space(18.0);
        for (text, style) in [(time, TextStyle::new(40.0).weight(Weight::Bold)), (date, TextStyle::new(15.0))] {
            let wide = ui.available_width();
            let text = layout(ui, &text, &style.max_lines(1), None);
            let place = ui.allocate(vec2(wide, text.size.y));
            let ink = ui.surface.text();
            ui.painter().text(vec2(place.center().x - 0.5 * text.size.x, place.min.y), &text, ink);
        }
        ui.space(18.0);
    });
    let next = if with_seconds { 1 } else { 60 - u64::from(now.second().unsigned_abs()).min(59) };
    ui.ctx.request_repaint_after(std::time::Duration::from_secs(next));
    card(ui, here, |ui, here| {
        let hours = [to_say("As in the language"), to_say("12 hours"), to_say("24 hours")];
        choice(ui, here, CLOCK, &HOURS, &hours);
        switch(ui, here, SECONDS, "", &BAR_SECONDS);
        switch(ui, here, DATE, "", &BAR_DATE);
    });
    card(ui, here, |ui, here| {
        let name = here.say(ZONE);
        let zone = now.time_zone().iana_name().unwrap_or("UTC").replace('_', " ");
        fact(ui, here, &name, &zone);
    });
}
