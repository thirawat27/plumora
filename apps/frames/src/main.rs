//! `plumora-frames` draws the titles of the windows. Where they are and what their buttons do is the work of
//! `luminus`, which goes on with the last pictures when this program ends.

mod shown;
mod title;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_look::link::Frame;
use plumora_look::settings::{ACCENT, DARK, FONT};
use plumora_look::surface::{FrameEvent, Frames};
use plumora_look::{Buttons, Canvas, Desktop, theme};
use shown::Shown;

/// Between two pictures of a button that lights up.
const PICTURE: Duration = Duration::from_millis(16);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-frames: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs until the window manager ends.
fn run() -> Result<(), String> {
    let said = |error: plumora_look::surface::Error| error.to_string();
    let mut frames = Frames::connect().map_err(said)?;
    let mut desktop = Desktop::new(&[]);
    let font = |desktop: &Desktop| desktop.settings.get(&FONT);
    let look = |desktop: &Desktop| {
        let settings = &desktop.settings;
        let buttons = Buttons::of(settings, &desktop.words);
        (settings.get(&DARK), settings.get(&ACCENT), buttons, title::Size::of(desktop.is_tablet))
    };
    let mut style = look(&desktop);
    let mut letters = font(&desktop);
    // The first title is drawn as fast as the others.
    let mut canvas = Canvas::new(theme(style.0, style.1, &letters, false))?;
    frames.set_style(title::style(style.0, style.3));
    let mut all: Vec<Shown> = Vec::new();
    loop {
        let now = Instant::now();
        for shown in &mut all {
            let begin = desktop.is_traced().then(Instant::now);
            let is_new = shown.draw(&mut frames, &mut canvas, &desktop.programs, style, now)?;
            if let Some(begin) = begin.filter(|_| is_new) {
                let (waited, drawn) = (Frame::micros(begin - now), Frame::micros(begin.elapsed()));
                desktop.trace(Frame { part: "title".into(), waited, drawn, ..Frame::default() });
            }
        }
        let due = all.iter().any(Shown::is_moving).then(|| now + PICTURE);
        let due = due.into_iter().chain(desktop.due()).min();
        let files = desktop.files();
        for event in frames.wait(due, &files).map_err(said)? {
            match event {
                FrameEvent::Changed(id) if all.iter().all(|shown| shown.id != id) => all.push(Shown::new(id)),
                FrameEvent::Changed(_) => {}
                FrameEvent::Gone(id) => all.retain(|shown| shown.id != id),
            }
        }
        desktop.take();
        if style != look(&desktop) || letters != font(&desktop) {
            (style, letters) = (look(&desktop), font(&desktop));
            canvas.set_theme(theme(style.0, style.1, &letters, false));
            frames.set_style(title::style(style.0, style.3));
        }
    }
}
