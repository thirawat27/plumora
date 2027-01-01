//! Videos of the screen.

use std::io::Write;
use std::path::{Path, absolute};

use plumora_link::{
    Act, CastAct, CastAsked, CastKind, CastTold, CastWanted, CastWish, State, Talk, Topic, VideoWanted, VideoWhat,
};
use plumora_settings::{Named, VIDEO_AFTER, VIDEO_FILES, VIDEO_QUALITY, VIDEO_RATE, VIDEO_SIZE};

use crate::failure::Failure;

pub fn take(out: &mut impl Write, words: &[&str]) -> Result<(), Failure> {
    // The same key begins it and ends it.
    if words == ["stop"] || words.is_empty() {
        let was_there = stop()?;
        if was_there || !words.is_empty() {
            return if was_there { Ok(()) } else { Err(Failure::Failed("no video is made now".into())) };
        }
    }
    let wanted = CastWanted { video: Some(read(words)?), ..CastWanted::default() };
    let place = plumora_link::own_session().map_err(Failure::Failed)?;
    let failed = |error: &dyn std::fmt::Display| Failure::Failed(format!("there is no video: {error}"));
    let mut hears = CastAsked::new(&place, wanted).and_then(|asked| asked.hears()).map_err(|error| failed(&error))?;
    loop {
        match hears.hear().map_err(|error| failed(&error))? {
            CastTold::Saved(file) => return Ok(writeln!(out, "{}", file.display())?),
            CastTold::Left => return Err(Failure::Failed("nobody wanted it any more".into())),
            CastTold::Failed(why) => return Err(failed(&why)),
            CastTold::Began(_) | CastTold::Size { .. } => {}
        }
    }
}

fn read(words: &[&str]) -> Result<VideoWanted, Failure> {
    let wrong = |why: &str| Failure::Asked(format!("{why}: `plumora --help` shows what `plumora record` can do"));
    let (mut wanted, mut has_what) = (VideoWanted::default(), false);
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match *word {
            "screen" | "window" => {
                if std::mem::replace(&mut has_what, true) {
                    return Err(wrong("either the screen or the window"));
                }
                wanted.what = if *word == "screen" { VideoWhat::Screen } else { VideoWhat::Window };
            }
            "--silent" => wanted.sound = Some(false),
            "--sound" => wanted.sound = Some(true),
            "--microphone" => wanted.microphone = Some(true),
            "--fps" | "--quality" | "--size" | "--kind" | "--after" => {
                let value = words.next().ok_or_else(|| wrong(&format!("{word} needs a value")))?;
                let name = match *word {
                    "--fps" => &VIDEO_RATE as &dyn Named,
                    "--quality" => &VIDEO_QUALITY,
                    "--size" => &VIDEO_SIZE,
                    "--kind" => &VIDEO_FILES,
                    _ => &VIDEO_AFTER,
                };
                if name.typed(value).is_none() {
                    return Err(Failure::Asked(format!("{word} has to be {}", name.allowed())));
                }
                wanted.more.push((name.name().to_string(), value.to_string()));
            }
            "--save" => {
                let file = words.next().filter(|file| !file.is_empty()).ok_or_else(|| wrong("--save needs a file"))?;
                let file = absolute(Path::new(file))?;
                if file.symlink_metadata().is_ok() {
                    return Err(Failure::Failed(format!("{} is there already", file.display())));
                }
                wanted.file = Some(file);
            }
            word => return Err(wrong(&format!("there is no `{word}`"))),
        }
    }
    Ok(wanted)
}

/// Ends all videos. Says whether there was one.
fn stop() -> Result<bool, Failure> {
    let failed = |error: std::io::Error| Failure::Failed(format!("the daemon does not answer: {error}"));
    let place = plumora_link::socket().map_err(Failure::Failed)?;
    let mut talk = Talk::begin(&place).map_err(failed)?;
    talk.follow(&[Topic::Casts]).map_err(failed)?;
    let State::Casts(all) = talk.state().map_err(failed)? else { return Ok(false) };
    let mut was_there = false;
    for cast in all.iter().filter(|cast| cast.kind == CastKind::Video) {
        talk.act(Act::Cast(CastAct { number: Some(cast.number), does: CastWish::End })).map_err(failed)?;
        was_there = true;
    }
    Ok(was_there)
}
