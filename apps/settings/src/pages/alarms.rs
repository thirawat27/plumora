//! Alarms: a list of them, and a form for one.

use std::time::Duration;

use alovira::access::{AccessNode, Role};
use alovira::{Color, Icon, Motion, ResponseExt, TextField, TextStyle, Ui, Weight, Widgets, rect, vec2};
use jiff::civil::{Weekday, time};
use plumora_look::settings::{ALARM_LATER, ALARMS, Alarm, Kind, TUNES, keep_alarm};
use plumora_look::words::to_say;
use plumora_look::{button, hours, layout};

use crate::alarm::Edited;
use crate::here::Here;
use crate::rows::{card, number, one_of, press, row, toggle};

pub const TITLE: &str = to_say("Alarms");
pub const LATER: &str = to_say("Alarms ring again after");
/// As in [`TUNES`].
const SOUNDS: [&str; 4] = [to_say("Bells"), to_say("Morning"), to_say("Beeps"), to_say("Silent")];
const FIELD: f32 = 230.0;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(TITLE);
    here.heading(ui, &heading);
    let before = here.desktop.settings.get(&ALARMS);
    let mut all = before.clone();
    card(ui, here, |ui, here| {
        for (place, alarm) in before.iter().enumerate() {
            let is_edited = here.computer.alarm.as_ref().is_some_and(|edited| edited.was.as_ref() == Some(alarm));
            ui.keyed(
                place,
                |ui| if is_edited { form(ui, here, &mut all) } else { one(ui, here, alarm, &mut all[place]) },
            );
        }
        if here.computer.alarm.as_ref().is_some_and(|edited| edited.was.is_none()) {
            form(ui, here, &mut all);
        }
        if before.is_empty() && here.computer.alarm.is_none() {
            let text = here.say("An alarm rings at its time, and stays until you stop it.");
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        }
        let minutes = format!(" {}", here.say("min"));
        number(ui, here, LATER, to_say("When you choose “Later”"), &ALARM_LATER, &minutes);
    });
    let name = here.say("New alarm");
    ui.space(12.0);
    if here.computer.alarm.is_none() && press(ui, here, &name) {
        here.computer.alarm = Some(Edited::of(None));
    }
    if all != before {
        here.set_written(ALARMS.name, ALARMS.kind.write(&all).to_string());
        // The daemon may have to say it first.
        ui.ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn one(ui: &mut Ui, here: &mut Here, alarm: &Alarm, to: &mut Alarm) {
    let clock = said(here, alarm);
    let about = [alarm.name.clone(), days(here, alarm)].into_iter().filter(|part| !part.is_empty());
    let about = about.collect::<Vec<_>>().join(" · ");
    row(ui, here, &clock, &about, |ui, here| {
        let tip = here.say("Change");
        if ui.icon_button(Icon::Pencil).tooltip(ui, &tip).clicked {
            here.computer.alarm = Some(Edited::of(Some(alarm.clone())));
        }
        if let Some(is) = toggle(ui, &clock, !alarm.is_off) {
            (to.is_off, to.date) = (!is, None);
        }
    });
}

fn said(here: &Here, alarm: &Alarm) -> String {
    let words = &here.desktop.words;
    words.time(time(alarm.hour, alarm.minute, 0, 0), hours(&here.desktop.settings, words), false)
}

/// `Mon Tue`, or when it rings the only time.
fn days(here: &Here, alarm: &Alarm) -> String {
    let words = &here.desktop.words;
    if alarm.days == [true; 7] {
        return here.say("Every day");
    }
    if !alarm.is_once() {
        let days = week(here).into_iter().filter(|day| alarm.days[place_of(*day)]);
        return days.map(|day| words.weekday(day)).collect::<Vec<_>>().join(" ");
    }
    let day = alarm
        .date
        .filter(|_| !alarm.is_off)
        .and_then(|(year, month, day)| jiff::civil::Date::new(year, month, day).ok());
    let day = day.map(|day| words.near(day, plumora_look::words::now().date()));
    day.unwrap_or_else(|| here.say("Once"))
}

/// In the order of the language.
fn week(here: &Here) -> [Weekday; 7] {
    let first = here.desktop.words.language().first_day();
    std::array::from_fn(|day| first.wrapping_add(day as i64))
}

fn place_of(day: Weekday) -> usize {
    usize::from(day.to_monday_zero_offset().unsigned_abs())
}

/// A button for each day of the week, all in one line.
fn choose_days(ui: &mut Ui, here: &Here, days: &mut [bool; 7]) {
    const HIGH: f32 = 32.0;
    const GAP: f32 = 4.0;
    let (week, style) = (week(here), TextStyle::new(13.0).weight(Weight::Medium).max_lines(1));
    let names = week.map(|day| here.desktop.words.weekday(day).to_string());
    let texts = names.each_ref().map(|name| layout(ui, name, &style, None));
    let written: f32 = texts.iter().map(|text| text.size.x.ceil()).sum();
    let pad = ((ui.available_width() - written - 6.0 * GAP) / 14.0).clamp(3.0, 11.0);
    let whole = ui.allocate(vec2(written + 14.0 * pad + 6.0 * GAP, HIGH));
    let mut from = 0.0;
    for ((day, name), text) in week.into_iter().zip(&names).zip(&texts) {
        let (is, wide) = (&mut days[place_of(day)], text.size.x.ceil() + 2.0 * pad);
        let left = if here.is_mirrored { whole.max.x - from - wide } else { whole.min.x + from };
        from += wide + GAP;
        let area = rect(left, whole.min.y, wide, HIGH);
        let ground = ui.surface.fill().fade(0.75);
        ui.painter().fill(area, 10.0, ground);
        let response = button(ui, ("day", place_of(day)), area, false);
        if response.clicked {
            *is = !*is;
        }
        let part = ui.ctx.animate(response.id.with("part"), f32::from(u8::from(*is)), Motion::SMOOTH);
        let (accent, ink) = (ui.ctx.theme.accent.fade(part), ui.surface.text().lerp(Color::WHITE, part));
        ui.painter().fill(area, 10.0, accent);
        ui.painter().text(area.center() - text.size * 0.5, text, ink);
        ui.describe(|| AccessNode::new(response.id, Role::CheckBox, area, name.as_str()).toggled(*is));
    }
}

fn form(ui: &mut Ui, here: &mut Here, all: &mut Vec<Alarm>) {
    let Some(mut edited) = here.computer.alarm.take() else { return };
    let to = edited.to();
    let (mut is_open, mut is_given) = (true, false);
    let name = here.say("Time");
    let note = to.as_ref().map_or_else(|| here.say("Hours and minutes, such as 7:30"), |to| said(here, to));
    row(ui, here, &name, &note, |ui, here| {
        let field = ui.add(TextField::new(name.as_str(), &mut edited.typed).width(100.0).max_length(12));
        is_given = field.submitted(ui);
        if ui.button(&*here.say("Cancel")).clicked {
            is_open = false;
        }
        is_given |= ui.prominent_button(&*here.say("Save")).clicked;
    });
    let name = here.say("On these days");
    let note = if edited.is.is_once() { here.say("Without one it rings once") } else { String::new() };
    row(ui, here, &name, &note, |ui, here| {
        choose_days(ui, here, &mut edited.is.days);
    });
    let name = here.say("What for");
    row(ui, here, &name, "", |ui, _| {
        let field = ui.add(TextField::new(name.as_str(), &mut edited.is.name).width(FIELD).max_length(100));
        is_given |= field.submitted(ui);
    });
    let name = here.say("Sound");
    let mut place = TUNES.iter().position(|(_, tune)| *tune == edited.is.tune).unwrap_or_default();
    row(ui, here, &name, "", |ui, here| {
        if one_of(ui, here, &name, &mut place, &SOUNDS) {
            edited.is.tune = TUNES[place].1;
        }
    });
    if let Some(was) = &edited.was {
        let name = here.say("Forget this alarm");
        row(ui, here, &name, "", |ui, here| {
            if ui.button(&*here.say("Delete")).clicked {
                all.retain(|alarm| alarm != was);
                is_open = false;
            }
        });
    }
    if let Some(to) = to.filter(|_| is_given) {
        // The days and the name can have changed in this moment.
        let to = Alarm { days: edited.is.days, tune: edited.is.tune, name: edited.is.name.trim().into(), ..to };
        if let Some(was) = &edited.was {
            all.retain(|alarm| alarm != was);
        }
        is_open = !keep_alarm(all, to);
    }
    if is_open {
        here.computer.alarm = Some(edited);
    }
}
