//! Lets others go online through this computer.

use alovira::{TextField, Ui, Widgets};
use plumora_look::link::{Act, Hotspot, Network, NetworkAct, Secret, Stand, Target};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pages::invite;
use crate::rows::{card, row, toggle};

pub const HOTSPOT: &str = to_say("Hotspot");
const FIELD: f32 = 220.0;
/// In bytes, as Wi-Fi wants it.
const LONGEST_NAME: usize = 32;
const PASSWORD: std::ops::RangeInclusive<usize> = 8..=63;

pub fn draw(ui: &mut Ui, here: &mut Here, network: &Network) {
    let Some(hotspot) = &network.hotspot else { return };
    let heading = here.say(HOTSPOT);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        switch(ui, here, hotspot);
        if let Some(name) = &hotspot.name {
            invite::draw(ui, here, name.as_bytes(), true);
        }
        form(ui, here);
    });
}

fn switch(ui: &mut Ui, here: &mut Here, hotspot: &Hotspot) {
    let name = hotspot.name.clone().unwrap_or_else(|| here.say(HOTSPOT));
    let note = here.say(match hotspot.stand {
        Stand::On => to_say("Others go online through this computer"),
        Stand::Begins => to_say("Starting"),
        Stand::Off => to_say("Lets others go online through this computer. Its own Wi-Fi may end meanwhile."),
    });
    row(ui, here, &name, &note, |ui, here| {
        let title = here.say(HOTSPOT);
        if let Some(is) = toggle(ui, &title, hotspot.stand != Stand::Off) {
            match (is, &hotspot.name) {
                (false, _) => here.act(Act::Network(NetworkAct::Leave(Target::Hotspot))),
                (true, Some(_)) => here.act(Act::Network(NetworkAct::Share(None))),
                (true, None) => open(here, String::new()),
            }
        }
        if let Some(name) = hotspot.name.as_ref().filter(|_| hotspot.stand != Stand::Off) {
            invite::button(ui, here, name.as_bytes(), true);
        }
        if here.computer.hotspot.is_none() && hotspot.name.is_some() && ui.button(&*here.say("Change")).clicked {
            open(here, hotspot.name.clone().unwrap_or_default());
        }
    });
}

fn open(here: &mut Here, name: String) {
    let own = || rustix::system::uname().nodename().to_string_lossy().chars().take(LONGEST_NAME).collect();
    here.computer.hotspot = Some([if name.is_empty() { own() } else { name }, String::new()]);
}

fn form(ui: &mut Ui, here: &mut Here) {
    let Some([mut name, mut password]) = here.computer.hotspot.take() else { return };
    let mut wanted = None;
    let title = here.say("Name");
    row(ui, here, &title, "", |ui, _| {
        ui.add(TextField::new(title.as_str(), &mut name).width(FIELD).max_length(LONGEST_NAME));
    });
    let title = here.say("Password");
    let note = here.say("At least 8 signs. Others need it to join.");
    row(ui, here, &title, &note, |ui, _| {
        // It is there to be told to others.
        let field = ui.add(TextField::new(title.as_str(), &mut password).width(FIELD).max_length(*PASSWORD.end()));
        wanted = alovira::ResponseExt::submitted(&field, ui).then_some(true);
    });
    row(ui, here, "", "", |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            wanted = Some(false);
        }
        if ui.prominent_button(&*here.say("Start")).clicked {
            wanted = Some(true);
        }
    });
    let is_good = (1..=LONGEST_NAME).contains(&name.trim().len()) && PASSWORD.contains(&password.len());
    match wanted {
        Some(false) => {}
        Some(true) if is_good && password.is_ascii() => {
            let share = Some((name.trim().to_string(), Secret(password)));
            here.act(Act::Network(NetworkAct::Share(share)));
        }
        _ => here.computer.hotspot = Some([name, password]),
    }
}
