//! Keeps the layers of a program on the screens, and draws them when something changes.

use std::cell::Cell;
use std::time::{Duration, Instant};

use alovira::Vec2;
use alovira::context::{Command, Repaint};
use alovira::input::{Event as Input, Touch};
use plumora_link::Frame;
use plumora_settings::{ACCENT, BARS, BLUR, CONTRAST, DARK, FONT, READER, SIMPLE, STILL, Simple};
use plumora_surface::{Area, Button, Client, Deed, Event, KeyEvent, Layer, LayerId, Look, PointerEvent};

use crate::access::{Listener, Readers, Seen};
use crate::desktop::Desktop;
use crate::graphics::Graphics;
use crate::heard::{follow, hear, seen_in, tell};
use crate::inputs::{asked, pointed, pressed, shape_of, touched, written};
use crate::late::Lateness;
use crate::parts::area;
use crate::program::{Ask, Program};
use crate::shown::{Of, Shown, enlarged};
use crate::theme::theme;
use crate::window::{Popup, Title, Wanted, beside_bars, fitting, framed};

/// When a layer that could not be drawn is tried again.
const AGAIN: Duration = Duration::from_millis(500);

/// Alovira takes a longer time between two pictures for a rest, and goes on as if none had passed.
const REST: Duration = Duration::from_millis(100);

/// Runs until the window manager ends, somebody closes the window, or the program rests.
pub fn run(program: &mut impl Program) -> Result<(), String> {
    let mut client = Client::connect().map_err(|error| error.to_string())?;
    let mut stage = Stage {
        graphics: Graphics::new(),
        all: Vec::new(),
        desktop: Desktop::new(program.topics()),
        ended: false,
        late: Lateness::default(),
        readers: None,
    };
    if program.locks() {
        client.lock().map_err(|error| error.to_string())?;
    }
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
        let rests = |client: &Client, desktop: &Desktop, program: &mut _| {
            Program::rests(program, desktop).filter(|_| !client.has_copied())
        };
        let due = due.chain(stage.desktop.due()).chain(rests(&client, &stage.desktop, program)).min();
        follow(&mut stage.readers, stage.desktop.settings.get(&READER), &mut stage.all);
        let files = stage.desktop.files().into_iter().chain(program.bell());
        let files: Vec<_> = files.chain(stage.readers.as_ref().map(Readers::bell)).collect();
        let events = client.wait(due, &files).map_err(|error| error.to_string())?;
        drop(files);
        if events.contains(&Event::Refused) {
            return Err("another program has locked the screens".to_string());
        }
        for event in events {
            stage.take(&mut client, program, event);
        }
        if stage.readers.as_ref().is_some_and(|readers| hear(readers, &mut stage.all)) {
            stage.make_stale();
        }
        stage.look_at_time(Instant::now());
        stage.hear(&mut client, program);
        if program.listen(&mut stage.desktop) {
            stage.follow(&mut client, program);
            stage.make_stale();
        }
        if stage.desktop.unlocks {
            return client.unlock().map_err(|error| error.to_string());
        }
        stage.ended |= rests(&client, &stage.desktop, program).is_some_and(|rests| rests <= Instant::now());
    }
    Ok(())
}

struct Stage {
    graphics: Graphics,
    all: Vec<Shown>,
    desktop: Desktop,
    ended: bool,
    late: Lateness,
    /// Only while somebody wants them, as they need a thread and the bus.
    readers: Option<Readers>,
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
            Event::Locked => program.locked(),
            Event::Refused => {}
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
                    let sent = self.all[place].sent.take();
                    if sent.is_some_and(|sent| self.late.hear(sent.elapsed())) {
                        self.desktop.draw_less();
                    }
                    if let Some((frame, sent)) = self.all[place].traced.take() {
                        self.desktop.trace(Frame { seen: Frame::micros(sent.elapsed()), ..frame });
                    }
                }
            }
            Event::Key(id, told) => {
                if matches!(told, KeyEvent::Held(_)) {
                    self.desktop.typing = client.typing();
                }
                if let Some(place) = of(id, &mut self.all) {
                    self.all[place].hear_of_keys(&told);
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
                    if told == (PointerEvent::Button { button: Button::Middle, down: true }) {
                        (self.all[place].middle, self.all[place].stale) = (true, true);
                    }
                    if let Some(what) = asked(told, &self.desktop.settings) {
                        program.ask_for(what, &mut self.desktop);
                        self.make_stale();
                    }
                    self.all[place].feed(pointed(told, zoom));
                }
            }
            Event::Touch(id, told) => {
                if let Some(place) = of(id, &mut self.all) {
                    let zoom = self.all[place].zoom(program, &self.desktop);
                    self.all[place].feed([touched(told, zoom)]);
                }
            }
            Event::Written(id, told) => {
                if let Some(place) = of(id, &mut self.all) {
                    self.all[place].feed(written(told));
                }
            }
            Event::Carried(id, told) => {
                if let Some(shown) = self.all.iter_mut().find(|shown| shown.id == id)
                    && let Of::Layer(layer) = &shown.of
                {
                    program.carried(layer, told, &mut self.desktop);
                    shown.stale = true;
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
        let blurs = blurs && self.desktop.settings.get(&SIMPLE) != Simple::On;
        let settings = &self.desktop.settings;
        let mut theme = theme(settings.get(&DARK), settings.get(&ACCENT), &settings.get(&FONT), blurs);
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
            let is_heard = shown.listener.as_ref().is_some_and(Listener::is_heard);
            view.ui.ctx.set_accessibility(is_heard);
            let seen = Cell::new(Seen::default());
            let (wanted, fills) = (Cell::new(None), client.fills(shown.id));
            let painted = view.draw(
                scale * zoom,
                |ui| {
                    let begin = begin.map(|_| Instant::now());
                    look.set(match &shown.of {
                        Of::Layer(layer) => program.draw(layer, ui, &mut self.desktop),
                        Of::Popup(_) => program.draw_popup(ui, &mut self.desktop),
                        Of::Window(_) => {
                            let title = Title::new(&self.desktop.settings, &self.desktop.words, fills);
                            let is_middle = std::mem::take(&mut shown.middle);
                            let content = |ui: &mut alovira::Ui<'_>| program.draw_window(ui, &mut self.desktop);
                            let (look, new) = framed(ui, &title, (fills, is_middle), content);
                            wanted.set(new.or(wanted.get()));
                            look
                        }
                    });
                    if is_heard {
                        seen.set(seen_in(ui));
                    }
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
            if is_heard {
                tell(shown, &self.desktop.words, seen.take(), scale * zoom);
            }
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
            let points = |at: Area| enlarged(Look { input: Some(vec![at]), blurred: Vec::new() }, zoom, false).input;
            let caret = painted.text_caret.and_then(|caret| points(area(caret))?.pop());
            client.write_at(shown.id, caret);
            match program.asks() {
                Some(Ask::Copy(files)) => client.copy_files(files),
                Some(Ask::Carry(carried)) => {
                    if client.carry(shown.id, carried)
                        && let Some(view) = &mut shown.view
                    {
                        // As with a window that moves.
                        view.ui.event(Input::Touch(Touch::Canceled, Vec2::ZERO));
                        view.ui.event(Input::PointerUp);
                    }
                }
                None => {}
            }
            client.set_shape(shape_of(painted.cursor));
            shown.waits = true;
            shown.moves = matches!(painted.repaint, Repaint::Now).then_some(now);
            shown.sent = shown.moves.filter(|_| blurs).map(|_| Instant::now());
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
