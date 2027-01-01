//! Pictures of the screen that come at once, by the word of a key such as `shift+print = ask shot screen`. They go through
//! this program, so that the session knows that somebody has pressed a key, and needs no yes.

use std::thread;

use plumora_base::complain;
use plumora_look::link::{ShotWanted, ShotWhat, ask_shot, own_session};

/// Says whether it was a word for it.
pub fn ask(what: &str) -> bool {
    let what = match what {
        "shot screen" => ShotWhat::Screen,
        "shot window" => ShotWhat::Window,
        _ => return false,
    };
    // Nobody waits for the picture here.
    thread::spawn(move || {
        let wanted = ShotWanted { what, ..ShotWanted::default() };
        let done = own_session().and_then(|place| ask_shot(&place, wanted).map_err(|error| error.to_string()));
        if let Err(error) = done {
            complain!("plumora-menu: there is no picture of the screen: {error}");
        }
    });
    true
}
