//! From the wish to the end: somebody allows it and chooses what, and then it goes on until somebody ends it.

use plumora_look::link::{CastSays, CastTold, CastWanted, VideoWanted, VideoWhat};
use plumora_look::settings::{VIDEO_MICROPHONE, VIDEO_POINTER, VIDEO_SOUND};
use plumora_look::surface::CastOf;

use crate::choose::Asks;
use crate::chosen::Chosen;
use crate::details::Details;
use crate::sources::again;
use crate::work::Work;
use crate::{live, video};

/// Returns what whoever asked hears last.
pub fn run(wanted: CastWanted, says: CastSays) -> Result<CastTold, String> {
    let work = Work::new(wanted, says)?;
    match work.wanted.video.clone() {
        Some(wanted) => record(work, &wanted),
        None => show(work),
    }
}

fn show(mut work: Work) -> Result<CastTold, String> {
    let known = work.wanted.remembered.as_ref().and_then(|it| Some((again(&work.desktop, it)?, it.uses)));
    let chosen = match known {
        Some((all, uses)) => {
            Some(Chosen { all, uses, remembers: true, pointer: work.wanted.pointer, ..Chosen::default() })
        }
        None => work.choose(Asks::Show)?,
    };
    match chosen {
        Some(chosen) => live::go_on(work, &chosen),
        None => Ok(CastTold::Left),
    }
}

fn record(mut work: Work, wanted: &VideoWanted) -> Result<CastTold, String> {
    (work.wanted.screens, work.wanted.windows, work.wanted.many) = (true, true, false);
    for (name, value) in &wanted.more {
        work.desktop.settings.set_typed(name, value)?;
    }
    let get = &work.desktop.settings;
    let mut chosen = Chosen {
        sound: wanted.sound.unwrap_or_else(|| get.get(&VIDEO_SOUND)),
        microphone: wanted.microphone.unwrap_or_else(|| get.get(&VIDEO_MICROPHONE)),
        pointer: get.get(&VIDEO_POINTER),
        details: Details::of(get),
        ..Chosen::default()
    };
    let mut part = None;
    match &wanted.what {
        VideoWhat::Choose => match work.choose(Asks::Video)? {
            Some(all) => chosen = all,
            None => return Ok(CastTold::Left),
        },
        VideoWhat::Screen => chosen.all = vec![CastOf::Screen(work.screen()?)],
        VideoWhat::Window => {
            let used = work.desktop.windows.iter().find(|window| window.active);
            chosen.all = vec![CastOf::Window(used.ok_or("no window is used now")?.id)];
        }
        VideoWhat::Part(name, of) => {
            let screen = work.desktop.screens.iter().find(|screen| screen.name == *name);
            chosen.all = vec![CastOf::Screen(screen.ok_or("the screen has gone")?.id)];
            part = Some(*of);
        }
    }
    // What another program wants at once needs a yes.
    if wanted.what != VideoWhat::Choose && work.wanted.who.is_some() {
        return match work.choose(Asks::Video)? {
            Some(chosen) => video::record(work, &chosen, None, wanted.file.as_deref()),
            None => Ok(CastTold::Left),
        };
    }
    video::record(work, &chosen, part, wanted.file.as_deref())
}
