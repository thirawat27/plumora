//! What changes by itself when the computer comes into a Wi-Fi network that somebody knows.

use std::time::Duration;

use alovira::{Icon, Ui};
use plumora_look::link::{Net, Network, Stand};
use plumora_look::settings::{Kind, NETWORK_PLACES, NetworkPlace, PROGRAM_SETS, keep_place};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::printers::read;
use crate::rows::{card, one_of_said, row, sign, thing};
use crate::service::Service;

pub const PLACES: &str = to_say("What changes in your networks");
const SOUND: &str = to_say("How loud it is there");
const OUTPUT: &str = to_say("Play sound on");
const PRINTER: &str = to_say("Print there on");
const OPEN: &str = to_say("Open a set of programs");
const QUIET: &str = to_say("Do not disturb");
/// The volumes that one can choose here. The file can have others.
const VOLUMES: [u16; 5] = [0, 25, 50, 75, 100];

/// The button in the row of a network that shows and hides its rows.
pub fn button(ui: &mut Ui, here: &mut Here, net: &Net) {
    if net.is_known || net.stand == Stand::On {
        toggle(ui, here, &net.name);
    }
}

fn toggle(ui: &mut Ui, here: &mut Here, network: &str) {
    let is_open = here.computer.place.as_deref() == Some(network);
    let tip = here.say(if is_open { to_say("Hide what changes here") } else { to_say("What changes here") });
    if sign(ui, Icon::Gear, &tip) {
        here.computer.place = (!is_open).then(|| network.to_string());
    }
}

/// The rows below it.
pub fn draw(ui: &mut Ui, here: &mut Here, network: &str) {
    if here.computer.place.as_deref() != Some(network) {
        return;
    }
    let all = here.desktop.settings.get(&NETWORK_PLACES);
    let before = all.iter().find(|place| place.network == network);
    let before = before.cloned().unwrap_or_else(|| NetworkPlace::of(network));
    let mut place = before.clone();
    let of_volume = |here: &Here, volume: u16| {
        if volume == 0 { here.say("Silent") } else { format!("{volume} %") }
    };
    let volumes = VOLUMES.map(|volume| (volume, of_volume(here, volume)));
    let kept = place.volume.map(|volume| of_volume(here, volume)).unwrap_or_default();
    one(ui, here, SOUND, &volumes, &mut place.volume, &kept);

    let sound = here.computer.sound.iter().flat_map(|sound| &sound.outputs);
    let outputs: Vec<_> = sound.map(|output| (output.id.clone(), output.name.clone())).collect();
    one_word(ui, here, OUTPUT, &outputs, &mut place.output);
    let printers = here.computer.printers.get_or_insert_with(|| Service::new(read)).look(ui).is.unwrap_or_default();
    let printers: Vec<_> = printers.all.into_iter().map(|printer| (printer.id, printer.name)).collect();
    one_word(ui, here, PRINTER, &printers, &mut place.printer);
    let sets = here.desktop.settings.get(&PROGRAM_SETS);
    let sets: Vec<_> = sets.into_iter().map(|set| (set.name.clone(), set.name)).collect();
    one_word(ui, here, OPEN, &sets, &mut place.open);
    let quiet = [(true, here.say("On")), (false, here.say("Off"))];
    one(ui, here, QUIET, &quiet, &mut place.quiet, "");
    if place != before {
        keep(ui, here, all, place);
    }
}

/// Nothing to choose from and nothing chosen needs no row. What is not there now keeps its name.
fn one_word(ui: &mut Ui, here: &mut Here, name: &str, all: &[(String, String)], is: &mut Option<String>) {
    if !all.is_empty() || is.is_some() {
        let kept = is.clone().unwrap_or_default();
        one(ui, here, name, all, is, &kept);
    }
}

/// `kept` is the name of what is chosen if it is not among them.
fn one<T: Clone + PartialEq>(
    ui: &mut Ui,
    here: &mut Here,
    name: &str,
    all: &[(T, String)],
    is: &mut Option<T>,
    kept: &str,
) {
    let mut all = all.to_vec();
    if let Some(is) = is.as_ref().filter(|is| !all.iter().any(|(one, _)| one == *is)) {
        all.push((is.clone(), kept.into()));
    }
    let names: Vec<String> =
        [here.say("Leave it as it is")].into_iter().chain(all.iter().map(|it| it.1.clone())).collect();
    let mut place = is.as_ref().and_then(|is| all.iter().position(|(one, _)| one == is)).map_or(0, |place| place + 1);
    let name = here.say(name);
    row(ui, here, &name, "", |ui, _| {
        if one_of_said(ui, &name, &mut place, &names) {
            *is = place.checked_sub(1).map(|place| all[place].0.clone());
        }
    });
}

fn keep(ui: &mut Ui, here: &mut Here, mut all: Vec<NetworkPlace>, place: NetworkPlace) {
    keep_place(&mut all, place);
    here.set_written(NETWORK_PLACES.name, NETWORK_PLACES.kind.write(&all).to_string());
    // The daemon may have to say it first.
    ui.ctx.request_repaint_after(Duration::from_millis(100));
}

/// All of them, also those of networks that are not heard now.
pub fn all(ui: &mut Ui, here: &mut Here, network: &Network) {
    here.part(ui, PLACES);
    let all = here.desktop.settings.get(&NETWORK_PLACES);
    card(ui, here, |ui, here| {
        if all.is_empty() {
            let text = here.say("The gear of a network that you know sets how loud it is there, and what opens.");
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        }
        for place in &all {
            let is_near = network.nets.iter().any(|net| net.name == place.network);
            let about = about(here, place);
            ui.keyed(("place", &place.network), |ui| {
                thing(ui, here, &place.network, &about, |ui, here| {
                    let tip = here.say("Change nothing there");
                    if sign(ui, Icon::Trash, &tip) {
                        keep(ui, here, all.clone(), NetworkPlace::of(&place.network));
                    }
                    if !is_near {
                        toggle(ui, here, &place.network);
                    }
                });
                if !is_near {
                    draw(ui, here, &place.network);
                }
            });
        }
    });
}

fn about(here: &Here, place: &NetworkPlace) -> String {
    let outputs = || here.computer.sound.iter().flat_map(|sound| &sound.outputs);
    let output = |id: &String| outputs().find(|it| it.id == *id).map_or_else(|| id.clone(), |it| it.name.clone());
    let all = [
        place.volume.map(|volume| match volume {
            0 => here.say("The sound is off"),
            volume => here.fill("The volume is {name}", &[("name", &format!("{volume} %"))]),
        }),
        place.output.as_ref().map(output),
        place.printer.as_ref().map(|id| id.replace('_', " ")),
        place.open.clone(),
        place.quiet.map(|is| here.say(if is { "Nothing disturbs you" } else { "Notifications pop up again" })),
    ];
    all.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}
