//! `plumora-shot`: a picture of the screen, which somebody chooses, draws on and saves in one step, or a color from it. Or
//! somebody draws on the screen itself, while everything goes on.
//! The session starts it, because the window manager shows the screens to nobody else.

mod area;
mod bar;
mod color;
mod draw;
mod frame;
mod ink;
mod later;
mod live;
mod marks;
mod picture;
mod question;
mod save;
mod shot;
mod view;
mod windows;
mod work;

use std::io::Write;
use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::link::{Lines, ShotDone, ShotWanted, line};

const HELP: &str = "\
plumora-shot

Takes a picture of the screen for the session. `plumora shot` asks for one, and `plumora color` for a color.
With `plumora draw` somebody draws on the screen itself.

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
            Lines::default().read::<ShotWanted>(format!("{wanted}\n").as_bytes()).ok().and_then(|mut it| it.pop())
        }
        _ => None,
    };
    let Some(wanted) = wanted else {
        complain!("{HELP}");
        return ExitCode::from(2);
    };
    let (done, held) = match work::take(wanted) {
        Ok((done, held)) => (Ok(done), held),
        Err(why) => (Err(why), None),
    };
    say(&done);
    if let Some((copies, keeps)) = held
        && let Err(error) = copies.hold(keeps)
    {
        complain!("plumora-shot: {error}");
    }
    if done.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// For the session, which waits for this one line.
fn say(done: &Result<ShotDone, String>) {
    let mut output = std::io::stdout().lock();
    // Without anybody who reads it, nobody needs it.
    let _ = output.write_all(line(done).as_bytes()).and_then(|()| output.flush());
}
