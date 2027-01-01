//! Pictures of the screen, colors from it, and drawing on it.

use std::io::Write;
use std::path::{Path, absolute};

use plumora_link::{ShotDone, ShotTo, ShotWanted, ShotWhat, ask_shot};

use crate::failure::Failure;

/// Longer than anybody waits for it.
const LATEST: u32 = 60;

pub fn take(out: &mut impl Write, words: &[&str]) -> Result<(), Failure> {
    ask(out, read(words)?)
}

pub fn color(out: &mut impl Write) -> Result<(), Failure> {
    ask(out, ShotWanted { what: ShotWhat::Color, ..ShotWanted::default() })
}

/// Until somebody ends it, here or with the same again.
pub fn draw() -> Result<(), Failure> {
    let place = plumora_link::own_session().map_err(Failure::Failed)?;
    let wanted = ShotWanted { what: ShotWhat::Draw, ..ShotWanted::default() };
    let done = ask_shot(&place, wanted);
    done.map(drop).map_err(|error| Failure::Failed(format!("nobody can draw on the screen: {error}")))
}

fn read(words: &[&str]) -> Result<ShotWanted, Failure> {
    let mut wanted = ShotWanted::default();
    let mut words = words.iter();
    let wrong = |why: &str| Failure::Asked(format!("{why}: `plumora --help` shows what `plumora shot` can do"));
    let (mut has_what, mut has_way) = (false, false);
    while let Some(word) = words.next() {
        let what = match *word {
            "area" => Some(ShotWhat::Choose),
            "screen" => Some(ShotWhat::Screen),
            "window" => Some(ShotWhat::Window),
            _ => None,
        };
        if let Some(what) = what {
            if std::mem::replace(&mut has_what, true) {
                return Err(wrong("only one picture is taken at a time"));
            }
            wanted.what = what;
            continue;
        }
        let to = match *word {
            "--copy" => Some(ShotTo::Copy),
            "--save" => {
                let file = words.next().filter(|file| !file.is_empty()).ok_or_else(|| wrong("--save needs a file"))?;
                let file = absolute(Path::new(file))?;
                if file.symlink_metadata().is_ok() {
                    return Err(Failure::Failed(format!("{} is there already", file.display())));
                }
                Some(ShotTo::File(file))
            }
            _ => None,
        };
        if let Some(to) = to {
            if std::mem::replace(&mut has_way, true) {
                return Err(wrong("either --copy or --save"));
            }
            wanted.to = to;
            continue;
        }
        match *word {
            "--pointer" => wanted.pointer = Some(true),
            "--after" => {
                let seconds = words.next().and_then(|seconds| seconds.parse().ok()).filter(|it| *it <= LATEST);
                wanted.after = seconds.ok_or_else(|| wrong("--after needs seconds, up to 60"))?;
            }
            word => return Err(wrong(&format!("there is no `{word}`"))),
        }
    }
    Ok(wanted)
}

/// The session lets it be taken. Nobody else gets one from the window manager.
fn ask(out: &mut impl Write, wanted: ShotWanted) -> Result<(), Failure> {
    let place = plumora_link::own_session().map_err(Failure::Failed)?;
    let done = ask_shot(&place, wanted).map_err(|error| Failure::Failed(format!("there is no picture: {error}")))?;
    match done {
        ShotDone::Saved(file) => writeln!(out, "{}", file.display())?,
        ShotDone::Copied | ShotDone::Film(_) => {}
        ShotDone::Color([red, green, blue]) => writeln!(out, "#{red:02X}{green:02X}{blue:02X}")?,
        ShotDone::Left => return Err(Failure::Failed("nobody wanted it any more".into())),
    }
    Ok(())
}
