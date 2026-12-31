//! Keeps the layers of a program on the screens, and draws them when something changes.

use std::cell::Cell;
use std::time::{Duration, Instant};

use alovira::context::{Command, Repaint};
use alovira::input::Event as Input;
use plumora_link::Frame;
use plumora_settings::{ACCENT, BARS, BLUR, CONTRAST, DARK, STILL};
use plumora_surface::{Area, Client, Deed, Event, KeyEvent, Layer, LayerId, Look, OwnWindow};

use crate::desktop::Desktop;
use crate::graphics::{Graphics, View};
use crate::inputs::{pointed, pressed, shape_of};
use crate::program::Program;
use crate::theme::theme;
use crate::window::{Names, Popup, Wanted, beside_bars, fitting, framed};

/// When a layer that could not be drawn is tried again.
const AGAIN: Duration = Duration::from_millis(500);

/// Alovira takes a longer time between two pictures for a rest, and goes on as if none had passed.
const REST: Duration = Duration::from_millis(100);

enum Of {
    Layer(Layer),
    Popup(Popup),
    Window(OwnWindow),
}

struct Shown {
    of: Of,
    id: LayerId,
    /// Nothing before its first picture.
    view: Option<View>,
    /// Its picture is old.
    stale: bool,
    /// The window manager has not said yet that the last picture is seen.
    waits: bool,
    /// When it has to be drawn again although nothing happens.
    due: Option<Instant>,
    /// When the last picture was begun, as long as something moves in it.
    moves: Option<Instant>,
    /// How long the last picture took, and when it was sent. Only while somebody wants to know.
    traced: Option<(Frame, Instant)>,
}

/// Runs until the window manager ends, somebody closes the window, or the program rests.
pub fn run(program: &mut impl Program) -> Result<(), String> {
    let mut client = Client::connect().map_err(|error| error.to_string())?;
    let mut stage =
        Stage { graphics: Graphics::new(), all: Vec::new(), desktop: Desktop::new(program.topics()), ended: false };
    if program.follows_windows() {
        client.follow_windows();
    }
    stage.desktop.screens = client.screens();
    stage.follow(&mut client, program);
    if let Some(mut window) = program.window(&stage.desktop) {
        window.size = fitting(&window, &beside_bars(&stage.desktop.screens, &stage.desktop.settings.get(&BARS)));
        let id = client.open_window(&window).ok_or("the window manager has no windows")?;
        stage.all.push(Shown::new(Of::Window(window), id));
    }
    while !stage.ended {
        stage.follow_title(&mut client, program);
        stage.draw(&mut client, program)?;
        stage.follow(&mut client, program);
        stage.follow_popup(&mut client, program);
        if !program.shows_windows(&stage.desktop) && !stage.all.iter().any(|shown| matches!(shown.of, Of::Popup(_))) {
            stage.desktop.watch(Vec::new());
        }
        if let Some(shown) = stage.all.iter().find(|shown| matches!(shown.of, Of::Window(_))) {
            client.claim_keys(shown.id, program.wants_keys());
        }
        stage.desktop.follow(program.topics());
        stage.desktop.tell(&mut client);
        let due = stage.all.iter().filter(|shown| !shown.waits).filter_map(|shown| shown.due);
        // What was copied in it would go with it.
        let rests = |client: &Client, program: &mut _| Program::rests(program).filter(|_| !client.has_copied());
        let due = due.chain(stage.desktop.due()).chain(rests(&client, program)).min();
        let files: Vec<_> = stage.desktop.files().into_iter().chain(program.bell()).collect();
        let events = client.wait(due, &files).map_err(|error| error.to_string())?;
        drop(files);
        for event in events {
            stage.take(&mut client, program, event);
        }
        stage.look_at_time(Instant::now());
        stage.hear(&mut client, program);
        if program.listen(&mut stage.desktop) {
            stage.follow(&mut client, program);
            stage.make_stale();
        }
        stage.ended |= rests(&client, program).is_some_and(|rests| rests <= Instant::now());
    }
    Ok(())
}

struct Stage {
    graphics: Graphics,
    all: Vec<Shown>,
    desktop: Desktop,
    ended: bool,
}

impl Stage {
    fn follow(&mut self, client: &mut Client, program: &impl Program) {
        let wanted = program.layers(&self.desktop);
        let stays = |shown: &Shown| match &shown.of {
            Of::Layer(layer) => wanted.iter().any(|it| it.is_same(layer)),
            Of::Popup(popup) => wanted.contains(&popup.on),
            Of::Window(_) => true,
        };
        // The popup is the last one, and has to go before its layer.
        let mut is_other = false;
        while let Some(place) = self.all.iter().rposition(|shown| !stays(shown)) {
            let id = self.all.remove(place).id;
            client.close(id);
            is_other = true;
        }
        for layer in wanted {
            let known = self.all.iter_mut().find(|shown| matches!(&shown.of, Of::Layer(it) if it.is_same(&layer)));
            if let Some(shown) = known {
                if let Of::Layer(known) = &shown.of
                    && known.keys != layer.keys
                {
                    client.set_keys(shown.id, layer.keys);
                    shown.of = Of::Layer(layer);
                }
            } else {
                let id = client.open(&layer);
                // The layers come before the popup.
                self.all.insert(0, Shown::new(Of::Layer(layer), id));
                is_other = true;
            }
        }
        if is_other {
            // Another layer may show whether that one is open.
            let now = Some(Instant::now());
            self.all.iter_mut().for_each(|shown| shown.due = now);
        }
    }

    fn follow_title(&mut self, client: &mut Client, program: &impl Program) {
        for shown in &mut self.all {
            if let Of::Window(known) = &mut shown.of
                && let Some(window) = program.window(&self.desktop).filter(|window| window.title != known.title)
            {
                client.set_title(shown.id, &window.title);
                *known = window;
            }
        }
    }

    fn id_of(&self, layer: &Layer) -> Option<LayerId> {
        self.all
            .iter()
            .find(|shown| matches!(&shown.of, Of::Layer(known) if known.is_same(layer)))
            .map(|shown| shown.id)
    }

    /// Opens, moves or closes the popup as the program wants it.
    fn follow_popup(&mut self, client: &mut Client, program: &mut impl Program) {
        let wanted = program.popup();
        let place = self.all.iter().position(|shown| matches!(shown.of, Of::Popup(_)));
        let known = place.and_then(|place| match &self.all[place].of {
            Of::Popup(popup) => Some(popup),
            _ => None,
        });
        if known == wanted.as_ref() {
            return;
        }
        let there = wanted.as_ref().and_then(|popup| {
            let zoom = program.zoom(&popup.on, &self.desktop);
            let (min, max) = (popup.around.min * zoom, popup.around.max * zoom);
            let (x, y) = (min.x.round() as i32, min.y.round() as i32);
            let around = Area::new(x, y, max.x.round() as i32 - x, max.y.round() as i32 - y);
            let Popup { side, size, takes_clicks, .. } = *popup;
            Some(plumora_surface::Popup { on: self.id_of(&popup.on)?, around, side, size, takes_clicks })
        });
        let is_beside = |known: &Popup, wanted: &Popup| {
            known.on == wanted.on && known.side == wanted.side && known.takes_clicks == wanted.takes_clicks
        };
        if let (Some(place), Some(known), Some(wanted), Some(there)) = (place, known, &wanted, &there)
            && is_beside(known, wanted)
            && client.change_popup(self.all[place].id, there)
        {
            self.all[place].of = Of::Popup(wanted.clone());
            return;
        }
        if let Some(place) = place {
            let id = self.all.remove(place).id;
            client.close(id);
            self.make_stale();
        }
        match wanted.zip(there).and_then(|(popup, there)| Some((popup, client.open_popup(&there)?))) {
            Some((popup, id)) => self.all.push(Shown::new(Of::Popup(popup), id)),
            None => program.popup_closed(),
        }
    }

    fn take(&mut self, client: &mut Client, program: &mut impl Program, event: Event) {
        let of = |id: LayerId, all: &mut Vec<Shown>| all.iter().position(|shown| shown.id == id);
        match event {
            Event::Screens => {
                self.desktop.screens = client.screens();
                self.follow(client, program);
            }
            Event::Windows => {
                self.desktop.windows = client.windows();
                self.make_stale();
            }
            Event::Spaces => {
                self.desktop.spaces = client.spaces();
                self.make_stale();
            }
            Event::Blur => self.make_stale(),
            Event::Menu => {
                program.ask_for_menu(&mut self.desktop);
                self.follow(client, program);
                self.make_stale();
            }
            Event::Asked(what) => {
                program.ask_for(&what, &mut self.desktop);
                self.follow(client, program);
                self.make_stale();
            }
            Event::Choosing => {
                self.desktop.choosing = client.choosing().cloned();
                self.follow(client, program);
                self.make_stale();
            }
            Event::WindowMenu(wanted) => {
                program.ask_for_window_menu(wanted, &mut self.desktop);
                self.follow(client, program);
                self.make_stale();
            }
            Event::Picture(window) => {
                if let Some(picture) = client.picture(window) {
                    self.desktop.come(window, picture);
                    let all = program.shows_windows(&self.desktop);
                    let popups = self.all.iter_mut().filter(|shown| all || matches!(shown.of, Of::Popup(_)));
                    popups.for_each(|shown| shown.stale = true);
                }
            }
            Event::Closed(id) => {
                let Some(place) = of(id, &mut self.all) else { return };
                let is_on = |shown: &Shown| matches!(&shown.of, Of::Popup(popup) if self.id_of(&popup.on) == Some(id));
                if let Some(popup) = self.all.iter().position(is_on) {
                    let id = self.all.remove(popup).id;
                    client.close(id);
                    program.popup_closed();
                }
                match self.all.remove(place).of {
                    Of::Popup(_) => {
                        program.popup_closed();
                        // A bar may only have waited for it.
                        self.make_stale();
                    }
                    Of::Window(_) => self.ended = true,
                    Of::Layer(_) => {}
                }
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
                    if let Some((frame, sent)) = self.all[place].traced.take() {
                        self.desktop.trace(Frame { seen: Frame::micros(sent.elapsed()), ..frame });
                    }
                }
            }
            Event::Key(id, told) => {
                if let Some(place) = of(id, &mut self.all) {
                    if program.wants_keys() && matches!(told, KeyEvent::Pressed { .. }) {
                        if let Some(keys) = client.combination() {
                            program.keys(keys);
                        }
                        self.all[place].stale = true;
                        return;
                    }
                    self.all[place].feed(pressed(told));
                }
            }
            Event::Pasted(id) => {
                if let (Some(place), Some(text)) = (of(id, &mut self.all), client.pasted()) {
                    self.all[place].feed([Input::Paste(text)]);
                }
            }
            Event::Pointer(id, told) => {
                if let Some(place) = of(id, &mut self.all) {
                    let zoom = self.all[place].zoom(program, &self.desktop);
                    self.all[place].feed(pointed(told, zoom));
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

    fn make_stale(&mut self) {
        self.all.iter_mut().for_each(|shown| shown.stale = true);
    }

    fn hear(&mut self, client: &mut Client, program: &mut impl Program) {
        let (states, is_other) = self.desktop.take();
        for state in states {
            program.hear(state, &mut self.desktop);
        }
        if is_other {
            self.follow(client, program);
            self.make_stale();
        }
    }

    fn draw(&mut self, client: &mut Client, program: &mut impl Program) -> Result<(), String> {
        let blurs = client.can_blur() && self.desktop.settings.get(&BLUR);
        let settings = &self.desktop.settings;
        let mut theme = theme(settings.get(&DARK), settings.get(&ACCENT), blurs);
        theme.reduce_motion = settings.get(&STILL);
        theme.increase_contrast = settings.get(&CONTRAST);
        let start = self.desktop.is_traced().then(Instant::now);
        for shown in self.all.iter_mut().filter(|shown| shown.stale && !shown.waits) {
            let Some((size, scale)) = client.size(shown.id) else { continue };
            let begin = start.map(|start| (start, Instant::now()));
            let pixels = |points: u32| ((points as f32 * scale).round() as u32).max(1);
            let pixels = (pixels(size.0), pixels(size.1));
            let zoom = shown.zoom(program, &self.desktop);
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
            let now = Instant::now();
            view.ui.ctx.theme.motion_speed = shown.moves.map_or(1.0, |last| catching_up(now - last));
            let (look, laid) = (Cell::new(Look::default()), Cell::new(Duration::ZERO));
            let (wanted, fills) = (Cell::new(None), client.fills(shown.id));
            let painted = view.draw(
                scale * zoom,
                |ui| {
                    let begin = begin.map(|_| Instant::now());
                    look.set(match &shown.of {
                        Of::Layer(layer) => program.draw(layer, ui, &mut self.desktop),
                        Of::Popup(_) => program.draw_popup(ui, &mut self.desktop),
                        Of::Window(_) => {
                            let names = Names::new(&self.desktop.words, fills);
                            let (look, new) =
                                framed(ui, &names, fills, |ui| program.draw_window(ui, &mut self.desktop));
                            wanted.set(new.or(wanted.get()));
                            look
                        }
                    });
                    laid.set(laid.get() + begin.map(|begin| begin.elapsed()).unwrap_or_default());
                },
                || {
                    client.set_look(shown.id, enlarged(look.take(), zoom, blurs));
                    client.ask_for_frame(shown.id);
                },
            );
            let Some(painted) = painted else {
                shown.due = Some(Instant::now() + AGAIN);
                shown.stale = false;
                continue;
            };
            shown.traced = begin.map(|(start, begin)| {
                let (now, laid) = (Instant::now(), laid.get());
                let frame = Frame {
                    part: shown.name().into(),
                    waited: Frame::micros(begin - start),
                    laid: Frame::micros(laid),
                    drawn: Frame::micros((now - begin).saturating_sub(laid)),
                    ..Frame::default()
                };
                (frame, now)
            });
            match wanted.get() {
                Some(Wanted::Close) => self.ended = true,
                Some(Wanted::Deed(deed)) => {
                    client.act(shown.id, deed);
                    // From now on the window manager has the pointer, and nobody hears that the button is let go.
                    if let (Deed::Move | Deed::Pull(_), Some(view)) = (deed, &mut shown.view) {
                        view.ui.event(Input::PointerUp);
                    }
                }
                None => {}
            }
            for command in painted.commands {
                match command {
                    Command::Copy(text) => client.copy(&text),
                    Command::Paste => client.paste(shown.id),
                    _ => {}
                }
            }
            client.set_shape(shape_of(painted.cursor));
            shown.waits = true;
            shown.moves = matches!(painted.repaint, Repaint::Now).then_some(now);
            (shown.stale, shown.due) = match painted.repaint {
                Repaint::Now => (true, None),
                Repaint::After(wait) => (false, Instant::now().checked_add(wait)),
                Repaint::Wait => (false, None),
            };
        }
        Ok(())
    }
}

/// How much faster everything has to move for a picture that comes so long after the last one. Otherwise a movement
/// would take many seconds on a slow computer.
fn catching_up(since: Duration) -> f32 {
    if since > REST { since.as_secs_f32() * 60.0 } else { 1.0 }
}

impl Shown {
    fn new(of: Of, id: LayerId) -> Self {
        Self { of, id, view: None, stale: false, waits: false, due: None, moves: None, traced: None }
    }

    fn name(&self) -> &'static str {
        match &self.of {
            Of::Layer(layer) => layer.name,
            Of::Popup(_) => "popup",
            Of::Window(_) => "window",
        }
    }

    fn zoom(&self, program: &impl Program, desktop: &Desktop) -> f32 {
        match &self.of {
            Of::Layer(layer) => program.zoom(layer, desktop),
            Of::Popup(_) | Of::Window(_) => 1.0,
        }
    }

    fn feed(&mut self, inputs: impl IntoIterator<Item = Input>) {
        // Nothing can be pointed at before it is seen.
        let Some(view) = &mut self.view else { return };
        for input in inputs {
            view.ui.event(input);
        }
        self.stale = true;
    }
}

/// From the points of a program to those of the screen.
fn enlarged(look: Look, zoom: f32, blurs: bool) -> Look {
    let end = |at: i32| (at as f32 * zoom).round() as i32;
    let one = |area: Area| {
        let (x, y) = (end(area.x), end(area.y));
        Area::new(x, y, end(area.x + area.width) - x, end(area.y + area.height) - y)
    };
    let blurred = if blurs { look.blurred.into_iter().map(one).collect() } else { Vec::new() };
    Look { input: look.input.map(|areas| areas.into_iter().map(one).collect()), blurred }
}

#[cfg(test)]
mod tests {
    use plumora_settings::{Bar, Edge, Hides};
    use plumora_surface::{OwnWindow, Screen, ScreenId};

    use super::{beside_bars, fitting};

    #[test]
    fn a_window_fits_on_the_smallest_screen() {
        let window = OwnWindow { program: "one", title: String::new(), size: (920, 620), least: (560, 360) };
        let screen = |size| Screen { id: ScreenId::default(), name: "DP-1".into(), size };
        let of =
            |sizes: &[Option<(u32, u32)>]| fitting(&window, &sizes.iter().copied().map(screen).collect::<Vec<_>>());
        assert_eq!(of(&[None]), (920, 620));
        assert_eq!(of(&[Some((1920, 1080))]), (920, 620));
        assert_eq!(of(&[Some((1920, 1080)), Some((800, 600))]), (776, 500));
        assert_eq!(of(&[Some((320, 240))]), (560, 360));
    }

    #[test]
    fn a_bar_hides_no_part_of_a_new_window() {
        let screens = [Screen { id: ScreenId::default(), name: "DP-1".into(), size: Some((1024, 600)) }];
        let free = |bar: Bar| beside_bars(&screens, &[bar])[0].size;
        assert_eq!(free(Bar::default()), Some((1024, 544)));
        assert_eq!(free(Bar { edge: Edge::Left, ..Bar::default() }), Some((912, 600)));
        // One that keeps room, that goes away, or that is on another screen hides nothing.
        assert_eq!(free(Bar { hides: Hides::Never, ..Bar::default() }), Some((1024, 600)));
        assert_eq!(free(Bar { hides: Hides::Unused, ..Bar::default() }), Some((1024, 600)));
        assert_eq!(free(Bar { screen: Some("DP-2".into()), ..Bar::default() }), Some((1024, 600)));
    }
}
