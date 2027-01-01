//! What can be shown, and how it is called.

use plumora_look::Desktop;
use plumora_look::link::{CastSource, Remembered};
use plumora_look::surface::CastOf;

/// How a program that wants something is called. The portal does not know all that are not in a container.
pub fn called<'a>(desktop: &'a Desktop, who: &'a str) -> &'a str {
    match desktop.programs.called(who) {
        Some(program) => program.name.as_str(),
        None if who.is_empty() => desktop.words.say("A program"),
        None => who,
    }
}

/// For people.
pub fn name_of(desktop: &Desktop, of: CastOf) -> String {
    match of {
        CastOf::Screen(id) => {
            desktop.screens.iter().find(|screen| screen.id == id).map(|screen| screen.name.clone()).unwrap_or_default()
        }
        CastOf::Window(id) => {
            let window = desktop.windows.iter().find(|window| window.id == id);
            window.map(|window| window.title.clone()).unwrap_or_default()
        }
    }
}

/// So that it is known again.
pub fn source_of(desktop: &Desktop, of: CastOf) -> Option<CastSource> {
    match of {
        CastOf::Screen(id) => {
            let screen = desktop.screens.iter().find(|screen| screen.id == id)?;
            Some(CastSource::Screen(screen.name.clone()))
        }
        CastOf::Window(id) => {
            let window = desktop.windows.iter().find(|window| window.id == id)?;
            Some(CastSource::Window { program: window.program.clone(), title: window.title.clone() })
        }
    }
}

/// All that was allowed before. Nothing if one of them is not there: then somebody has to choose again.
pub fn again(desktop: &Desktop, remembered: &Remembered) -> Option<Vec<CastOf>> {
    let mut all = Vec::new();
    for source in &remembered.all {
        let of = match source {
            CastSource::Screen(name) => {
                CastOf::Screen(desktop.screens.iter().find(|screen| screen.name == *name).map(|screen| screen.id)?)
            }
            // Another window of the same program may have something in it that nobody wants to show.
            CastSource::Window { program, title } => {
                let is = |it: &&plumora_look::surface::Window| it.program == *program && it.title == *title;
                CastOf::Window(desktop.windows.iter().find(is).map(|window| window.id)?)
            }
        };
        if !all.contains(&of) {
            all.push(of);
        }
    }
    Some(all)
}
