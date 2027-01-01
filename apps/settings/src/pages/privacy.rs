//! What others can reach of the computer, and what it remembers.

use std::path::PathBuf;
use std::{fs, io};

use alovira::{Ui, Widgets};
use plumora_base::complain;
use plumora_look::link::{Act, ClipAct};
use plumora_look::programs::home;
use plumora_look::settings::{CLIPS, LOCK_AFTER, LOCK_GRACE, LOCK_NOTICES, LOCK_SLEEP};
use plumora_look::words::to_say;

use crate::firewall::{Kind, read, set};
use crate::here::Here;
use crate::pages::{rights, thunder};
use crate::rows::{card, choice, failed, missing, number, row, switch, toggle};
use crate::service::{Service, Why};

const FIREWALL: &str = to_say("Firewall");
const FILES: &str = to_say("Last files");
const COPIED: &str = to_say("What you have copied");
const MOST: &str = to_say("How many copied things are kept");
const PROGRAMS: &str = to_say("Last programs");

const AFTER: &str = to_say("Lock the screens after");
const GRACE: &str = to_say("Without a password for");
const SLEEP: &str = to_say("Lock the screens before the computer sleeps");
const NEWS: &str = to_say("New notifications on locked screens");

pub const FINDS: &[&str] = &[
    AFTER,
    GRACE,
    SLEEP,
    NEWS,
    FIREWALL,
    FILES,
    PROGRAMS,
    COPIED,
    MOST,
    thunder::HEADING,
    rights::NOW,
    rights::RIGHTS,
    rights::BEHIND,
    to_say("Security"),
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    lock(ui, here);
    firewall(ui, here);
    thunder::draw(ui, here);
    rights::draw(ui, here);
    let heading = here.say("What the computer remembers");
    here.heading(ui, &heading);
    let places = [
        (FILES, to_say("Those that programs have opened"), "XDG_DATA_HOME", ".local/share", "recently-used.xbel"),
        (PROGRAMS, to_say("Those from the start menu"), "XDG_STATE_HOME", ".local/state", "plumora/started"),
    ];
    card(ui, here, |ui, here| {
        for (name, note, variable, usual, file) in places {
            let folder = std::env::var_os(variable).map(PathBuf::from).filter(|folder| folder.is_absolute());
            let file = folder.unwrap_or_else(|| home().join(usual)).join(file);
            let is_there = file.metadata().is_ok_and(|it| it.len() > 0);
            let (name, note) = (here.say(name), here.say(if is_there { note } else { "There is nothing" }));
            row(ui, here, &name, &note, |ui, here| {
                if is_there && ui.button(&*here.say("Forget them")).clicked {
                    match fs::remove_file(&file) {
                        Err(error) if error.kind() != io::ErrorKind::NotFound => {
                            complain!("plumora-settings: {} stays: {error}", file.display());
                        }
                        _ => {}
                    }
                }
            });
        }
        let (name, note) = (here.say(COPIED), here.say("Never written to the disk, and without passwords"));
        row(ui, here, &name, &note, |ui, here| {
            if ui.button(&*here.say("Forget them")).clicked {
                here.act(Act::Clip(ClipAct::ForgetAll));
            }
        });
        number(ui, here, MOST, "", &CLIPS, "");
    });
}

fn lock(ui: &mut Ui, here: &mut Here) {
    let heading = here.say("Locked screens");
    here.heading(ui, &heading);
    let (minutes, seconds) = (format!(" {}", here.say("min")), here.say(" s"));
    card(ui, here, |ui, here| {
        number(ui, here, AFTER, to_say("When nobody uses the computer. 0 is never"), &LOCK_AFTER, &minutes);
        if here.desktop.settings.get(&LOCK_AFTER) > 0 {
            number(ui, here, GRACE, to_say("A key is enough so long"), &LOCK_GRACE, &seconds);
        }
        switch(ui, here, SLEEP, "", &LOCK_SLEEP);
        choice(ui, here, NEWS, &LOCK_NOTICES, &[to_say("How many"), to_say("None"), to_say("With their text")]);
    });
}

fn firewall(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.firewall.get_or_insert_with(|| Service::new(read)).look(ui);
    failed(ui, here, told.why.as_ref());
    let Some(wall) = told.is else {
        if told.why == Some(Why::Missing) {
            let text = here.say("There is no firewall. Install firewalld or ufw to have one.");
            missing(ui, here, &text);
        }
        return;
    };
    card(ui, here, |ui, here| {
        let name = here.say(FIREWALL);
        let note = match (wall.is_on, wall.can_change) {
            (_, false) => to_say("Its service has to be started and ended by hand here"),
            (true, _) => to_say("Others in the network only reach what is allowed"),
            (false, _) => to_say("Others in the network can reach every open program"),
        };
        let kind = if wall.kind == Kind::Ufw { "ufw" } else { "firewalld" };
        row(ui, here, &format!("{name} · {kind}"), &here.say(note), |ui, here| {
            if let Some(is) = toggle(ui, &name, wall.is_on).filter(|_| wall.can_change)
                && let Some(service) = &here.computer.firewall
            {
                service.change(move || set(wall.kind, is));
            }
        });
    });
}
