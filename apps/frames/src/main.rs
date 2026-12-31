//! `plumora-frames` draws the titles of the windows. Where they are and what their buttons do is the work of
//! `luminus`, which goes on with the last pictures when this program ends.

mod programs;
mod shown;
mod title;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use plumora_look::settings::DARK;
use plumora_look::surface::{FrameEvent, Frames};
use plumora_look::{Canvas, Desktop, theme};
use shown::Shown;

/// Between two pictures of a button that lights up.
const PICTURE: Duration = Duration::from_millis(16);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora-frames: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs until the window manager ends.
fn run() -> Result<(), String> {
    let said = |error: plumora_look::surface::Error| error.to_string();
    let mut frames = Frames::connect().map_err(said)?;
    let mut desktop = Desktop::new(&[]);
    let mut dark = desktop.settings.get(&DARK);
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
        let due = due.into_iter().chain(desktop.due()).min();
        let files: Vec<_> = desktop.file().into_iter().collect();
        for event in frames.wait(due, &files).map_err(said)? {
            match event {
                FrameEvent::Changed(id) if all.iter().all(|shown| shown.id != id) => all.push(Shown::new(id)),
                FrameEvent::Changed(_) => {}
                FrameEvent::Gone(id) => all.retain(|shown| shown.id != id),
            }
        }
        desktop.take();
        if dark != desktop.settings.get(&DARK) {
            dark = !dark;
            canvas.set_theme(theme(dark, false));
            frames.set_style(title::style(dark));
        }
    }
}
