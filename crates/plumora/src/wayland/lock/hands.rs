//! The keys, the pointer and the fingers on the lock. Letters go into the memory of the password and nowhere else:
//! the interface never gets one.

use super::screens::On;
use super::*;
use crate::lock::secret::wipe;
use crate::shell::{Board, Layout, POINTER, Typed};
use alovira::input::{Event, Key, Touch};
use wayland_client::protocol::wl_keyboard::{KeyState, KeymapFormat};
use wayland_client::{Dispatch, QueueHandle, WEnum};

/// The code of the kernel for the main button of a mouse.
const LEFT: u32 = 0x110;

/// Ctrl, Alt and the key of the logo, as every keymap counts them. AltGr is another one.
const SHORTCUTS: u32 = 1 << 2 | 1 << 3 | 1 << 6;

/// What a key does here.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Known(Key),
    Clear,
    Letter,
}

/// By the symbol, and not by the place of the key as elsewhere: a person whose keymap has Backspace on Caps Lock must get
/// in too, and so must a program that types for somebody.
fn does(symbol: u32) -> Does {
    Does::Known(match symbol {
        0xFF1B => return Does::Clear,
        0xFF08 | 0xFFFF => Key::Backspace,
        0xFF09 | 0xFE20 => Key::Tab,
        0xFF0D | 0xFF8D | 0xFE34 => Key::Enter,
        0x20 => Key::Space,
        0xFF50 => Key::Home,
        0xFF51 => Key::Left,
        0xFF52 => Key::Up,
        0xFF53 => Key::Right,
        0xFF54 => Key::Down,
        0xFF57 => Key::End,
        _ => return Does::Letter,
    })
}

impl Lock {
    /// A key goes down, or comes again while it is held.
    fn press(&mut self, code: u32, is_board: bool, now: Instant) {
        let is_at_field = self.is_at_field();
        match self.does(code, is_board) {
            Does::Known(Key::Enter) if is_at_field => self.enter(now),
            Does::Known(Key::Backspace) => {
                self.secret.pop();
                self.forget_accent();
                self.go_on(now);
            }
            Does::Known(key) if key != Key::Space || !is_at_field => self.tell_used(Event::Key(key), now),
            Does::Clear => {
                self.secret.clear();
                self.forget_accent();
                self.talk.forget();
                self.go_on(now);
            }
            // A shortcut of the desktop, pressed out of habit, is not a letter.
            Does::Letter if !is_board && self.held[0] & SHORTCUTS != 0 => {}
            _ => {
                let keys = if is_board { &self.board_keys } else { &self.keys };
                let Some(keys) = keys else { return };
                let mut text = [0; 64];
                let length = keys.text_into(code, self.accents.as_ref(), &mut text);
                if length > 0 {
                    self.secret.push(&text[..length]);
                    self.go_on(now);
                }
                wipe(&mut text);
            }
        }
    }

    fn does(&self, code: u32, is_board: bool) -> Does {
        let keys = if is_board { &self.board_keys } else { &self.keys };
        does(keys.as_ref().map_or(0, |keys| keys.symbol_now(code)))
    }

    /// Something in the field has changed, so what was wrong counts no more.
    fn go_on(&mut self, now: Instant) {
        self.typed = (!self.secret.is_empty()).then_some(now);
        self.talk.failure = None;
        if let Some(locked) = self.shell.as_mut().and_then(|shell| shell.locked.as_mut()) {
            locked.back_to_field |= !locked.is_at_field;
        }
        // Escape in an empty field changes nothing else that can be seen.
        self.redraw(now);
    }

    fn is_at_field(&self) -> bool {
        let locked = self.shell.as_ref().and_then(|shell| shell.locked.as_ref());
        locked.is_none_or(|locked| locked.is_at_field)
    }

    /// Asks PAM about what was typed.
    pub(super) fn enter(&mut self, now: Instant) {
        self.talk.enter(&mut self.secret, now);
        self.typed = self.typed.filter(|_| !self.secret.is_empty());
        self.forget_accent();
    }

    /// One that waits would change the first letter of the next password.
    pub(super) fn forget_accent(&self) {
        if let Some(accents) = &self.accents {
            accents.reset();
        }
    }

    pub(super) fn repeat(&mut self, now: Instant) {
        if let Some(code) = self.again.as_mut().and_then(|held| held.again(self.rhythm, now)) {
            self.press(code, false, now);
        }
    }

    /// Whether a key comes again while it is held.
    fn is_repeated(&self, code: u32) -> bool {
        // Space also presses a button, which nobody wants again and again.
        let is_repeated = match self.does(code, false) {
            Does::Clear | Does::Known(Key::Enter) => false,
            Does::Known(Key::Space) => self.is_at_field(),
            _ => true,
        };
        is_repeated && self.keys.as_ref().is_some_and(|keys| keys.repeats(code))
    }

    fn tell_used(&mut self, event: Event, now: Instant) {
        if let Some(number) = self.used {
            self.tell(number, event, now);
        }
    }

    fn tell(&mut self, number: u32, event: Event, now: Instant) {
        // The screensaver has nothing to press, and in the rough look nobody takes these away.
        if self.saver.is_none()
            && !self.is_rough
            && let Some(screen) = self.screen(number)
        {
            screen.events.push(event);
            screen.due = Some(now);
        }
    }

    /// The person is at this screen now, which gets the card.
    fn come(&mut self, number: u32, now: Instant) {
        if self.used != Some(number) {
            self.used = Some(number);
            self.use_board(|board| board.let_go(|_| true));
            self.redraw(now);
        }
    }

    /// The layout after this one, only for the lock. The desktop finds its own again.
    pub(super) fn next_layout(&mut self) {
        let Some(count) = self.keys.as_ref().map(|keys| keys.names().len() as u32).filter(|count| *count > 0)
        else {
            return;
        };
        let next = (self.layout.unwrap_or(self.held[3]) + 1) % count;
        self.set_layout(next);
        if let Some(board) = self.shell.as_mut().and_then(|shell| shell.board.as_mut()) {
            board.turn_to(next);
        }
    }

    fn set_layout(&mut self, layout: u32) {
        self.layout = Some(layout);
        self.hold();
    }

    fn hold(&mut self) {
        let [held, latched, locked, layout] = self.held;
        if let Some(keys) = &mut self.keys {
            keys.hold(held, latched, locked, self.layout.unwrap_or(layout));
        }
    }

    pub(super) fn toggle_board(&mut self) {
        let layout = self.layout.unwrap_or(self.held[3]);
        // A tablet has no real one.
        let keys = self.keys.as_ref().and_then(Keys::again).or_else(Keys::of_session);
        let Some(shell) = &mut self.shell else { return };
        if shell.board.take().is_some() {
            return;
        }
        if let Some(keys) = keys {
            let mut board = Board::default();
            board.begin(Layout::all_of(&keys), layout);
            (shell.board, self.board_keys) = (Some(board), Some(keys));
        }
    }

    fn use_board(&mut self, use_it: impl FnOnce(&mut Board) -> bool) -> bool {
        let board = self.shell.as_mut().and_then(|shell| shell.board.as_mut());
        let is_used = board.is_some_and(use_it);
        if is_used {
            self.redraw(Instant::now());
        }
        is_used
    }

    /// Types what was pressed on the keyboard on the screen.
    pub(super) fn follow_board(&mut self, now: Instant) {
        let Some(board) = self.shell.as_mut().and_then(|shell| shell.board.as_mut()) else { return };
        let (typed, is_over, layout) = (std::mem::take(&mut board.typed), board.is_over, board.layout());
        if is_over {
            self.toggle_board();
        }
        if typed.is_empty() {
            return;
        }
        for typed in typed {
            match typed {
                Typed::State(held, layout) => {
                    if let Some(keys) = &mut self.board_keys {
                        keys.hold(held, 0, 0, layout);
                    }
                }
                Typed::Key(code, true) => self.press(code, true, now),
                Typed::Key(_, false) => {}
            }
        }
        if layout != self.layout.unwrap_or(self.held[3]) {
            self.set_layout(layout);
        }
        self.redraw(now);
    }

    /// Gives the pointer a picture, or takes it away.
    pub(super) fn look(&mut self, shape: Option<Shape>) {
        let (serial, now) = self.pointer_now;
        if now == shape {
            return;
        }
        match (shape, &self.pointer_look, &self.pointer) {
            (Some(shape), Some(device), _) => device.set_shape(serial, shape),
            (None, _, Some(pointer)) => pointer.set_cursor(serial, None, 0, 0),
            _ => {}
        }
        self.pointer_now.1 = shape;
    }

    /// A place on a screen, in the points of what is drawn there.
    fn place(&mut self, number: u32, x: f64, y: f64) -> Vec2 {
        let wanted = self.factor;
        let factor = self.screen(number).map_or(1.0, |screen| screen.factor(wanted));
        vec2(x as f32, y as f32) / factor
    }

    fn point(&mut self, number: u32, at: Vec2, now: Instant) {
        self.pointed = Some((number, at));
        if self.saver.as_mut().is_some_and(|saver| !saver.is_moved(number, at)) {
            return;
        }
        if self.stir(now) {
            return;
        }
        self.come(number, now);
        self.use_board(|board| board.moved(POINTER, at));
        self.tell(number, Event::PointerMoved(at), now);
    }

    fn lose_pointer(&mut self) {
        if let Some((number, _)) = self.pointed.take() {
            self.tell(number, Event::PointerLeft, Instant::now());
        }
        self.pressed = false;
        self.use_board(|board| board.let_go(|finger| finger == POINTER));
    }

    fn lose_touch(&mut self) {
        self.use_board(|board| board.let_go(|finger| finger != POINTER));
        if let Some((number, _, at)) = self.touched.take() {
            self.tell(number, Event::Touch(Touch::Canceled, at), Instant::now());
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Lock {
    fn event(
        lock: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        use wl_seat::Capability;
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event else { return };
        // Older compositors do not know the request.
        let can_release = seat.version() >= 3;
        if !has.contains(Capability::Pointer) {
            lock.lose_pointer();
            if let Some(look) = lock.pointer_look.take() {
                look.destroy();
            }
            if let Some(pointer) = lock.pointer.take().filter(|_| can_release) {
                pointer.release();
            }
        } else if lock.pointer.is_none() {
            let pointer = seat.get_pointer(handle, ());
            lock.pointer_look = lock.pointers.as_ref().map(|all| all.get_pointer(&pointer, handle, ()));
            lock.pointer = Some(pointer);
        }
        if !has.contains(Capability::Keyboard) {
            lock.again = None;
            if let Some(keyboard) = lock.keyboard.take().filter(|_| can_release) {
                keyboard.release();
            }
        } else if lock.keyboard.is_none() {
            lock.keyboard = Some(seat.get_keyboard(handle, ()));
        }
        if !has.contains(Capability::Touch) {
            lock.lose_touch();
            if let Some(touch) = lock.touch.take().filter(|_| can_release) {
                touch.release();
            }
        } else if lock.touch.is_none() {
            lock.touch = Some(seat.get_touch(handle, ()));
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Lock {
    fn event(
        lock: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let now = Instant::now();
        match event {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => {
                let Some(on) = surface.data::<On>().copied() else { return };
                lock.pointer_now = (serial, Some(Shape::Wait));
                lock.look(lock.saver.is_none().then_some(Shape::Default));
                let at = lock.place(on.screen, surface_x, surface_y);
                // The compositor says it by itself when the lock comes: nobody has moved anything.
                lock.pointed = Some((on.screen, at));
                if let Some(saver) = &mut lock.saver {
                    saver.is_moved(on.screen, at);
                } else {
                    lock.come(on.screen, now);
                    lock.tell(on.screen, Event::PointerMoved(at), now);
                }
            }
            wl_pointer::Event::Leave { .. } => lock.lose_pointer(),
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                if let Some((number, _)) = lock.pointed {
                    let at = lock.place(number, surface_x, surface_y);
                    lock.point(number, at, now);
                }
            }
            wl_pointer::Event::Button { button, state: WEnum::Value(state), .. } => {
                let is_down = state == wl_pointer::ButtonState::Pressed;
                let Some((number, at)) = lock.pointed else { return };
                if is_down {
                    if lock.stir(now) || button != LEFT || lock.use_board(|board| board.down(POINTER, at)) {
                        return;
                    }
                    lock.pressed = true;
                    lock.tell(number, Event::PointerDown, now);
                } else if button == LEFT {
                    lock.use_board(|board| board.up(POINTER));
                    if std::mem::take(&mut lock.pressed) {
                        lock.tell(number, Event::PointerUp, now);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for Lock {
    fn event(
        lock: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let now = Instant::now();
        match event {
            wl_touch::Event::Down { surface, id, x, y, .. } => {
                let Some(on) = surface.data::<On>().copied() else { return };
                if lock.stir(now) {
                    return;
                }
                lock.come(on.screen, now);
                let at = lock.place(on.screen, x, y);
                // Every finger has a key of its own there. Elsewhere only the first one counts.
                if !lock.use_board(|board| board.down(id, at)) && lock.touched.is_none() {
                    lock.touched = Some((on.screen, id, at));
                    lock.tell(on.screen, Event::Touch(Touch::Down, at), now);
                }
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                let Some(number) = lock.touched.map(|(number, ..)| number).or(lock.used) else { return };
                let at = lock.place(number, x, y);
                lock.use_board(|board| board.moved(id, at));
                if let Some((_, _, known)) = lock.touched.as_mut().filter(|(_, finger, _)| *finger == id) {
                    *known = at;
                    lock.tell(number, Event::Touch(Touch::Moved, at), now);
                }
            }
            wl_touch::Event::Up { id, .. } => {
                lock.use_board(|board| board.up(id));
                if let Some((number, _, at)) = lock.touched.take_if(|(_, finger, _)| *finger == id) {
                    lock.tell(number, Event::Touch(Touch::Up, at), now);
                }
            }
            wl_touch::Event::Cancel => lock.lose_touch(),
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Lock {
    fn event(
        lock: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let now = Instant::now();
        match event {
            wl_keyboard::Event::Keymap { format: WEnum::Value(KeymapFormat::XkbV1), fd, size } => {
                lock.keys = Keys::read(fd, size);
                lock.layout = None;
                lock.hold();
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                (lock.rhythm, lock.again) = (Rhythm::new(rate, delay), None);
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(KeyState::Pressed), .. } => {
                // What ends the screensaver is not a letter of the password.
                if lock.stir(now) {
                    return;
                }
                lock.press(key, false, now);
                if lock.is_repeated(key) {
                    lock.again = Held::new(key, None, lock.rhythm, now);
                }
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(KeyState::Released), .. } => {
                lock.again = lock.again.filter(|held| !held.is(key));
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                // Whoever changes the layout with keys means it here too.
                if lock.held[3] != group {
                    lock.layout = None;
                }
                lock.held = [mods_depressed, mods_latched, mods_locked, group];
                lock.hold();
            }
            wl_keyboard::Event::Leave { .. } => lock.again = None,
            _ => {}
        }
    }
}
