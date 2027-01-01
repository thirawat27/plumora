//! Which keys do what.

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::settings::{KEYS, Kind, PROGRAM_SETS};
use plumora_look::words::to_say;

use crate::here::{Asked, Here};
use crate::keys::{
    LET_GO, Lines, PLACES, SYSTEM, Usual, WINDOWS, can_be, give, is_usual, keys_of, shown, take_away, taken,
};
use crate::pages::{hands, shots};
use crate::rows::{amount, card, one_of_said, row};

const OWN: &str = to_say("Your own");
const PROGRAM: &str = to_say("Keys for a program");
const SETS: &str = to_say("Keys for a set");
const COMMAND: &str = to_say("Keys for a command");
const OF_WINDOWS: &str = to_say("Windows");
const OF_PLACES: &str = to_say("Workspaces and screens");
const OF_SYSTEM: &str = to_say("System");

pub const FINDS: &[&str] = &[
    to_say("Shortcuts"),
    hands::HAND,
    PROGRAM,
    SETS,
    COMMAND,
    WINDOWS[0].name,
    WINDOWS[3].name,
    WINDOWS[4].name,
    WINDOWS[8].name,
    WINDOWS[15].name,
    PLACES[0].name,
    PLACES[4].name,
    SYSTEM[0].name,
    SYSTEM[1].name,
    SYSTEM[2].name,
    SYSTEM[3].name,
    SYSTEM[5].name,
    SYSTEM[9].name,
    shots::FOLDER,
    shots::POINTER,
    shots::COPY,
    shots::VIDEOS_FOLDER,
    shots::SOUND,
    shots::MICROPHONE,
    shots::IN_VIDEOS,
    shots::RATE,
    shots::QUALITY,
    shots::SIZE,
    shots::FILES,
    shots::AFTER,
];

/// How the command of Plumora starts a program, whatever its file says.
const START: &str = "run plumora program ";
const RUN: &str = "run ";
/// How a key asks for a set.
const SET: &str = "ask sets ";

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let mut lines = here.desktop.settings.get(&KEYS);
    let before = lines.clone();
    let asked = here.computer.keys.clone();
    if let Some(Asked { does, keys: Some(keys) }) = asked {
        // They were pressed since the last picture.
        here.computer.keys = None;
        if keys != "escape" {
            if can_be(&keys) {
                here.computer.told = taken(&lines, &keys, &does).map(|name| (keys.clone(), name));
                set(&mut lines, &does, &keys);
            } else {
                here.computer.keys = Some(Asked { does, keys: None });
            }
        }
    }
    if let Some((keys, name)) = here.computer.told.clone() {
        let name = here.say(&name);
        let text = here.fill("{keys} did something else before: {name}", &[("keys", &shown(&keys)), ("name", &name)]);
        here.note(ui, &text);
        ui.space(8.0);
    }
    if here.computer.keys.is_none() {
        ui.keyed(hands::HAND, |ui| hands::draw(ui, here));
    }
    let heading = here.say(OWN);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| own(ui, here, &mut lines));
    for (heading, all) in [(OF_WINDOWS, WINDOWS), (OF_PLACES, PLACES), (OF_SYSTEM, SYSTEM)] {
        let heading = here.say(heading);
        here.heading(ui, &heading);
        card(ui, here, |ui, here| {
            for one in all {
                usual(ui, here, &mut lines, one);
            }
        });
    }
    ui.keyed("shots", |ui| shots::draw(ui, here));
    if lines != before {
        here.set_written(KEYS.name, KEYS.kind.write(&lines).to_string());
    }
}

fn set(lines: &mut Lines, does: &str, keys: &str) {
    match WINDOWS.iter().chain(PLACES).chain(SYSTEM).find(|one| one.does == does) {
        Some(one) => give(lines, one, keys),
        None => {
            let is_late = lines.iter().any(|(known, is)| is == does && known.ends_with(LET_GO));
            let keys = if is_late { format!("{keys}{LET_GO}") } else { keys.into() };
            lines.retain(|(known, is)| *known != keys && is != does);
            lines.push((keys, does.into()));
        }
    }
}

fn usual(ui: &mut Ui, here: &mut Here, lines: &mut Lines, one: &Usual) {
    let name = here.say(one.name);
    let now = keys_of(lines, one).map(str::to_string);
    ui.keyed(one.does, |ui| {
        row(ui, here, &name, "", |ui, here| {
            if now.as_deref().unwrap_or_default() != one.keys {
                let tip = here.say("Back to the usual");
                if ui.icon_button(Icon::Undo).tooltip(ui, &tip).clicked {
                    if one.keys.is_empty() {
                        take_away(lines, one)
                    } else {
                        give(lines, one, one.keys)
                    }
                    here.computer.told = None;
                }
            }
            if now.is_some() {
                let tip = here.say("Take the keys away");
                if ui.icon_button(Icon::Close).tooltip(ui, &tip).clicked {
                    take_away(lines, one);
                }
            }
            press(ui, here, one.does, now.as_deref());
        });
    });
}

/// Shows the keys, and hears new ones after a click.
fn press(ui: &mut Ui, here: &mut Here, does: &str, now: Option<&str>) {
    let is_asked = here.computer.keys.as_ref().is_some_and(|asked| asked.does == does);
    if is_asked {
        let text = here.say("Press the keys");
        amount(ui, &text);
        let cancel = here.say("Cancel");
        if ui.button(&*cancel).clicked {
            here.computer.keys = None;
        }
    } else {
        let text = now.map_or_else(|| "—".to_string(), shown);
        let tip = here.say("Choose other keys");
        if ui.button(&*text).tooltip(ui, &tip).clicked {
            here.computer.told = None;
            here.computer.keys = Some(Asked { does: does.into(), keys: None });
        }
    }
}

fn own(ui: &mut Ui, here: &mut Here, lines: &mut Lines) {
    let (mut gone, mut turned) = (None, None);
    let when = ["When pressed", "When let go"].map(|text| here.say(text));
    let is_own = |does: &str| (does.starts_with(RUN) || does.starts_with(SET)) && !is_usual(does);
    let mine: Vec<_> = lines.iter().enumerate().filter(|(_, (_, does))| is_own(does)).collect();
    for (place, (keys, does)) in mine {
        let program = does.strip_prefix(START).and_then(|id| here.desktop.programs.called(id));
        let rest = does.strip_prefix(SET).or(does.strip_prefix(RUN)).unwrap_or(does);
        let name = program.map_or_else(|| rest.to_string(), |program| program.name.clone());
        ui.keyed(("own", does), |ui| {
            row(ui, here, &name, "", |ui, here| {
                let tip = here.say("Remove");
                if ui.icon_button(Icon::Trash).tooltip(ui, &tip).clicked {
                    gone = Some(place);
                }
                let mut is_late = usize::from(keys.ends_with(LET_GO));
                if one_of_said(ui, &name, &mut is_late, &when) {
                    turned = Some(place);
                }
                press(ui, here, does, Some(keys.trim_end_matches(LET_GO)));
            });
        });
    }
    if let Some(place) = gone {
        lines.remove(place);
    }
    if let Some((keys, _)) = turned.and_then(|place| lines.get_mut(place)) {
        *keys = keys.strip_suffix(LET_GO).map_or_else(|| format!("{keys}{LET_GO}"), str::to_string);
    }
    let waits = here.computer.keys.clone().filter(|asked| lines.iter().all(|(_, does)| *does != asked.does));
    let new = |start: &str, but: Option<&str>| {
        let does = waits.as_ref().map(|asked| asked.does.as_str())?;
        let is_it = is_own(does) && does.starts_with(start) && but.is_none_or(|but| !does.starts_with(but));
        is_it.then(|| does.to_string())
    };

    let name = here.say(PROGRAM);
    row(ui, here, &name, "", |ui, here| {
        if let Some(does) = new(START, None) {
            return press(ui, here, &does, None);
        }
        let mut all: Vec<(String, String)> = here
            .desktop
            .programs
            .all()
            .iter()
            .filter(|program| program.is_for_people)
            .map(|program| (program.name.clone(), program.id.clone()))
            .collect();
        all.sort_by_key(|(name, _)| name.to_lowercase());
        let names: Vec<String> = all.iter().map(|(name, _)| name.clone()).collect();
        let mut place = usize::MAX;
        if one_of_said(ui, &name, &mut place, &names)
            && let Some((_, id)) = all.get(place)
        {
            here.computer.keys = Some(Asked { does: format!("{START}{id}"), keys: None });
        }
    });
    let sets: Vec<String> = here.desktop.settings.get(&PROGRAM_SETS).into_iter().map(|set| set.name).collect();
    let waits_for_set = new(SET, None);
    if !sets.is_empty() || waits_for_set.is_some() {
        let name = here.say(SETS);
        row(ui, here, &name, "", |ui, here| {
            if let Some(does) = waits_for_set {
                return press(ui, here, &does, None);
            }
            let mut place = usize::MAX;
            if one_of_said(ui, &name, &mut place, &sets)
                && let Some(set) = sets.get(place)
            {
                here.computer.keys = Some(Asked { does: format!("{SET}{set}"), keys: None });
            }
        });
    }
    let name = here.say(COMMAND);
    let id = ui.name("command");
    let mut typed: String = ui.ctx.get(id);
    row(ui, here, &name, "", |ui, here| {
        if let Some(does) = new(RUN, Some(START)) {
            return press(ui, here, &does, None);
        }
        let field = ui.add(TextField::new(name.as_str(), &mut typed).width(200.0));
        let choose = here.say("Choose keys");
        if (field.submitted(ui) || ui.button(&*choose).clicked) && !typed.trim().is_empty() {
            here.computer.keys = Some(Asked { does: format!("{RUN}{}", typed.trim()), keys: None });
            typed.clear();
        }
    });
    ui.ctx.set(id, typed);
}
