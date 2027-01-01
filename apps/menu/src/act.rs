//! What happens when something in the menu is chosen, and the menu of a program in it.

use std::path::Path;

use plumora_base::complain;
use plumora_look::link::{Act, WorkAct};
use plumora_look::programs::{Edit, Folders, Program, Start, open, other_card};
use plumora_look::settings::{ALARMS, Alarms, BAR_PROGRAMS, Kind, MENU_FAVORITES, Names, Setting, keep_alarm};
use plumora_look::surface::{WindowId, Wish};
use plumora_look::{Desktop, Item, OTHER_CARD, open_folder, open_settings, start};

use crate::entries::{Entry, What};
use crate::sets::{forget_set, open_set};
use crate::shortcuts;
use crate::used::Used;

/// What the menu of something in the start menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Choose(What),
    Close(WindowId),
    /// An answer, or where a file is.
    Copy(String),
    Start {
        program: String,
        action: Option<String>,
    },
    /// The program, with the graphics card that it would not use otherwise.
    OnOtherCard(String),
    /// Whether it is among the favorites, or on the bar.
    Favorite(String, bool),
    OnBar(String, bool),
    OnDesktop(String, bool),
    /// Takes it out of the menu. The settings can bring it back.
    Hide(String),
    /// A set of programs.
    Forget(String),
}

pub fn choose(what: &What, desktop: &mut Desktop, used: &mut Used) {
    let done = match what {
        What::Program(id) => {
            start_program(id, None, desktop, used);
            Ok(())
        }
        What::Window(window) => {
            desktop.wish(*window, Wish::Use);
            Ok(())
        }
        What::Set(name) => {
            open_set(name, desktop, used);
            Ok(())
        }
        What::Page(name) => open_settings(name),
        What::Folder(path) => open_folder(path, &desktop.programs),
        What::File(path) => open(path),
        What::Timer(does) => {
            if !desktop.act(Act::Timer(does.clone())) {
                complain!("plumora-menu: there are no timers without plumora-daemon");
            }
            Ok(())
        }
        What::Alarm(does) => {
            if !desktop.act(Act::Alarm(does.clone())) {
                complain!("plumora-menu: there are no alarms without plumora-daemon");
            }
            Ok(())
        }
        What::Dated(alarm) => {
            let mut all = desktop.settings.get(&ALARMS);
            let has_room = keep_alarm(&mut all, alarm.clone());
            let set = Act::Set { name: ALARMS.name.into(), word: Alarms.write(&all).to_string() };
            if !has_room {
                complain!("plumora-menu: there are too many alarms");
            } else if !desktop.act(set) {
                complain!("plumora-menu: there are no alarms without plumora-daemon");
            }
            Ok(())
        }
        What::Act(does) => {
            if !desktop.act(Act::clone(does)) {
                complain!("plumora-menu: this cannot be done without plumora-daemon");
            }
            Ok(())
        }
        // Whoever draws does these.
        What::Copy(_) | What::Leave(_) | What::Work(_) | What::Reopen(_) => Ok(()),
    };
    if let Err(error) = done {
        complain!("plumora-menu: {error}");
    }
}

fn installed<'a>(id: &str, desktop: &'a Desktop) -> Option<&'a Program> {
    desktop.programs.all().iter().find(|program| program.id == id)
}

fn start_program(id: &str, action: Option<&str>, desktop: &Desktop, used: &mut Used) {
    if let Some(program) = installed(id, desktop) {
        start(program, &Start { action, ..Start::default() });
        used.add(id);
    }
}

/// Whether a list of programs has this one, also by a word such as `browser`.
fn has(setting: &Setting<Names>, id: &str, desktop: &Desktop) -> bool {
    desktop.settings.get(setting).iter().any(|name| is_it(name, id, desktop))
}

fn is_it(name: &str, id: &str, desktop: &Desktop) -> bool {
    desktop.programs.called(name).is_some_and(|program| program.id == id)
}

pub fn items(entry: &Entry, desktop: &Desktop) -> Vec<Item<Does>> {
    let words = &desktop.words;
    let open = |what: &What| Item::choice(words.say("Open"), Does::Choose(what.clone()));
    let copy = |path: &Path| Item::choice(words.say("Copy where it is"), Does::Copy(path.display().to_string()));
    let what = &entry.what;
    match what {
        What::Program(id) => of_program(id, desktop),
        What::Window(window) => vec![
            Item::choice(entry.title.clone(), Does::Choose(what.clone())),
            Item::Line,
            Item::choice(words.say("Close the window"), Does::Close(*window)),
        ],
        What::Page(_) => vec![open(what)],
        What::Set(name) => {
            let forget = Item::choice(words.say("Forget this set"), Does::Forget(name.clone()));
            vec![open(what), Item::Line, forget]
        }
        What::Work(WorkAct::Switch(name)) => vec![
            Item::choice(words.say("Switch to it"), Does::Choose(what.clone())),
            Item::choice(words.say("Only open its programs"), Does::Choose(What::Set(name.clone()))),
            Item::Line,
            Item::choice(words.say("Forget this set"), Does::Forget(name.clone())),
        ],
        What::Work(_) => vec![open(what)],
        What::Folder(path) => vec![open(what), Item::Line, copy(path)],
        What::File(path) => {
            let mut all = vec![open(what)];
            if let Some(folder) = path.parent() {
                let folder = Does::Choose(What::Folder(folder.to_path_buf()));
                all.push(Item::choice(words.say("Open the folder it is in"), folder));
            }
            all.extend([Item::Line, copy(path)]);
            all
        }
        What::Leave(_) | What::Reopen(_) | What::Timer(_) | What::Alarm(_) | What::Dated(_) | What::Act(_) => {
            vec![Item::choice(entry.title.clone(), Does::Choose(what.clone()))]
        }
        What::Copy(text) => vec![Item::choice(words.say("Copy"), Does::Copy(text.clone()))],
    }
}

fn of_program(id: &str, desktop: &Desktop) -> Vec<Item<Does>> {
    let Some(program) = installed(id, desktop) else { return Vec::new() };
    let words = &desktop.words;
    let start = |action| Does::Start { program: id.to_string(), action };
    let mut all = vec![Item::choice(program.name.clone(), start(None))];
    all.extend(program.actions.iter().map(|action| Item::choice(action.name.clone(), start(Some(action.id.clone())))));
    if other_card().is_some() {
        all.push(Item::choice(words.say(OTHER_CARD), Does::OnOtherCard(id.to_string())));
    }
    all.push(Item::Line);
    let is_favorite = has(&MENU_FAVORITES, id, desktop);
    let text = if is_favorite { words.say("Remove from the favorites") } else { words.say("Add to the favorites") };
    all.push(Item::choice(text, Does::Favorite(id.to_string(), !is_favorite)));
    let is_on_bar = has(&BAR_PROGRAMS, id, desktop);
    let text = if is_on_bar { words.say("Remove from the bar") } else { words.say("Keep on the bar") };
    all.push(Item::choice(text, Does::OnBar(id.to_string(), !is_on_bar)));
    if let Some(is) = shortcuts::is_there(id) {
        let text = if is { words.say("Remove from the desktop") } else { words.say("Put on the desktop") };
        all.push(Item::choice(text, Does::OnDesktop(id.to_string(), !is)));
    }
    all.push(Item::choice(words.say("Hide in the start menu"), Does::Hide(id.to_string())));
    all
}

/// Says whether the menu has done its work. A text has to be copied by whoever draws.
pub fn act(does: Does, desktop: &mut Desktop, used: &mut Used) -> bool {
    match does {
        Does::Choose(what) => {
            choose(&what, desktop, used);
            true
        }
        Does::Close(window) => {
            desktop.wish(window, Wish::Close);
            false
        }
        Does::Copy(_) => true,
        Does::Start { program, action } => {
            start_program(&program, action.as_deref(), desktop, used);
            true
        }
        Does::OnOtherCard(id) => {
            if let Some(program) = installed(&id, desktop) {
                start(program, &Start { on_other_card: true, ..Start::default() });
                used.add(&id);
            }
            true
        }
        Does::Favorite(id, is) => {
            set(&MENU_FAVORITES, &id, is, desktop);
            false
        }
        Does::OnBar(id, is) => {
            set(&BAR_PROGRAMS, &id, is, desktop);
            false
        }
        Does::OnDesktop(id, is) => {
            if let Some(program) = installed(&id, desktop) {
                shortcuts::set(program, is);
            }
            false
        }
        Does::Forget(name) => {
            forget_set(&name, desktop);
            false
        }
        Does::Hide(id) => {
            hide(&id, desktop);
            false
        }
    }
}

fn hide(id: &str, desktop: &Desktop) {
    let Some(program) = installed(id, desktop) else { return };
    let languages = desktop.words.language().names();
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let to = Edit { is_shown: false, ..program.edit() };
    if let Err(error) = program.change(&Folders::of_session(), &languages, &to) {
        complain!("plumora-menu: {id} stays in the menu: {error}");
    }
}

fn set(setting: &Setting<Names>, id: &str, is: bool, desktop: &mut Desktop) {
    let mut names = desktop.settings.get(setting);
    names.retain(|name| !is_it(name, id, desktop));
    if is {
        names.push(id.to_string());
    }
    if !desktop.act(Act::Set { name: setting.name.into(), word: names.join(",") }) {
        complain!("plumora-menu: nothing can be changed without plumora-daemon");
    }
}
