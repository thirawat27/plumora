//! The pointer, the finger and the keyboard.

use super::*;
use crate::keys::Keys;
use crate::shell::{COMPLETE, POINTER};
use alovira::input::{Key, Touch};
use wayland_client::protocol::wl_keyboard::KeymapFormat;

/// Codes of the kernel for the buttons of a mouse and the Escape key.
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;
const ESCAPE: u32 = 1;
/// To give an icon another name, and to see what can be done with it.
const F2: u32 = 60;
const F5: u32 = 63;
/// With Shift the same as the menu key, for keyboards that do not have that one.
const F10: u32 = 68;
const MENU: u32 = 127;
/// With Windows and Alt it starts the screen reader, also before the login.
const R: u32 = 19;

impl Desktop {
    /// Gives the pointer a picture, while it is over one of the views.
    pub(super) fn look(&mut self, pointer: Pointer) {
        let (serial, now) = self.pointer_now;
        if let Some(device) = self.pointer_look.as_ref().filter(|_| now != Some(pointer)) {
            device.set_shape(serial, pointer);
            self.pointer_now.1 = Some(pointer);
        }
    }

    pub(super) fn tell(&mut self, spot: Option<Spot>, event: Event) {
        let event = match event {
            Event::PointerMoved(at) => Event::PointerMoved(self.in_view(spot, at)),
            Event::Touch(what, at) => Event::Touch(what, self.in_view(spot, at)),
            event => event,
        };
        // The wallpaper is never drawn by an interface, which would take its events away again.
        let spot = spot.filter(|spot| spot.view != View::Wallpaper);
        if let Some(pane) = self.panes.iter_mut().find(|pane| Some(pane.spot) == spot) {
            pane.events.push(event);
        }
    }

    /// The pointer is no longer on any view.
    fn pointer_left(&mut self) {
        self.tell(self.pointed, Event::PointerLeft);
        // If a button is still down there, nobody hears that it is let go. What is dragged goes back.
        if self.touched.is_none() && self.pointed.is_some_and(|spot| spot.view == View::Bar) {
            self.tell(self.pointed, Event::Focus(false));
            self.tell(self.pointed, Event::Focus(true));
        }
        self.use_board(|board| board.let_go(|finger| finger == POINTER));
        self.pointed = None;
        self.used = None;
        self.measure();
    }

    fn lose_pointer(&mut self) {
        let Some(pointer) = self.pointer.take() else { return };
        if let Some(look) = self.pointer_look.take() {
            look.destroy();
        }
        if can_release(&pointer) {
            pointer.release();
        }
        self.pointer_left();
    }

    fn lose_touch(&mut self) {
        self.use_board(|board| board.let_go(|finger| finger != POINTER));
        if let Some((view, _, at)) = self.touched.take() {
            let (spot, at) = self.on_icons(Some(view), at);
            self.tell(spot, Event::Touch(Touch::Canceled, at));
        }
    }

    /// A key goes down, or comes again while it is held.
    pub(super) fn press(&mut self, code: u32, again: bool) {
        self.tell_open(Event::Modifiers(self.modifiers));
        let typed = code;
        let code = self.keys.as_ref().map_or(code, |keys| keys.usual_code(code));
        let held = self.modifiers;
        let is_menu = code == MENU || code == F10 && held.shift;
        if code == ESCAPE && self.shell.popups.has_keys {
            self.shell.leave_popups();
            self.refresh();
        } else if code == ESCAPE && self.shell.step_back() || is_menu && !again && self.shell.offer_by_key() {
            self.refresh();
        } else if code == ESCAPE && self.shell.login.is_none() {
            self.shell.leave_naming();
            let was_in_bar = std::mem::take(&mut self.shell.is_in_bar);
            if self.shell.open.take().is_none() && !was_in_bar {
                // What was open goes first, and the icons stay chosen.
                self.shell.leave_icon();
            }
            self.refresh();
        } else if typed == R && !again && self.shell.login.is_some() && self.is_reader_key() {
            // In a session the compositor knows this key.
            self.shell.toggle_reader();
        } else if (is_menu || matches!(code, F2 | F5)) && !again && self.are_icons_used() {
            // What opens is on the screen of the icons.
            self.come(self.icons_spot());
            match code {
                F2 => self.shell.rename_icon(),
                F5 => self.shell.read_icons(),
                _ => self.shell.offer_icon(),
            }
        } else if is_menu {
            if !again {
                self.press_menu();
            }
        } else if known_key(code) == Some(Key::Tab) && !held.shift && self.completes_line() {
            self.tell_open(Event::Key(COMPLETE));
        } else if held.ctrl
            && !held.alt
            && let Some(letter) = self.keys.as_ref().and_then(|keys| keys.letter_of_shortcut(typed))
        {
            if letter == 'v' && !self.are_icons_used() {
                self.paste_text();
            } else {
                self.tell_open(Event::Key(Key::Char(letter)));
            }
        } else if let Some(known) = known_key(code) {
            // Space also presses a button, which nobody wants again and again.
            if !(again && known == Key::Space) {
                self.tell_open(Event::Key(known));
            }
            if known == Key::Space {
                self.tell_open(Event::Text(" ".to_string()));
            }
        } else if let Some(text) = self.keys.as_ref().and_then(|keys| keys.text(typed)) {
            self.tell_open(Event::Text(text));
        }
    }

    /// Whether there is a line for the Tab key, also one that is not in its field yet.
    fn completes_line(&self) -> bool {
        let mut panes = self.panes.iter();
        let is_text = |event: &Event| matches!(event, Event::Text(_) | Event::Paste(_));
        let is_typed = panes.any(|pane| pane.spot.view == View::Run && pane.events.iter().any(is_text));
        self.shell.completes_line() || self.shell.open == Some(View::Run) && is_typed
    }

    /// Whether a key comes again while it is held. Enter answers a question only once.
    fn is_repeated(&self, code: u32) -> bool {
        let Some(keys) = &self.keys else { return false };
        let usual = keys.usual_code(code);
        usual != ESCAPE && known_key(usual) != Some(Key::Enter) && keys.repeats(code)
    }

    /// Keys are for what is open, or else for the icons if they were clicked last.
    pub(super) fn tell_open(&mut self, event: Event) {
        let icons = || self.are_icons_used().then(|| self.icons_spot()).flatten();
        let thing = || self.typed_thing();
        self.tell(self.keyboard_spot().or_else(icons).or_else(thing), event);
    }

    fn are_icons_used(&self) -> bool {
        self.keyboard_spot().is_none() && self.shell.desk.has_keyboard
    }
}

/// Older compositors do not know the request.
fn can_release(device: &impl Proxy) -> bool {
    device.version() >= 3
}

impl Dispatch<wl_seat::WlSeat, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event {
            use wl_seat::Capability;
            // The last mouse, keyboard or touchscreen can go and come back. The compositor says
            // nothing more through what it gave for the old one, so that is let go.
            if !has.contains(Capability::Pointer) {
                desktop.lose_pointer();
            } else if desktop.pointer.is_none() {
                let pointer = seat.get_pointer(handle, ());
                let pointers = desktop.pointers.as_ref();
                desktop.pointer_look = pointers.map(|pointers| pointers.get_pointer(&pointer, handle, ()));
                desktop.pointer = Some(pointer);
            }
            if !has.contains(Capability::Keyboard) {
                desktop.held = None;
                if let Some(keyboard) = desktop.keyboard.take().filter(can_release) {
                    keyboard.release();
                }
            } else if desktop.keyboard.is_none() {
                desktop.keyboard = Some(seat.get_keyboard(handle, ()));
            }
            if !has.contains(Capability::Touch) {
                desktop.lose_touch();
                if let Some(touch) = desktop.touch.take().filter(can_release) {
                    touch.release();
                }
            } else if desktop.touch.is_none() {
                desktop.touch = Some(seat.get_touch(handle, ()));
            }
            if desktop.shell.has_touch != has.contains(Capability::Touch) {
                desktop.shell.has_touch = has.contains(Capability::Touch);
                desktop.redraw(|view| view == View::Bar);
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let spot = desktop.pointed;
        let view = spot.map(|spot| spot.view);
        let zoom = desktop.shell.zoom;
        let point = |x: f64, y: f64| vec2(x as f32, y as f32) / zoom;
        match event {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => {
                desktop.pointer_now = (serial, None);
                desktop.look(Pointer::Default);
                desktop.pointed = surface.data::<Spot>().copied();
                desktop.come(desktop.pointed);
                desktop.pointer_at = point(surface_x, surface_y);
                desktop.tell(desktop.pointed, Event::PointerMoved(point(surface_x, surface_y)));
            }
            wl_pointer::Event::Leave { .. } => {
                desktop.pointer_left();
            }
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                desktop.pointer_at = point(surface_x, surface_y);
                if view == Some(View::Wallpaper) {
                    // Without a button nothing there follows the pointer.
                    let (spot, at) = desktop.on_icons(spot, desktop.pointer_at);
                    if desktop.is_grabbed {
                        desktop.tell(spot, Event::PointerMoved(at));
                    }
                } else {
                    desktop.tell(spot, Event::PointerMoved(point(surface_x, surface_y)));
                }
                if view == Some(View::Board) {
                    let at = desktop.pointer_at;
                    desktop.use_board(|board| board.moved(POINTER, at));
                }
            }
            wl_pointer::Event::Button { serial, button, state: WEnum::Value(state), .. } => {
                desktop.front.pressed = serial;
                let down = state == wl_pointer::ButtonState::Pressed;
                desktop.transfer.serial = serial;
                if down && button == LEFT {
                    desktop.transfer.press = serial;
                }
                desktop.come(spot);
                let is_free = view == Some(View::Wallpaper);
                let (spot, at) = desktop.on_icons(spot, desktop.pointer_at);
                if down && matches!(view, Some(View::Wallpaper | View::Icons | View::Clock | View::Thing(_)))
                {
                    if !desktop.shell.is_asked() {
                        desktop.shell.open = None;
                    }
                    // Beside the icons, or on their screen, they know themselves what a click means.
                    if spot.is_some_and(|spot| spot.view == View::Wallpaper) {
                        desktop.shell.leave_icon();
                    }
                    desktop.refresh();
                }
                if down {
                    desktop.tell(spot, Event::Modifiers(desktop.modifiers));
                }
                if is_free && (down || desktop.is_grabbed) {
                    desktop.tell(spot, Event::PointerMoved(at));
                }
                if button == LEFT {
                    desktop.is_grabbed = is_free && down;
                }
                match (button, down) {
                    // A key goes down at once, and stays as long as the button.
                    (LEFT, _) if view == Some(View::Board) => {
                        let at = desktop.pointer_at;
                        desktop.use_board(
                            |board| if down { board.down(POINTER, at) } else { board.up(POINTER) },
                        );
                    }
                    (LEFT, true) => desktop.tell(spot, Event::PointerDown),
                    (LEFT, false) => desktop.tell(spot, Event::PointerUp),
                    (RIGHT, true) => desktop.tell(spot, Event::SecondaryClick),
                    (MIDDLE, true) if view == Some(View::Bar) => {
                        let at = desktop.in_view(spot, desktop.pointer_at);
                        desktop.shell.press_wheel(at)
                    }
                    _ => {}
                }
                if is_free && !desktop.is_grabbed {
                    desktop.tell(spot, Event::PointerLeft);
                }
            }
            wl_pointer::Event::Axis { axis: WEnum::Value(axis), value, .. } => {
                let distance = -value as f32;
                let way = if axis == wl_pointer::Axis::HorizontalScroll {
                    vec2(distance, 0.0)
                } else {
                    vec2(0.0, distance)
                };
                if view == Some(View::Bar) {
                    desktop.come(spot);
                    let at = desktop.in_view(spot, desktop.pointer_at);
                    desktop.shell.roll(at, distance);
                } else {
                    desktop.tell(spot, Event::Scroll(way));
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let zoom = desktop.shell.zoom;
        let point = |x: f64, y: f64| vec2(x as f32, y as f32) / zoom;
        match event {
            // Every finger has a key of its own there. Elsewhere only the first one counts.
            wl_touch::Event::Down { surface, id, x, y, .. }
                if surface.data::<Spot>().is_some_and(|spot| spot.view == View::Board) =>
            {
                desktop.use_board(|board| board.down(id, point(x, y)));
            }
            wl_touch::Event::Down { serial, surface, id, x, y, .. } if desktop.touched.is_none() => {
                desktop.front.pressed = serial;
                desktop.transfer.serial = serial;
                if let Some(spot) = surface.data::<Spot>().copied() {
                    desktop.come(Some(spot));
                    desktop.touched = Some((spot, id, point(x, y)));
                    let (spot, at) = desktop.on_icons(Some(spot), point(x, y));
                    desktop.tell(spot, Event::Modifiers(desktop.modifiers));
                    desktop.tell(spot, Event::Touch(Touch::Down, at));
                }
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                desktop.use_board(|board| board.moved(id, point(x, y)));
                if let Some((view, finger, at)) = &mut desktop.touched
                    && *finger == id
                {
                    *at = point(x, y);
                    let (spot, at) = (*view, point(x, y));
                    let (spot, at) = desktop.on_icons(Some(spot), at);
                    desktop.tell(spot, Event::Touch(Touch::Moved, at));
                }
            }
            wl_touch::Event::Up { id, .. } => {
                desktop.use_board(|board| board.up(id));
                if let Some((view, _, at)) = desktop.touched.take_if(|(_, finger, _)| *finger == id) {
                    let (spot, at) = desktop.on_icons(Some(view), at);
                    desktop.tell(spot, Event::Touch(Touch::Up, at));
                }
            }
            wl_touch::Event::Cancel => {
                desktop.lose_touch();
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { format: WEnum::Value(KeymapFormat::XkbV1), fd, size } => {
                desktop.keys = Keys::read(fd, size);
                desktop.follow_keymap();
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                (desktop.rhythm, desktop.held) = (Rhythm::new(rate, delay), None);
            }
            wl_keyboard::Event::Key {
                serial,
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                desktop.transfer.serial = serial;
                desktop.front.pressed = serial;
                if desktop.record(key, true) {
                    desktop.held = None;
                    return;
                }
                desktop.press(key, false);
                // Another key such as Shift does not end the one that is held.
                if desktop.is_repeated(key) {
                    desktop.held = Held::new(key, desktop.shell.open, desktop.rhythm, Instant::now());
                }
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Released), .. } => {
                desktop.record(key, false);
                desktop.held = desktop.held.filter(|held| !held.is(key));
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                desktop.hear_layout(group);
                desktop.hold_modifiers(mods_depressed | mods_latched | mods_locked);
                if let Some(keys) = &mut desktop.keys {
                    keys.hold(mods_depressed, mods_latched, mods_locked, group);
                    desktop.modifiers = keys.modifiers();
                    if let Some(login) = &mut desktop.shell.login {
                        login.layout = keys.layout();
                        // The second modifier is Caps Lock in every layout.
                        login.capitals = mods_locked & 2 != 0;
                        desktop.refresh();
                    }
                    // Only what is open wants to know: Shift alone draws nothing on the desktop.
                    if desktop.shell.open.is_some() {
                        desktop.tell_open(Event::Modifiers(desktop.modifiers));
                    }
                }
                desktop.record_held();
            }
            wl_keyboard::Event::Enter { surface, .. } => {
                let (spot, _) = desktop.on_icons(surface.data::<Spot>().copied(), Vec2::ZERO);
                desktop.reach(spot);
                desktop.shell.desk.has_keyboard = spot.is_some_and(|spot| spot.view == View::Icons);
                if let Some(View::Thing(id)) = spot.map(|spot| spot.view) {
                    desktop.shell.things.has_keyboard = Some(id);
                    desktop.tell(desktop.typed_thing(), Event::Focus(true));
                }
            }
            // Something else has the keyboard now, such as a program that was clicked.
            wl_keyboard::Event::Leave { surface, .. } => {
                desktop.held = None;
                desktop.reach(None);
                let had_icons = std::mem::take(&mut desktop.shell.desk.has_keyboard);
                if desktop.shell.things.has_keyboard.is_some() {
                    desktop.tell(desktop.typed_thing(), Event::Focus(false));
                    desktop.shell.things.has_keyboard = None;
                    desktop.shell.follow_notes(true);
                }
                // One that was closed does not count: the same view may be open elsewhere now.
                let pane = desktop.panes.iter().find(|pane| pane.surface == surface);
                let view = pane.map(|pane| pane.spot.view);
                if view == Some(View::Popups) {
                    desktop.shell.leave_popups();
                }
                if view == Some(View::Bar) && desktop.shell.put_back() {
                    desktop.refresh();
                }
                let is_of_icons = had_icons && matches!(desktop.shell.open, Some(View::Choices | View::Page));
                if is_of_icons && desktop.shell.is_asked() {
                    // The question stays, and takes the keyboard itself from now on.
                    desktop.shell.page_moved = true;
                    desktop.refresh();
                }
                if (view.is_some() && view == desktop.shell.open || is_of_icons)
                    && desktop.shell.login.is_none()
                    && !desktop.shell.is_asked()
                {
                    desktop.shell.open = None;
                    desktop.refresh();
                }
            }
            _ => {}
        }
    }
}

/// Keys that mean the same on every keyboard.
fn known_key(code: u32) -> Option<Key> {
    Some(match code {
        14 => Key::Backspace,
        15 => Key::Tab,
        28 | 96 => Key::Enter,
        57 => Key::Space,
        102 => Key::Home,
        103 => Key::Up,
        104 => Key::PageUp,
        105 => Key::Left,
        106 => Key::Right,
        107 => Key::End,
        108 => Key::Down,
        109 => Key::PageDown,
        111 => Key::Delete,
        _ => return None,
    })
}
