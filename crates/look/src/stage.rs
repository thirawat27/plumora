//! Keeps the layers of a program on the screens, and draws them when something changes.

use std::time::{Duration, Instant};

use alovira::context::Repaint;
use alovira::input::Event as Input;
use alovira::{Cursor, Ui, vec2};
use plumora_link::{State, Topic};
use plumora_settings::{BLUR, DARK};
use plumora_surface::{Button, Client, Event, Layer, LayerId, Look, PointerEvent, Screen, Shape};

use crate::desktop::Desktop;
use crate::graphics::{Graphics, View};
use crate::theme::theme;

/// What is on the screens, and how it looks.
pub trait Program {
    /// The layers that belong on these screens. One is known by its name and its screen.
    fn layers(&self, screens: &[Screen]) -> Vec<Layer>;

    /// What a layer of this size in points is like for the window manager.
    fn look(&self, layer: &Layer, size: (u32, u32)) -> Look;

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop);

    /// What the daemon tells has to be known, beside the settings.
    fn topics(&self) -> &[Topic] {
        &[]
    }

    /// Something of that is new. Everything is drawn again after it.
    fn hear(&mut self, _: State) {}
}

/// When a layer that could not be drawn is tried again.
const AGAIN: Duration = Duration::from_millis(500);

struct Shown {
    layer: Layer,
    id: LayerId,
    /// Nothing before its first picture.
    view: Option<View>,
    /// Its picture is old.
    stale: bool,
    /// The window manager has not said yet that the last picture is seen.
    waits: bool,
    /// When it has to be drawn again although nothing happens.
    due: Option<Instant>,
}

/// Runs until the window manager ends.
pub fn run(program: &mut impl Program) -> Result<(), String> {
    let mut client = Client::connect().map_err(|error| error.to_string())?;
    let mut stage = Stage { graphics: Graphics::new(), all: Vec::new(), desktop: Desktop::new(program.topics()) };
    stage.follow_screens(&mut client, program);
    loop {
        stage.draw(&mut client, program)?;
        let due = stage.all.iter().filter(|shown| !shown.waits).filter_map(|shown| shown.due);
        let due = due.chain(stage.desktop.due()).min();
        let files: Vec<_> = stage.desktop.file().into_iter().collect();
        for event in client.wait(due, &files).map_err(|error| error.to_string())? {
            stage.take(&mut client, program, event);
        }
        stage.look_at_time(Instant::now());
        stage.hear(program);
    }
}

struct Stage {
    graphics: Graphics,
    all: Vec<Shown>,
    desktop: Desktop,
}

impl Stage {
    fn follow_screens(&mut self, client: &mut Client, program: &impl Program) {
        let wanted = program.layers(&client.screens());
        self.all.retain(|shown| {
            let stays = wanted.contains(&shown.layer);
            if !stays {
                client.close(shown.id);
            }
            stays
        });
        for layer in wanted {
            if self.all.iter().all(|shown| shown.layer != layer) {
                let id = client.open(&layer);
                self.all.push(Shown { layer, id, view: None, stale: false, waits: false, due: None });
            }
        }
    }

    fn take(&mut self, client: &mut Client, program: &impl Program, event: Event) {
        let of = |id: LayerId, all: &mut Vec<Shown>| all.iter().position(|shown| shown.id == id);
        match event {
            Event::Screens => self.follow_screens(client, program),
            // Nobody has asked for these.
            Event::Windows | Event::Spaces => {}
            Event::Closed(id) => {
                self.all.retain(|shown| shown.id != id);
                client.close(id);
            }
            Event::Resized(id) => {
                if let Some(place) = of(id, &mut self.all) {
                    // It may wait for the word about a picture that has never been seen.
                    (self.all[place].stale, self.all[place].waits) = (true, false);
                }
            }
            Event::Frame(id) => {
                if let Some(place) = of(id, &mut self.all) {
                    self.all[place].waits = false;
                }
            }
            Event::Pointer(id, told) => {
                if let Some(place) = of(id, &mut self.all) {
                    self.all[place].point(told);
                }
            }
        }
    }

    fn look_at_time(&mut self, now: Instant) {
        for shown in &mut self.all {
            if shown.due.is_some_and(|due| due <= now) {
                (shown.stale, shown.due) = (true, None);
            }
        }
    }

    fn hear(&mut self, program: &mut impl Program) {
        for state in self.desktop.take() {
            self.all.iter_mut().for_each(|shown| shown.stale = true);
            program.hear(state);
        }
    }

    fn draw(&mut self, client: &mut Client, program: &mut impl Program) -> Result<(), String> {
        let blurs = client.can_blur() && self.desktop.settings.get(&BLUR);
        let theme = theme(self.desktop.settings.get(&DARK), blurs);
        for shown in self.all.iter_mut().filter(|shown| shown.stale && !shown.waits) {
            let Some((size, scale)) = client.size(shown.id) else { continue };
            let pixels = |points: u32| ((points as f32 * scale).round() as u32).max(1);
            let pixels = (pixels(size.0), pixels(size.1));
            let view = match &mut shown.view {
                Some(view) => {
                    view.resize(pixels);
                    view.ui.ctx.theme = theme.clone();
                    view
                }
                none => {
                    let Some(target) = client.target(shown.id) else { continue };
                    none.insert(self.graphics.view(target, pixels, theme.clone())?)
                }
            };
            let mut look = program.look(&shown.layer, size);
            if !blurs {
                look.blurred.clear();
            }
            client.set_look(shown.id, look);
            let painted = view.draw(
                scale,
                |ui| program.draw(&shown.layer, ui, &mut self.desktop),
                || client.ask_for_frame(shown.id),
            );
            let Some(painted) = painted else {
                shown.due = Some(Instant::now() + AGAIN);
                shown.stale = false;
                continue;
            };
            client.set_shape(shape_of(painted.cursor));
            shown.waits = true;
            (shown.stale, shown.due) = match painted.repaint {
                Repaint::Now => (true, None),
                Repaint::After(wait) => (false, Instant::now().checked_add(wait)),
                Repaint::Wait => (false, None),
            };
        }
        Ok(())
    }
}

impl Shown {
    fn point(&mut self, told: PointerEvent) {
        // Nothing can be pointed at before it is seen.
        let Some(view) = &mut self.view else { return };
        let input = match told {
            PointerEvent::Moved(x, y) => Input::PointerMoved(vec2(x, y)),
            PointerEvent::Left => Input::PointerLeft,
            PointerEvent::Button { button: Button::Left, down: true } => Input::PointerDown,
            PointerEvent::Button { button: Button::Left, down: false } => Input::PointerUp,
            PointerEvent::Button { button: Button::Right, down: true } => Input::SecondaryClick,
            PointerEvent::Button { .. } => return,
            // Wayland tells how far the finger or the wheel goes, and Alovira wants to know where the page goes.
            PointerEvent::Scrolled(right, down) => Input::Scroll(vec2(-right, -down)),
        };
        view.ui.event(input);
        self.stale = true;
    }
}

fn shape_of(cursor: Cursor) -> Shape {
    match cursor {
        Cursor::Hand => Shape::Hand,
        Cursor::Text => Shape::Text,
        Cursor::Grab => Shape::Grab,
        _ => Shape::Arrow,
    }
}
