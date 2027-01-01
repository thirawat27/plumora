//! The batteries, and what counts more: that they last, or a fast computer.

use alovira::{Progress, Ui};
use plumora_look::link::{Act, Battery, Flow, Plan, Power, PowerAct, Thing};
use plumora_look::settings::{
    AWAKE, BAR_PERCENT, BEFORE_EVENTS, LID, POWER_BUTTON, SCREENS_OFF, SLEEP_DEEP, SLEEP_ON_BATTERY, SLEEP_PLUGGED_IN,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{amount, card, choice, missing, number, one_of, percent, row, slider, switch};

const PLAN: &str = to_say("Energy mode");
const BATTERY: &str = to_say("Battery");
const PERCENT: &str = to_say("Battery in percent");
const EVENTS: &str = to_say("Say when it will not last for an event");
const KEYS: &str = to_say("Light of the keyboard");
const THINGS: &str = to_say("Batteries of other devices");

const SCREENS: &str = to_say("Screens off after");
const STAYS: &str = to_say("Stay awake");
const ALONE: &str = to_say("Sleep after");
const ON_BATTERY: &str = to_say("Sleep on battery after");
const DEEP: &str = to_say("Hibernate when the battery is nearly empty");
const SLEEPS: &str = to_say("Sleep when the lid is closed");
const BUTTON: &str = to_say("Power button");

pub const FINDS: &[&str] =
    &[PLAN, STAYS, SCREENS, ALONE, ON_BATTERY, DEEP, SLEEPS, BUTTON, BATTERY, PERCENT, EVENTS, KEYS, THINGS];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let power = here.computer.power.clone().unwrap_or_default();
    if power.battery.is_some() || !power.plans.is_empty() || power.keys.is_some() {
        card(ui, here, |ui, here| energy(ui, here, &power));
    }
    if power.plans.is_empty() {
        let text = here.say("The energy mode cannot be chosen on this computer. It needs power-profiles-daemon.");
        missing(ui, here, &text);
    }
    let minutes = format!(" {}", here.say("min"));
    here.part(ui, to_say("Screen and sleep"));
    card(ui, here, |ui, here| {
        switch(ui, here, STAYS, to_say("For a film or a talk. It does not lock, darken or sleep by itself"), &AWAKE);
        number(ui, here, SCREENS, to_say("When nobody uses the computer. 0 is never"), &SCREENS_OFF, &minutes);
        if power.battery.is_some() {
            number(ui, here, ON_BATTERY, "", &SLEEP_ON_BATTERY, &minutes);
            number(ui, here, ALONE, to_say("While it is plugged in"), &SLEEP_PLUGGED_IN, &minutes);
        } else {
            number(ui, here, ALONE, "", &SLEEP_PLUGGED_IN, &minutes);
        }
        if here.computer.sleeps_deep {
            switch(ui, here, DEEP, to_say("What is open goes to the disk while the computer sleeps"), &SLEEP_DEEP);
        }
    });
    here.part(ui, to_say("Buttons and lid"));
    card(ui, here, |ui, here| {
        let does = [to_say("Ask what to do"), to_say("Sleep"), to_say("Shut down"), to_say("Nothing")];
        choice(ui, here, BUTTON, &POWER_BUTTON, &does);
        if power.battery.is_some() {
            switch(ui, here, SLEEPS, "", &LID);
        }
    });
    if !power.things.is_empty() {
        let heading = here.say(THINGS);
        here.heading(ui, &heading);
        card(ui, here, |ui, here| {
            for (number, Thing { name, level: is, fills, .. }) in power.things.iter().enumerate() {
                let note = if *fills { here.say("Charging") } else { String::new() };
                let name = if name.is_empty() { here.say("Device without a name") } else { name.clone() };
                ui.keyed(number, |ui| level(ui, here, &name, &note, *is));
            }
        });
    }
}

/// What there is, and what it is used for.
fn energy(ui: &mut Ui, here: &mut Here, power: &Power) {
    if let Some(battery) = power.battery {
        let (name, note) = (here.say(BATTERY), said(here, battery));
        level(ui, here, &name, &note, battery.level);
        switch(ui, here, PERCENT, to_say("Beside its sign on the bar"), &BAR_PERCENT);
        switch(ui, here, EVENTS, to_say("The next one of today in your calendar"), &BEFORE_EVENTS);
    }
    if !power.plans.is_empty() {
        let name = here.say(PLAN);
        let names: Vec<&str> = power.plans.iter().map(|plan| name_of(*plan)).collect();
        let mut place = power.plans.iter().position(|plan| Some(*plan) == power.plan).unwrap_or_default();
        row(ui, here, &name, "", |ui, here| {
            if one_of(ui, here, &name, &mut place, &names) {
                here.act(Act::Power(PowerAct::Plan(power.plans[place])));
            }
        });
    }
    if let Some(keys) = power.keys {
        let name = here.say(KEYS);
        row(ui, here, &name, "", |ui, here| {
            if let Some(now) = slider(ui, &name, keys.now, 0, keys.most) {
                if let Some(light) = here.computer.power.as_mut().and_then(|power| power.keys.as_mut()) {
                    light.now = now;
                }
                here.act(Act::Power(PowerAct::Keys(now)));
            }
            amount(ui, &percent(keys.now, keys.most));
        });
    }
}

fn level(ui: &mut Ui, here: &mut Here, name: &str, note: &str, level: u8) {
    row(ui, here, name, note, |ui, _| {
        ui.add(Progress::new(name, f32::from(level) / 100.0).width(160.0));
        amount(ui, &percent(level.into(), 100));
    });
}

fn name_of(plan: Plan) -> &'static str {
    match plan {
        Plan::Saver => to_say("Save energy"),
        Plan::Balanced => to_say("Balanced"),
        Plan::Fast => to_say("Fast"),
    }
}

fn said(here: &Here, battery: Battery) -> String {
    let time = battery.minutes.map(|all| {
        let (hours, minutes) = ((all / 60).to_string(), (all % 60).to_string());
        here.fill("{hours} h {minutes} min", &[("hours", &hours), ("minutes", &minutes)])
    });
    match (battery.flow, time) {
        (Flow::Drains, Some(time)) => here.fill("{time} left", &[("time", &time)]),
        (Flow::Drains, None) => here.say("On battery"),
        (Flow::Fills, Some(time)) => here.fill("Full in {time}", &[("time", &time)]),
        (Flow::Fills, None) => here.say("Charging"),
        (Flow::Rests, _) => here.say("Plugged in"),
    }
}
