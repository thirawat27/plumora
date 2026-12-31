//! `plumora-frames` draws the titles of the windows. Where they are and what their buttons do is the work of
//! `plumora-wm`, which goes on with the last pictures when this program ends.

mod programs;
mod shown;
mod title;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use plumora_look::surface::{FrameEvent, Frames};
use plumora_look::{Canvas, theme};
use shown::Shown;

/// Between two pictures of a button that lights up.
const PICTURE: Duration = Duration::from_millis(16);

fn main() -> ExitCode {
    // Until the settings say it.
    let dark = std::env::args().any(|word| word == "--dark");
    match run(dark) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora-frames: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs until the window manager ends.
fn run(dark: bool) -> Result<(), String> {
    let said = |error: plumora_look::surface::Error| error.to_string();
    let mut frames = Frames::connect().map_err(said)?;
    // The first title is drawn as fast as the others.
    let mut canvas = Canvas::new(theme(dark, false))?;
    frames.set_style(title::style(dark));
    let mut all: Vec<Shown> = Vec::new();
    loop {
        let now = Instant::now();
        for shown in &mut all {
            shown.draw(&mut frames, &mut canvas, dark, now)?;
        }
        let due = all.iter().any(Shown::is_moving).then(|| now + PICTURE);
        for event in frames.wait(due).map_err(said)? {
            match event {
                FrameEvent::Changed(id) if all.iter().all(|shown| shown.id != id) => all.push(Shown::new(id)),
                FrameEvent::Changed(_) => {}
                FrameEvent::Gone(id) => all.retain(|shown| shown.id != id),
            }
        }
    }
}
