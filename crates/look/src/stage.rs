//! Keeps the layers of a program on the screens, and draws them when something changes.

use std::cell::Cell;
use std::time::{Duration, Instant};

use alovira::context::{Command, Repaint};
use alovira::input::Event as Input;
use plumora_link::Frame;
use plumora_settings::{ACCENT, BARS, BLUR, CONTRAST, DARK, FONT, READER, SIMPLE, STILL, Simple};
use plumora_surface::{Area, Button, Client, Deed, Event, Key, KeyEvent, LayerId, Look, PointerEvent};

use crate::access::{Listener, Readers, Seen};
use crate::arrival::{is_there, rise};
use crate::asked::{do_asked, follow_popup, id_of};
use crate::desktop::Desktop;
use crate::graphics::Graphics;
use crate::heard::{follow, hear, seen_in, tell};
use crate::inputs::{asked, pointed, pressed, shape_of, touched, written};
use crate::late::{Lateness, catching_up};
use crate::parts::area;
use crate::program::{Program, rests};
use crate::shown::{Of, Shown, close, enlarged};
use crate::theme::theme;
use crate::widgets::said;
use crate::window::{Title, Wanted, beside_bars, fitting, framed};

/// When a layer that could not be drawn is tried again.
const AGAIN: Duration = Duration::from_millis(500);

/// Runs until the window manager ends, somebody closes the window, or the program rests.
pub fn run(program: &mut impl Program) -> Result<(), String> {
    run_on(&mut Client::connect().map_err(|error| error.to_string())?, program)
}

/// The same with a connection that goes on after it. Nothing of the program is on the screens then.
pub fn run_on(client: &mut Client, program: &mut impl Program) -> Result<(), String> {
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
    if program.takes_files() {
        client.take_files();
    }
    (stage.desktop.screens, stage.desktop.windows) = (client.screens(), client.windows());
    stage.follow(client, program);
    if let Some(mut window) = program.window(&stage.desktop) {
        window.size = fitting(&window, &beside_bars(&stage.desktop.screens, &stage.desktop.settings.get(&BARS)));
        let id = client.open_window(&window).ok_or("the window manager has no windows")?;
        stage.all.push(Shown::new(Of::Window(window), id));
    }
    while !stage.ended && !program.is_done() {
        stage.follow_title(client, program);
        stage.draw(client, program)?;
        if program.is_done() {
            break;
        }
        stage.follow(client, program);
        if follow_popup(&mut stage.all, &stage.desktop, client, program) {
            stage.make_stale();
        }
        if !program.shows_windows(&stage.desktop) && !stage.all.iter().any(|shown| matches!(shown.of, Of::Popup(_))) {
            stage.desktop.watch(Vec::new());
        }
        if let Some(shown) = stage.all.iter().find(|shown| matches!(shown.of, Of::Window(_))) {
            client.claim_keys(shown.id, program.wants_keys());
        }
        stage.desktop.follow(program.topics());
        stage.desktop.tell(client);
        if program.asks_for_times() {
            stage.desktop.ask_for_times(client);
        }
        let due = stage.all.iter().filter(|shown| !shown.waits).filter_map(|shown| shown.due);
        let due = due.chain(stage.desktop.due()).chain(rests(client, &stage.desktop, program)).min();
        follow(&mut stage.readers, stage.desktop.settings.get(&READER), &mut stage.all);
        let files = stage.desktop.files().into_iter().chain(program.bell());
        let files: Vec<_> = files.chain(stage.readers.as_ref().map(Readers::bell)).collect();
        let events = client.wait(due, &files).map_err(|error| error.to_string())?;
        drop(files);
        if events.contains(&Event::Refused) {
            return Err("another program has locked the screens".to_string());
        }
        for event in events {
            stage.take(client, program, event);
        }
        if stage.readers.as_ref().is_some_and(|readers| hear(readers, &mut stage.all)) {
            stage.make_stale();
        }
        stage.look_at_time(Instant::now());
        stage.hear(client, program);
        if program.listen(&mut stage.desktop) {
            stage.follow(client, program);
            stage.make_stale();
        }
        if stage.desktop.unlocks {
            return client.unlock().map_err(|error| error.to_string());
        }
        stage.ended |= rests(client, &stage.desktop, program).is_some_and(|rests| rests <= Instant::now());
    }
    close(stage.all, client);
    Ok(())
}

/// As fast as the library can. With less motion it only shortens it, but everything is to be at its place at once.
const AT_ONCE: f32 = 10.0;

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
            Of::Popup(popup) => popup.on.as_ref().is_none_or(|on| wanted.contains(on)),
            Of::Window(_) => true,
        };
        // The popup is the last one, and has to go before its layer.
        let (mut is_other, mut gone, is_still) = (false, Vec::new(), self.desktop.settings.get(&STILL));
        while let Some(place) = self.all.iter().rposition(|shown| !stays(shown)) {
            let Shown { id, of, .. } = self.all.remove(place);
            is_other = true;
            let Of::Layer(layer) = of else {
                client.close(id);
                continue;
            };
            if layer.can_fade() && !is_still && !wanted.iter().any(|next| next.follows(&layer)) {
                client.fade(id);
            } else {
                client.close(id);
            }
            gone.push(layer);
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
                if program.takes_everything(&layer) {
                    client.take_everything(id);
                }
                // The layers come before the popup.
                let is_next = gone.iter().any(|gone| layer.follows(gone));
                self.all.insert(0, Shown::new(Of::Layer(layer), id));
                self.all[0].is_next = is_next;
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

    fn take(&mut self, client: &mut Client, program: &mut impl Program, event: Event) {
        let of = |id: LayerId, all: &mut Vec<Shown>| all.iter().position(|shown| shown.id == id);
        match event {
            Event::Screens => {
                self.desktop.screens = client.screens();
                self.follow(client, program);
            }
            Event::Windows | Event::Spaces => {
                (self.desktop.windows, self.desktop.spaces) = (client.windows(), client.spaces());
                program.see_windows(&mut self.desktop);
                self.make_stale_for(program);
            }
            Event::Times => self.desktop.tell_times(client.times()),
            Event::Blur => self.make_stale(),
            Event::Locked => program.locked(),
            Event::Refused => {}
            Event::Menu => {
                program.ask_for_menu(&mut self.desktop);
                self.follow(client, program);
                self.make_stale_for(program);
            }
            Event::Asked(what) => {
                program.ask_for(&what, &mut self.desktop);
                self.follow(client, program);
                self.make_stale_for(program);
            }
            Event::Choosing => {
                self.desktop.choosing = client.choosing().cloned();
                self.follow(client, program);
                self.make_stale_for(program);
            }
            Event::WindowMenu(wanted) => {
                program.ask_for_window_menu(wanted, &mut self.desktop);
                self.follow(client, program);
                self.make_stale_for(program);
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
                let is_on = |shown: &Shown| matches!(&shown.of, Of::Popup(popup) if id_of(&self.all, popup.on.as_ref()) == Some(id));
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
                if let KeyEvent::Pressed { key: Some(Key::Function(number)), .. } = told {
                    self.desktop.function = Some(number);
                }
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
            Event::Writes(is) => {
                program.writes(is, &mut self.desktop);
                self.follow(client, program);
                self.make_stale();
            }
            Event::Carried(id, told) => {
                if let Some(shown) = self.all.iter_mut().find(|shown| shown.id == id) {
                    match &shown.of {
                        Of::Layer(layer) => program.carried(layer, told, &mut self.desktop),
                        Of::Window(_) => program.carried_in_window(told, &mut self.desktop),
                        Of::Popup(_) => return,
                    }
                    shown.stale = true;
                }
            }
            Event::Brought(_) => {
                if let Some(brought) = client.brought() {
                    program.brought(brought, &mut self.desktop);
                    self.make_stale();
                }
            }
            Event::PastedFiles(_) => {
                if let Some((files, is_cut)) = client.pasted_files() {
                    program.pasted(files, is_cut, &mut self.desktop);
                    self.make_stale();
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

    /// After something of the windows, or a key for any of the programs.
    fn make_stale_for(&mut self, program: &impl Program) {
        if program.shows_change(&self.desktop) {
            self.make_stale();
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
        theme.words = said(&self.desktop.words);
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
                    let view = none.insert(self.graphics.view(target, pixels, theme.clone())?);
                    if shown.is_next {
                        is_there(&mut view.ui.ctx);
                    }
                    view
                }
            };
            let now = Instant::now();
            let speed =
                if theme.reduce_motion { AT_ONCE } else { shown.moves.map_or(1.0, |last| catching_up(now - last)) };
            view.ui.ctx.theme.motion_speed = speed;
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
                        Of::Layer(layer) => {
                            self.desktop.middle = std::mem::take(&mut shown.middle);
                            program.draw(layer, ui, &mut self.desktop)
                        }
                        Of::Popup(_) => rise(ui, |ui| program.draw_popup(ui, &mut self.desktop)),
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
            do_asked(client, shown, program.asks());
            client.set_shape(shape_of(painted.cursor));
            shown.waits = true;
            let is_more = shown.go_on();
            shown.moves = matches!(painted.repaint, Repaint::Now).then_some(now);
            shown.sent = shown.moves.filter(|_| blurs).map(|_| Instant::now());
            (shown.stale, shown.due) = match painted.repaint {
                Repaint::Now => (true, None),
                Repaint::After(wait) => (is_more, Instant::now().checked_add(wait)),
                Repaint::Wait => (is_more, None),
            };
        }
        Ok(())
    }
}
