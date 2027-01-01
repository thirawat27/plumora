//! How the time is written.

use alovira::{ResponseExt, TextField, TextStyle, Ui, Weight, Widgets, vec2};
use jiff::civil::DateTime;
use jiff::tz::{TimeZone, db};
use plumora_look::settings::{BAR_DATE, BAR_EVENT, BAR_SECONDS, HOURS, SECOND_CALENDAR, SecondCalendar};
use plumora_look::words::{self, to_say};
use plumora_look::{hours, layout};

use crate::clock::{Clock, read, set_from_network, set_time, set_zone};
use crate::here::Here;
use crate::pages::{alarms, servers};
use crate::rows::{card, choice, fact, failed, noted_choice, one_of_said, row, switch, toggle};
use crate::service::{Service, Told, Why};

const CLOCK: &str = to_say("Hours");
const SECONDS: &str = to_say("Seconds");
const DATE: &str = to_say("Date below the time");
const EVENT: &str = to_say("Next event instead of the date");
const SECOND: &str = to_say("Second calendar");
const ZONE: &str = to_say("Time zone");
const NETWORK: &str = to_say("Time from the internet");
const BY_HAND: &str = to_say("Set the time");
/// As it is typed.
const FORM: &str = "%Y-%m-%d %H:%M";

pub const FINDS: &[&str] =
    &[NETWORK, BY_HAND, ZONE, CLOCK, SECONDS, DATE, EVENT, SECOND, alarms::TITLE, alarms::LATER, servers::TITLE];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.clock.get_or_insert_with(|| Service::new(read)).look(ui);
    let mut now = words::now();
    if let Some(zone) = told.is.as_ref().and_then(|clock| TimeZone::get(&clock.zone).ok()) {
        now = now.with_time_zone(zone);
    }
    let settings = &here.desktop.settings;
    let hours = hours(settings, &here.desktop.words);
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
    system(ui, here, &told, &now);
    here.part(ui, to_say("Clock on the bar"));
    card(ui, here, |ui, here| {
        let hours = [to_say("As in the language"), to_say("12 hours"), to_say("24 hours")];
        choice(ui, here, CLOCK, &HOURS, &hours);
        switch(ui, here, SECONDS, "", &BAR_SECONDS);
        switch(ui, here, DATE, "", &BAR_DATE);
        switch(ui, here, EVENT, to_say("Those of today, from your calendar"), &BAR_EVENT);
    });
    second(ui, here);
    alarms::draw(ui, here);
    servers::draw(ui, here);
}

/// What stands beside the days in the control panel.
fn second(ui: &mut Ui, here: &mut Here) {
    here.part(ui, to_say("Calendar of the control panel"));
    card(ui, here, |ui, here| {
        let names = [
            to_say("None"),
            to_say("Chinese lunar"),
            to_say("Thai lunar, with the holy days"),
            to_say("Islamic (Umm al-Qura)"),
        ];
        let note = match here.desktop.settings.get(&SECOND_CALENDAR) {
            SecondCalendar::Nothing | SecondCalendar::Chinese => to_say("Small, below each day"),
            SecondCalendar::Thai => to_say("Its days are known until November 2028"),
            SecondCalendar::Islamic => to_say("Where the moon has to be seen first, a month can begin later"),
        };
        noted_choice(ui, here, SECOND, note, &SECOND_CALENDAR, &names);
    });
}

/// The clock of the whole computer.
fn system(ui: &mut Ui, here: &mut Here, told: &Told<Clock>, now: &jiff::ZonedDateTime) {
    here.part(ui, to_say("Date and time"));
    failed(ui, here, told.why.as_ref());
    let Some(clock) = &told.is else {
        card(ui, here, |ui, here| {
            let name = here.say(ZONE);
            let zone = now.time_zone().iana_name().unwrap_or("UTC").replace('_', " ");
            fact(ui, here, &name, &zone);
        });
        return;
    };
    card(ui, here, |ui, here| {
        network(ui, here, clock);
        if !clock.is_from_network {
            by_hand(ui, here, now);
        }
        zones(ui, here, clock);
    });
}

fn change(here: &Here, job: impl FnOnce() -> Result<(), Why> + Send + 'static) {
    if let Some(service) = &here.computer.clock {
        service.change(job);
    }
}

fn network(ui: &mut Ui, here: &mut Here, clock: &Clock) {
    let name = here.say(NETWORK);
    let note = match (clock.can_be, clock.is_from_network, clock.is_right) {
        (false, false, _) => to_say("This computer has no program that asks for it"),
        (_, true, Some(true)) => to_say("The clock is right"),
        (_, true, Some(false)) => to_say("Nobody has answered yet"),
        _ => "",
    };
    let note = if note.is_empty() { String::new() } else { here.say(note) };
    row(ui, here, &name, &note, |ui, here| {
        if clock.can_be
            && let Some(is) = toggle(ui, &name, clock.is_from_network)
        {
            change(here, move || set_from_network(is));
        }
    });
}

fn by_hand(ui: &mut Ui, here: &mut Here, now: &jiff::ZonedDateTime) {
    let name = here.say(BY_HAND);
    let mut typed = here.computer.typed_time.take().unwrap_or_else(|| now.strftime(FORM).to_string());
    let before = typed.clone();
    let time = DateTime::strptime(FORM, typed.trim()).ok();
    let time = time.and_then(|time| time.to_zoned_datetime(now.time_zone().clone()).ok());
    let mut is_set = false;
    row(ui, here, &name, &here.say("Year, month, day, hours and minutes"), |ui, here| {
        let field = ui.add(TextField::new(name.as_str(), &mut typed).width(170.0));
        let set = here.say("Set");
        is_set = (field.submitted(ui) || ui.button(&*set).clicked) && time.is_some();
    });
    if let Some(time) = time.filter(|_| is_set) {
        let time = time.timestamp().as_microsecond();
        change(here, move || set_time(time));
    } else if typed != before || typed != now.strftime(FORM).to_string() {
        // Else it goes on with the clock.
        here.computer.typed_time = Some(typed);
    }
}

fn zones(ui: &mut Ui, here: &mut Here, clock: &Clock) {
    let name = here.say(ZONE);
    let known = here.computer.zones.get_or_insert_with(|| {
        let mut all: Vec<String> = db().available().map(|name| name.to_string()).collect();
        // The others are old names of the same ones.
        all.retain(|name| name == "UTC" || name.contains('/') && !OLD.iter().any(|old| name.starts_with(old)));
        all.sort();
        all.dedup();
        all
    });
    let mut known = known.clone();
    // An old name, such as Etc/UTC, is shown as well while it is the chosen one.
    if !clock.zone.is_empty() && !known.contains(&clock.zone) {
        known.insert(0, clock.zone.clone());
    }
    let names: Vec<String> = known.iter().map(|name| name.replace('_', " ")).collect();
    let mut place = known.iter().position(|name| *name == clock.zone).unwrap_or(usize::MAX);
    row(ui, here, &name, "", |ui, here| {
        if one_of_said(ui, &name, &mut place, &names) {
            let zone = known[place].clone();
            change(here, move || set_zone(&zone));
        }
    });
}

const OLD: [&str; 13] = [
    "Brazil/",
    "Canada/",
    "Chile/",
    "Etc/",
    "Mexico/",
    "SystemV/",
    "US/",
    "posix/",
    "right/",
    "posixrules",
    "localtime",
    "Mideast/",
    "leap",
];
