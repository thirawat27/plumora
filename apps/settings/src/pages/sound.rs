//! What plays, what hears, and how loud.

use alovira::{Icon, ResponseExt, Ui, Widgets, icons};
use plumora_look::link::{Act, Device, Level, Sound, SoundAct, Source};
use plumora_look::settings::SOUND_EVENTS;
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{amount, card, missing, one_of_said, percent, row, slider, switch};

const PLAY: &str = to_say("Play on");
const LOUD: &str = to_say("Volume");
const HEAR: &str = to_say("Hear with");
const HEARS: &str = to_say("Sensitivity");
const PROGRAMS: &str = to_say("Programs");
const EVENTS: &str = to_say("Sounds of the desktop");

pub const FINDS: &[&str] = &[PLAY, LOUD, HEAR, HEARS, PROGRAMS, EVENTS, to_say("Microphone"), to_say("Speaker")];

/// More is louder than a device can do well.
const MOST: u32 = 150;
const MOST_INPUT: u32 = 100;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let Some(sound) = here.computer.sound.clone() else {
        let text = here.say("The sound does not answer. It needs PipeWire or PulseAudio.");
        return missing(ui, here, &text);
    };
    let Sound { outputs, inputs, players, listeners } = sound;
    if outputs.is_empty() {
        let text = here.say("There is nothing to play on.");
        missing(ui, here, &text);
    } else {
        here.part(ui, to_say("Speakers"));
        card(ui, here, |ui, here| devices(ui, here, &outputs, [PLAY, LOUD], MOST, Source::Output));
    }
    if inputs.is_empty() {
        let text = here.say("There is no microphone.");
        missing(ui, here, &text);
    } else {
        here.part(ui, to_say("Microphone"));
        card(ui, here, |ui, here| devices(ui, here, &inputs, [HEAR, HEARS], MOST_INPUT, Source::Input));
    }
    if !listeners.is_empty() {
        let text = here.fill("Listens now: {programs}", &[("programs", &listeners.join(", "))]);
        here.note(ui, &text);
    }
    here.part(ui, to_say("Desktop"));
    card(ui, here, |ui, here| {
        switch(ui, here, EVENTS, to_say("For messages, the charger and another volume"), &SOUND_EVENTS);
    });
    if !players.is_empty() {
        let heading = here.say(PROGRAMS);
        here.heading(ui, &heading);
        card(ui, here, |ui, here| {
            for player in &players {
                let note = if player.title == player.name { "" } else { &player.title };
                ui.keyed(player.number, |ui| {
                    level(ui, here, &player.name, note, player.level, MOST_INPUT, &Source::Player(player.number));
                });
            }
        });
    }
}

fn devices(
    ui: &mut Ui,
    here: &mut Here,
    all: &[Device],
    names: [&'static str; 2],
    most: u32,
    source: impl Fn(String) -> Source,
) {
    let mut place = all.iter().position(|device| device.is_chosen).unwrap_or_default();
    let [name, loud] = names.map(|name| here.say(name));
    let known: Vec<String> = all.iter().map(|device| device.name.clone()).collect();
    row(ui, here, &name, "", |ui, here| {
        if one_of_said(ui, &name, &mut place, &known) {
            here.act(Act::Sound(SoundAct::Choose(source(all[place].id.clone()))));
        }
    });
    let device = &all[place];
    level(ui, here, &loud, "", device.level, most, &source(device.id.clone()));
}

fn level(ui: &mut Ui, here: &mut Here, name: &str, note: &str, level: Level, most: u32, source: &Source) {
    row(ui, here, name, note, |ui, here| {
        let (icon, tip): (Icon, _) = if level.is_silent {
            (icons::SPEAKER_MUTE, to_say("Turn the sound on"))
        } else {
            (icons::SPEAKER, to_say("Turn the sound off"))
        };
        let tip = here.say(tip);
        if ui.icon_button(icon).tooltip(ui, &tip).clicked {
            here.act(Act::Sound(SoundAct::Silent(source.clone(), !level.is_silent)));
        }
        if let Some(loud) = slider(ui, name, level.loud.into(), 0, most) {
            let loud = u16::try_from(loud).unwrap_or(u16::MAX);
            keep(here, source, loud);
            here.act(Act::Sound(SoundAct::Loud(source.clone(), loud)));
        }
        amount(ui, &percent(level.loud.into(), 100));
    });
}

/// Until the daemon has told it, or the slider would jump back.
fn keep(here: &mut Here, source: &Source, loud: u16) {
    let Some(sound) = &mut here.computer.sound else { return };
    let level = match source {
        Source::Output(id) => sound.outputs.iter_mut().find(|device| device.id == *id).map(|device| &mut device.level),
        Source::Input(id) => sound.inputs.iter_mut().find(|device| device.id == *id).map(|device| &mut device.level),
        Source::Player(number) => {
            sound.players.iter_mut().find(|player| player.number == *number).map(|player| &mut player.level)
        }
    };
    if let Some(level) = level {
        level.loud = loud;
    }
}
