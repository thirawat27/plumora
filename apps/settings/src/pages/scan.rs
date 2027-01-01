//! Joins a Wi-Fi network whose code is in front of the camera or in a picture.

use std::path::Path;

use alovira::{ResponseExt, Spinner, TextField, Ui, Widgets};
use plumora_base::clean;
use plumora_look::link::{Act, Guard, NetworkAct};
use plumora_look::words::to_say;

use crate::command::is_there;
use crate::here::{Here, Scan};
use crate::moving::place_of;
use crate::rows::{card, row};
use crate::scan::{CAMERA, Found, PICTURE, Reader, Unread, cameras};

pub const SCAN: &str = to_say("Join with a code");
const SOON: std::time::Duration = std::time::Duration::from_millis(100);

/// The row with the ways to begin.
pub fn way(ui: &mut Ui, here: &mut Here) {
    // The first look takes a moment, and a camera can come later.
    let (can_look, can_read) = (is_there(CAMERA), is_there(PICTURE));
    let camera = cameras().into_iter().next();
    let note = match (can_look, can_read, &camera) {
        (false, false, _) => to_say("It needs the programs zbarcam and zbarimg of ZBar, which are not there"),
        (false, true, _) => to_say("The camera needs the program zbarcam of ZBar, which is not there"),
        (true, _, None) => to_say("There is no camera, but a picture of the code will do"),
        (true, _, Some(_)) => to_say("From a phone that shares its Wi-Fi, a router or a card"),
    };
    row(ui, here, &here.say(SCAN), &here.say(note), |ui, here| {
        ui.enabled(can_look && camera.is_some(), |ui| {
            if ui.button(&*here.say("Scan a code")).clicked
                && let Some(camera) = &camera
            {
                here.computer.scan = Scan::Reads { reader: Reader::camera(camera), is_camera: true };
            }
        });
        ui.enabled(can_read, |ui| {
            if ui.button(&*here.say("From a picture")).clicked {
                here.computer.scan = Scan::Picture(String::new());
            }
        });
    });
}

/// What goes on, below the networks.
pub fn draw(ui: &mut Ui, here: &mut Here) {
    let scan = std::mem::take(&mut here.computer.scan);
    if matches!(scan, Scan::No) {
        return;
    }
    let heading = here.say(SCAN);
    here.heading(ui, &heading);
    let mut next = Scan::No;
    card(ui, here, |ui, here| {
        next = match scan {
            Scan::No => Scan::No,
            Scan::Reads { reader, is_camera } => reads(ui, here, reader, is_camera),
            Scan::Picture(path) => picture(ui, here, path),
            Scan::Found(found) => ask(ui, here, found),
            Scan::Not(why, is_camera) => not(ui, here, why, is_camera),
        };
    });
    here.computer.scan = next;
}

fn reads(ui: &mut Ui, here: &mut Here, reader: Reader, is_camera: bool) -> Scan {
    let (name, note) = if is_camera {
        (to_say("Hold the code before the camera"), to_say("Near enough to fill half of the picture, and still"))
    } else {
        (to_say("Looking at the picture"), "")
    };
    let note = if note.is_empty() { String::new() } else { here.say(note) };
    let is_over = row(ui, here, &here.say(name), &note, |ui, here| {
        ui.add(Spinner::default().diameter(18.0));
        ui.button(&*here.say("Cancel")).clicked
    });
    match reader.told() {
        _ if is_over => Scan::No,
        Some(Ok(found)) => Scan::Found(found),
        Some(Err(why)) => Scan::Not(why, is_camera),
        None => {
            ui.ctx.request_repaint_after(SOON);
            Scan::Reads { reader, is_camera }
        }
    }
}

fn picture(ui: &mut Ui, here: &mut Here, mut path: String) -> Scan {
    let is_file = |path: &str| Path::new(path).is_absolute() && Path::new(path).is_file();
    let whole = place_of(path.trim()).to_string_lossy().into_owned();
    let note = if path.is_empty() || is_file(&whole) { String::new() } else { here.say("There is no such file") };
    let mut next = None;
    row(ui, here, &here.say("Picture of the code"), &note, |ui, here| {
        let hint = here.say("Where the picture is, such as /home/me/sea.jpg");
        let is_sent = ui.add(TextField::new(hint.as_str(), &mut path).width(240.0)).submitted(ui);
        if ui.button(&*here.say("Cancel")).clicked {
            next = Some(Scan::No);
        }
        ui.enabled(is_file(&whole), |ui| {
            if (ui.prominent_button(&*here.say("Read the code")).clicked || is_sent) && is_file(&whole) {
                next = Some(Scan::Reads { reader: Reader::picture(Path::new(&whole)), is_camera: false });
            }
        });
    });
    next.unwrap_or(Scan::Picture(path))
}

/// Nobody joins a network only because its code was there.
fn ask(ui: &mut Ui, here: &mut Here, found: Found) -> Scan {
    let name = clean(&String::from_utf8_lossy(&found.net.name));
    let note = here.say(match (found.net.guard, found.is_hidden) {
        (Guard::Open, _) => to_say("Open: everybody can read along"),
        (_, true) => to_say("With a password, which is in the code. It hides its name"),
        (_, false) => to_say("With a password, which is in the code"),
    });
    let mut wanted = None;
    row(ui, here, &name, &note, |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            wanted = Some(false);
        }
        if ui.prominent_button(&*here.say("Connect")).clicked {
            wanted = Some(true);
        }
    });
    match wanted {
        None => return Scan::Found(found),
        Some(true) => {
            here.act(Act::Network(NetworkAct::Join { net: found.net, password: found.password }));
        }
        Some(false) => {
            if let Some(password) = found.password {
                plumora_base::forget(password.0);
            }
        }
    }
    Scan::No
}

fn not(ui: &mut Ui, here: &mut Here, why: Unread, is_camera: bool) -> Scan {
    let why_not = match (why, is_camera) {
        (Unread::Other, _) => to_say("This code is not for a Wi-Fi network"),
        (Unread::Broken, _) => to_say("The code is broken: its name or its password cannot be right"),
        (Unread::Company, _) => to_say("This network needs an account, which cannot be in a code"),
        (Unread::Old, _) => to_say("Protected by WEP, which is broken"),
        (Unread::NoCode, _) => to_say("No code can be seen in it"),
        (Unread::Closed, true) => to_say("The camera does not open. Another program may use it"),
        (Unread::Closed, false) => to_say("The picture cannot be read"),
        (Unread::Late, _) => to_say("No code came, so it has stopped"),
    };
    let mut next = Scan::Not(why, is_camera);
    row(ui, here, &here.say("No network"), &here.say(why_not), |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            next = Scan::No;
        }
        if ui.prominent_button(&*here.say("Try again")).clicked {
            next = match cameras().first().filter(|_| is_camera) {
                Some(camera) => Scan::Reads { reader: Reader::camera(camera), is_camera },
                None => Scan::Picture(String::new()),
            };
        }
    });
    next
}
