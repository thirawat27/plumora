//! What is wrong now, and programs that have ended by themselves, with all that is known of them.

use alovira::{Icon, Ui, Widgets};
use plumora_look::link::{Act, Crash, CrashAct, Ended};
use plumora_look::programs::Start;
use plumora_look::settings::CRASHES;
use plumora_look::words::{at, now, to_say};

use crate::here::Here;
use crate::pages::why;
use crate::rows::{card, fact, press, row, sign, switch, thing};

const TELL: &str = to_say("Tell when a program ends by itself");
const LIST: &str = to_say("Programs that have ended by themselves");

pub const FINDS: &[&str] = &[TELL, LIST, to_say("Crashes"), why::FINDS[0], why::FINDS[1], why::FINDS[2], why::FINDS[3]];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    why::draw(ui, here);
    here.part(ui, LIST);
    card(ui, here, |ui, here| {
        switch(ui, here, TELL, to_say("What is known of it stays on this computer, and is never sent"), &CRASHES);
    });
    let all = here.computer.crashes.clone();
    card(ui, here, |ui, here| {
        if all.is_empty() {
            let text = here.say(if here.desktop.settings.get(&CRASHES) {
                to_say("No program has ended by itself.")
            } else {
                to_say("Nothing is kept as long as this is off.")
            });
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        }
        for crash in &all {
            ui.keyed(crash.number, |ui| one(ui, here, crash));
        }
    });
    if all.len() > 1 {
        let name = here.say("Forget all of them");
        if press(ui, here, &name) {
            here.act(Act::Crash(CrashAct::ForgetAll));
        }
    }
}

fn one(ui: &mut Ui, here: &mut Here, crash: &Crash) {
    let when = when(here, crash.time);
    let why = why(here, crash.how);
    let note = match crash.times {
        0 | 1 => format!("{when} · {why}"),
        times => {
            let times = here.fill("{count} times", &[("count", &times.to_string())]);
            format!("{when} · {times} · {why}")
        }
    };
    let note = if crash.is_part { format!("{} · {note}", here.say("A part of the desktop")) } else { note };
    let is_open = here.computer.opened_crash == Some(crash.number);
    thing(ui, here, &crash.name, &note, |ui, here| {
        let program = here.desktop.programs.called(&crash.program).cloned();
        if let Some(program) = program
            && ui.button(&*here.say("Open again")).clicked
        {
            plumora_look::start(&program, &Start::default());
        }
        if ui.button(&*here.say("Details")).clicked {
            here.computer.opened_crash = (!is_open).then_some(crash.number);
        }
        let tip = here.say("Forget it");
        if sign(ui, Icon::Trash, &tip) {
            here.act(Act::Crash(CrashAct::Forget(crash.number)));
        }
    });
    if !is_open {
        return;
    }
    let long = match crash.long {
        seconds @ 0..120 => here.fill("{seconds} s", &[("seconds", &seconds.to_string())]),
        seconds => here.fill("{minutes} min", &[("minutes", &(seconds / 60).to_string())]),
    };
    let facts = [
        (to_say("Program file"), crash.file.clone()),
        (to_say("Ended with"), crash.how.technical()),
        (to_say("It ran for"), long),
        (to_say("Its memory is kept in"), crash.record.clone().unwrap_or_default()),
    ];
    for (name, value) in facts.iter().filter(|(_, value)| !value.is_empty()) {
        fact(ui, here, &here.say(name), value);
    }
    let name = here.say("For a report to those who make it");
    let note = here.say("Without names of files and without what you have typed");
    row(ui, here, &name, &note, |ui, here| {
        let (copy, copied) = (here.say("Copy"), here.say("Copied"));
        let id = ui.name("copied");
        let until: f64 = ui.ctx.get(id);
        let is_copied = ui.ctx.time() < until;
        if ui.button(if is_copied { &*copied } else { &*copy }).clicked {
            let time = at(crash.time).map(|time| time.strftime("%Y-%m-%d %H:%M:%S %:z").to_string());
            ui.ctx.copy_text(crash.report(&time.unwrap_or_default()));
            let until = ui.ctx.time() + 2.0;
            ui.ctx.set(id, until);
            ui.ctx.request_repaint_after(std::time::Duration::from_millis(2050));
        }
    });
}

fn when(here: &Here, time: i64) -> String {
    let Some(time) = at(time) else { return String::new() };
    let words = &here.desktop.words;
    let hours = plumora_look::hours(&here.desktop.settings, words);
    let day = words.near(time.date(), now().date());
    words.fill("{day}, {time}", &[("day", &day), ("time", &words.time(time.time(), hours, false))])
}

fn why(here: &Here, how: Ended) -> String {
    here.say(match how {
        Ended::Signal(7 | 11) => to_say("It used memory that is not its own"),
        Ended::Signal(5 | 6) | Ended::Code(101) => to_say("It found a mistake in itself and stopped"),
        Ended::Signal(4 | 8) => to_say("It asked for something that the processor cannot do"),
        Ended::Signal(31) => to_say("It did something that it may not do"),
        Ended::Code(126 | 127) => to_say("Something that it needs is missing or broken"),
        _ => to_say("It has ended with a mistake"),
    })
}
