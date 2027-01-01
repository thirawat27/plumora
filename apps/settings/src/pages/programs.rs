//! Which program opens what.

use alovira::{TextField, Ui};
use plumora_base::complain;
use plumora_look::programs::{Kind, Role, choose, choose_kind};
use plumora_look::words::to_say;

use super::{entries, folders, sets};
use crate::here::Here;
use crate::rows::{at_start, card, missing, one_of_said, row};

const ROLES: [(Role, &str); 10] = [
    (Role::Browser, to_say("Web")),
    (Role::Mail, to_say("Mail")),
    (Role::Files, to_say("Files and folders")),
    (Role::Editor, to_say("Texts")),
    (Role::Documents, to_say("PDF")),
    (Role::Pictures, to_say("Pictures")),
    (Role::Music, to_say("Music")),
    (Role::Videos, to_say("Videos")),
    (Role::Terminal, to_say("Terminal")),
    (Role::Store, to_say("Store")),
];

const KINDS: &str = to_say("Kinds of files");
/// More are found with more letters.
const MOST: usize = 20;

pub const FINDS: &[&str] = &[
    ROLES[0].1,
    ROLES[1].1,
    ROLES[2].1,
    ROLES[3].1,
    ROLES[4].1,
    ROLES[5].1,
    ROLES[6].1,
    ROLES[7].1,
    ROLES[8].1,
    ROLES[9].1,
    sets::TITLE,
    sets::WORK,
    KINDS,
    folders::TITLE,
    entries::TITLE,
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let known: Vec<_> = ROLES
        .into_iter()
        .map(|(role, name)| {
            let programs = here.desktop.programs.for_role(role);
            let now = here.desktop.programs.of_role(role).map(|program| program.id.clone());
            let programs: Vec<_> = programs.into_iter().map(|it| (it.id.clone(), it.name.clone())).collect();
            (role, name, now, programs)
        })
        .filter(|(.., programs)| !programs.is_empty())
        .collect();
    if known.is_empty() {
        let text = here.say("No programs are installed that could be chosen.");
        return missing(ui, here, &text);
    }
    let mut failed = None;
    card(ui, here, |ui, here| {
        for (role, name, now, programs) in &known {
            let name = here.say(name);
            let names: Vec<String> = programs.iter().map(|(_, name)| name.clone()).collect();
            let mut place = programs.iter().position(|(id, _)| Some(id) == now.as_ref()).unwrap_or(usize::MAX);
            row(ui, here, &name, "", |ui, _| {
                if one_of_said(ui, &name, &mut place, &names)
                    && let Some((id, _)) = programs.get(place)
                {
                    failed = choose(*role, id).err();
                }
            });
        }
    });
    if let Some(error) = failed {
        complain!("plumora-settings: the choice was not kept: {error}");
    }
    sets::draw(ui, here);
    kinds(ui, here);
    folders::draw(ui, here);
    entries::draw(ui, here);
}

/// Each kind of files on its own. There are hundreds, so that somebody has to look for one.
fn kinds(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(KINDS);
    here.heading(ui, &heading);
    let hint = here.say("Look for one, such as png");
    let mut wanted = std::mem::take(&mut here.computer.wanted_kind);
    at_start(ui, here, &hint, |ui, _| ui.add(TextField::new(hint.as_str(), &mut wanted).search().width(280.0)));
    let sought = wanted.trim().trim_start_matches('.').to_lowercase();
    here.computer.wanted_kind = wanted;
    if sought.is_empty() {
        return;
    }
    ui.space(8.0);
    let all = here.computer.kinds.take().unwrap_or_else(|| here.desktop.programs.kinds());
    let mut found: Vec<&Kind> = all.iter().filter(|kind| is_sought(kind, &sought)).collect();
    // The ending itself says most.
    found.sort_by_key(|kind| !kind.endings.contains(&sought));
    card(ui, here, |ui, here| {
        if found.is_empty() {
            let text = here.say("No program opens such files.");
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        }
        for kind in found.into_iter().take(MOST) {
            ui.keyed(&kind.id, |ui| one(ui, here, kind));
        }
    });
    here.computer.kinds = Some(all);
}

fn is_sought(kind: &Kind, sought: &str) -> bool {
    let has = |text: &str| text.to_lowercase().contains(sought);
    has(&kind.name) || has(&kind.id) || kind.endings.iter().any(|ending| ending.to_lowercase().starts_with(sought))
}

fn one(ui: &mut Ui, here: &mut Here, kind: &Kind) {
    let all = here.desktop.programs.all();
    let can = all.iter().filter(|program| program.is_for_people && program.opens.contains(&kind.id));
    let (ids, names): (Vec<_>, Vec<_>) = can.map(|program| (program.id.clone(), program.name.clone())).unzip();
    let now = here.desktop.programs.of_kind(&kind.id).map(|program| &program.id);
    let mut place = ids.iter().position(|id| Some(id) == now).unwrap_or(usize::MAX);
    let endings: String = kind.endings.iter().map(|ending| format!(".{ending} · ")).collect();
    row(ui, here, &kind.name, &format!("{endings}{}", kind.id), |ui, _| {
        if one_of_said(ui, &kind.name, &mut place, &names)
            && let Err(error) = choose_kind(&kind.id, &ids[place])
        {
            complain!("plumora-settings: the choice was not kept: {error}");
        }
    });
}
