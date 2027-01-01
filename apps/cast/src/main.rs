//! `plumora-cast`: shows a screen or a window to others when somebody allows it, lets them use the computer, and makes
//! videos. The session starts one for each, because the window manager shows the screens to nobody else. Its output is a
//! socket to whoever asked.

mod asker;
mod begin;
mod cards;
mod choose;
mod chosen;
mod count;
mod details;
mod film;
mod gear;
mod lines;
mod live;
mod place;
mod ring;
mod sources;
mod video;
mod work;

use std::io::Write;
use std::os::fd::AsFd;
use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::link::{CastSays, CastTold, CastWanted, Lines, line};

const HELP: &str = "\
plumora-cast

Shows a screen or a window for the session, or makes a video of it. `plumora record` asks for one.

  --help      shows this
  --version   shows the version";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let wanted = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--help"] => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        ["--version"] => {
            println!("plumora {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        [wanted] => {
            Lines::default().read::<CastWanted>(format!("{wanted}\n").as_bytes()).ok().and_then(|mut it| it.pop())
        }
        _ => None,
    };
    let Some(wanted) = wanted else {
        complain!("{HELP}");
        return ExitCode::from(2);
    };
    let says = std::io::stdout().as_fd().try_clone_to_owned().and_then(CastSays::new);
    let last = match says {
        Ok(says) => begin::run(wanted, says).unwrap_or_else(CastTold::Failed),
        Err(error) => CastTold::Failed(format!("nobody hears it: {error}")),
    };
    let mut output = std::io::stdout().lock();
    // Without anybody who reads it, nobody needs it.
    let _ = output.write_all(line(&last).as_bytes()).and_then(|()| output.flush());
    if matches!(last, CastTold::Failed(_)) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
