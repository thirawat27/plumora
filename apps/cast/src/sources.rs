//! What can be shown, and how it is called.

use plumora_look::Desktop;
use plumora_look::link::{CastSource, Remembered};
use plumora_look::surface::CastOf;
use plumora_look::words::to_say;

/// Connectors that are only within a laptop.
const INSIDE: [&str; 3] = ["eDP", "LVDS", "DSI"];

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
            let words = &desktop.words;
            let at = desktop.screens.iter().position(|screen| screen.id == id).unwrap_or_default();
            let name = desktop.screens.get(at).map(|screen| screen.name.as_str()).unwrap_or_default();
            // The connector says little to people, but it tells several of them from each other.
            match name {
                _ if desktop.screens.len() == 1 => words.say("The whole screen").to_string(),
                name if INSIDE.iter().any(|inside| name.starts_with(inside)) => {
                    words.say("Screen of the laptop").to_string()
                }
                name => {
                    let number = (at + 1).to_string();
                    words.fill(to_say("Screen {number} ({name})"), &[("number", &number), ("name", name)])
                }
            }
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
