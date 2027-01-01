//! Programs that are opened together: the sets that somebody has kept.

use plumora_base::complain;
use plumora_look::link::Act;
use plumora_look::programs::Start;
use plumora_look::settings::{Kind, PROGRAM_SETS, ProgramSet, Sets, keep};
use plumora_look::surface::Window;
use plumora_look::words::to_say;
use plumora_look::{Desktop, start};

use crate::used::Used;

/// Those that bring back more than programs, and the panel with them.
pub const WORK: &str = to_say("Sets of work");

/// Of the windows that are seen here, a program that has one already does not open another.
pub fn open_set(name: &str, desktop: &mut Desktop, used: &mut Used) {
    let sets = desktop.settings.get(&PROGRAM_SETS);
    let Some(set) = sets.iter().find(|set| set.name == name) else { return };
    begin(set, &programs_of(&seen(desktop), desktop), desktop, used);
}

/// Starts the programs of a set that are not `here`, and gives their ids.
pub fn begin(set: &ProgramSet, here: &[String], desktop: &Desktop, used: &mut Used) -> Vec<String> {
    let mut all = Vec::new();
    for id in &set.programs {
        match desktop.programs.called(id) {
            Some(program) if here.contains(&program.id) => {}
            Some(program) => {
                start(program, &Start::default());
                used.add(&program.id);
                all.push(program.id.clone());
            }
            None => complain!("plumora-menu: {id} of the set {} is not installed any more", set.name),
        }
    }
    all
}

/// What is in a set, in a few words.
pub fn about(set: &ProgramSet, desktop: &Desktop) -> String {
    let names = set.programs.iter().filter_map(|id| Some(desktop.programs.called(id)?.name.clone()));
    let work = set.work.iter().flat_map(|work| {
        let paper = work.wallpaper.is_some().then(|| desktop.words.say("Wallpaper"));
        let quiet = work.quiet.unwrap_or_default().then(|| desktop.words.say("Do not disturb"));
        paper.into_iter().chain(quiet).map(str::to_string)
    });
    names.chain(work).collect::<Vec<_>>().join(" · ")
}

/// The windows of the workspaces that are on the screens now.
fn seen(desktop: &Desktop) -> Vec<Window> {
    let is_seen = |window: &&Window| {
        window.everywhere
            || desktop.spaces.iter().any(|space| {
                let screen = desktop.screens.iter().find(|screen| screen.id == space.screen);
                space.active && space.number == window.space && screen.is_none_or(|it| it.name == window.screen)
            })
    };
    desktop.windows.iter().filter(|window| !window.aside).filter(is_seen).cloned().collect()
}

/// The programs of these windows, each one once, as far as they are installed.
pub fn programs_of(windows: &[Window], desktop: &Desktop) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for program in windows.iter().filter_map(|window| desktop.programs.of_window(&window.program)) {
        if !all.contains(&program.id) {
            all.push(program.id.clone());
        }
    }
    all
}

pub fn keep_set(name: &str, programs: &[String], desktop: &mut Desktop) {
    if let Some(set) = ProgramSet::new(name, programs.iter().map(String::as_str)) {
        put(set, desktop);
    }
}

/// One with the same name goes for it.
pub fn put(set: ProgramSet, desktop: &mut Desktop) {
    let mut sets = desktop.settings.get(&PROGRAM_SETS);
    keep(&mut sets, set);
    write(&sets, desktop);
}

pub fn forget_set(name: &str, desktop: &mut Desktop) {
    let mut sets = desktop.settings.get(&PROGRAM_SETS);
    sets.retain(|set| set.name != name);
    write(&sets, desktop);
}

fn write(sets: &Vec<ProgramSet>, desktop: &mut Desktop) {
    if !desktop.act(Act::Set { name: PROGRAM_SETS.name.into(), word: Sets.write(sets).to_string() }) {
        complain!("plumora-menu: nothing can be changed without plumora-daemon");
    }
}
