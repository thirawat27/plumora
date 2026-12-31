//! Which program opens what.

use alovira::Ui;
use plumora_look::programs::{Role, choose};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, missing, one_of_said, row};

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

pub const FINDS: &[&str] = &[
    ROLES[0].1, ROLES[1].1, ROLES[2].1, ROLES[3].1, ROLES[4].1, ROLES[5].1, ROLES[6].1, ROLES[7].1, ROLES[8].1,
    ROLES[9].1,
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
        eprintln!("plumora-settings: the choice was not kept: {error}");
    }
}
