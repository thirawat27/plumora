//! The programs that are always on the bar, and the menu of each program.

use plumora_base::complain;
use plumora_look::link::Act;
use plumora_look::programs::{Program, Start, other_card};
use plumora_look::settings::BAR_PROGRAMS;
use plumora_look::surface::{Window, WindowId, Wish};
use plumora_look::{Desktop, Item, OTHER_CARD, Picture, picture, start};

pub const LOGO: Picture = picture!("logo", "plumora");
pub const OVERVIEW: Picture = picture!("icons", "overview");
pub const DESKTOP: Picture = picture!("icons", "folder-desktop");

/// The ids of those that are always there, as far as they are installed.
pub fn chosen(desktop: &Desktop) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for name in desktop.settings.get(&BAR_PROGRAMS) {
        if let Some(program) = desktop.programs.called(&name).filter(|program| !all.contains(&program.id)) {
            all.push(program.id.clone());
        }
    }
    all
}

/// What stands for the program of a window on the bar: its id, or else what the window says.
pub fn of(window: &Window, desktop: &Desktop) -> String {
    desktop.programs.of_window(&window.program).map_or_else(|| window.program.clone(), |program| program.id.clone())
}

/// By what `of` or `chosen` have said.
pub fn installed<'a>(name: &str, desktop: &'a Desktop) -> Option<&'a Program> {
    desktop.programs.all().iter().find(|program| program.id == name)
}

/// What the menu of a program does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Start { program: String, action: Option<String> },
    OnOtherCard(String),
    Keep(String),
    Forget(String),
    Close(Vec<WindowId>),
}

/// The menu of a button with these windows.
pub fn menu(name: &str, windows: &[WindowId], desktop: &Desktop) -> Vec<Item<Does>> {
    let words = &desktop.words;
    let mut groups: Vec<Vec<Item<Does>>> = Vec::new();
    if let Some(program) = installed(name, desktop) {
        let own = |action| Does::Start { program: program.id.clone(), action };
        let mut starts = vec![Item::choice(program.name.clone(), own(None))];
        starts.extend(program.actions.iter().map(|it| Item::choice(it.name.clone(), own(Some(it.id.clone())))));
        if other_card().is_some() {
            starts.push(Item::choice(words.say(OTHER_CARD), Does::OnOtherCard(program.id.clone())));
        }
        groups.push(starts);
        let is_kept = chosen(desktop).contains(&program.id);
        groups.push(vec![if is_kept {
            Item::choice(words.say("Remove from the bar"), Does::Forget(program.id.clone()))
        } else {
            Item::choice(words.say("Keep on the bar"), Does::Keep(program.id.clone()))
        }]);
    }
    match windows.len() {
        0 => {}
        1 => groups.push(vec![Item::choice(words.say("Close the window"), Does::Close(windows.to_vec()))]),
        _ => groups.push(vec![Item::choice(words.say("Close all windows"), Does::Close(windows.to_vec()))]),
    }
    let mut all = Vec::new();
    for group in groups {
        if !all.is_empty() {
            all.push(Item::Line);
        }
        all.extend(group);
    }
    all
}

pub fn act(does: Does, desktop: &mut Desktop) {
    match does {
        Does::Start { program, action } => {
            if let Some(program) = installed(&program, desktop) {
                start(program, &Start { action: action.as_deref(), ..Start::default() });
            }
        }
        Does::OnOtherCard(id) => {
            if let Some(program) = installed(&id, desktop) {
                start(program, &Start { on_other_card: true, ..Start::default() });
            }
        }
        Does::Keep(id) => {
            let mut names = desktop.settings.get(&BAR_PROGRAMS);
            names.push(id);
            set(&names, desktop);
        }
        Does::Forget(id) => {
            let is_other = |name: &String| desktop.programs.called(name).is_none_or(|program| program.id != id);
            let names: Vec<String> = desktop.settings.get(&BAR_PROGRAMS).into_iter().filter(is_other).collect();
            set(&names, desktop);
        }
        Does::Close(windows) => {
            for window in windows {
                desktop.wish(window, Wish::Close);
            }
        }
    }
}

/// Brings those that are always there into this order.
pub fn arrange(order: &[String], desktop: &mut Desktop) {
    let place = |name: &String| {
        let id = desktop.programs.called(name).map(|program| &program.id);
        order.iter().position(|it| Some(it) == id)
    };
    let names = desktop.settings.get(&BAR_PROGRAMS);
    let mut moved: Vec<(usize, String)> = names.iter().filter_map(|name| Some((place(name)?, name.clone()))).collect();
    moved.sort();
    let mut moved = moved.into_iter().map(|(_, name)| name);
    // One that is not installed stays where it is, for when it comes back.
    let names: Vec<String> =
        names.iter().map(|name| place(name).and_then(|_| moved.next()).unwrap_or(name.clone())).collect();
    set(&names, desktop);
}

fn set(names: &[String], desktop: &mut Desktop) {
    if !desktop.act(Act::Set { name: BAR_PROGRAMS.name.into(), word: names.join(",") }) {
        complain!("plumora-bar: nothing can be changed without plumora-daemon");
    }
}
