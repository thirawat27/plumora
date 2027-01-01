//! The keyboard: which keys are pressed on a layer, and what they write.

use std::fmt::{self, Debug, Formatter};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;
use std::time::{Duration, Instant};

use wayland_client::protocol::wl_keyboard::{self, KeyState, KeymapFormat, WlKeyboard};
use wayland_client::protocol::wl_seat::{Capability, WlSeat};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle, WEnum};
use xkbcommon::xkb::{self, Keycode, Keymap, Keysym};

use crate::combination::{Claim, Held, combination};
use crate::layer::LayerId;

/// A key by what it does in the layout of the person, and not by where it lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// In lower case.
    Char(char),
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// F1 to F12.
    Function(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    /// From now on the keys are for this layer.
    Came,
    Left,
    Held(Held),
    /// Again and again while it is held.
    Pressed {
        key: Option<Key>,
        /// What it writes.
        text: Option<char>,
    },
}

/// What somebody who types a password has to know, because they do not see it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typing {
    /// The name of the layout, if there is more than one.
    pub layout: Option<String>,
    pub caps: bool,
}

/// The answers before a key may come again. A window manager that was busy may give the first one before it has looked at
/// the keyboard itself. Whatever had happened until then comes before the second one.
#[derive(Debug)]
pub(crate) enum KeyAgain {
    First,
    Second,
}

#[derive(Debug, Default)]
pub(crate) struct Keyboard {
    device: Option<WlKeyboard>,
    /// The layer that has the keys.
    on: Option<LayerId>,
    layout: Option<Layout>,
    /// How long a key is held before it comes again, and how long from there to the next time. Nothing if it does not.
    pace: Option<(Duration, Duration)>,
    /// The key that is held, and when it comes again.
    held: Option<(u32, Instant)>,
    /// The window manager was asked for the rest of its news, before the key comes again.
    is_asked: bool,
    /// What was pressed last, with what was held.
    last: Option<String>,
    /// The number on that key, if it was pressed alone.
    number: Option<u8>,
    /// The window that gets all keys.
    pub(crate) claim: Option<(LayerId, Claim)>,
    /// The key with the logo is held, and nothing was pressed after it.
    logo: bool,
    /// It was pressed and let go alone. While a layer has the keyboard the window manager leaves that to it.
    tapped: bool,
}

struct Layout {
    keys: Keymap,
    now: xkb::State,
}

impl Debug for Layout {
    fn fmt(&self, to: &mut Formatter) -> fmt::Result {
        to.write_str("Layout")
    }
}

/// No layout is larger.
const LARGEST: usize = 4 << 20;

impl Keyboard {
    /// The seat has a keyboard, or has none any more.
    pub(crate) fn follow<S>(&mut self, seat: &WlSeat, has: Capability, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlKeyboard, ()> + 'static,
    {
        if !has.contains(Capability::Keyboard) {
            if let Some(device) = self.device.take() {
                device.release();
            }
            *self = Self::default();
        } else if self.device.is_none() {
            self.device = Some(seat.get_keyboard(handle, ()));
        }
    }

    /// What an event says, and for which layer. `layer_of` knows to which one a surface belongs.
    pub(crate) fn told(
        &mut self,
        event: wl_keyboard::Event,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, KeyEvent)> {
        let told = match event {
            wl_keyboard::Event::Keymap { format: WEnum::Value(KeymapFormat::XkbV1), fd, size } => {
                self.layout = Layout::read(fd, size as usize);
                self.held = None;
                return None;
            }
            wl_keyboard::Event::Enter { surface, .. } => {
                self.on = layer_of(&surface);
                KeyEvent::Came
            }
            wl_keyboard::Event::Leave { .. } => {
                (self.held, self.logo) = (None, false);
                return self.on.take().map(|id| (id, KeyEvent::Left));
            }
            wl_keyboard::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                let layout = self.layout.as_mut()?;
                layout.now.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                KeyEvent::Held(layout.held())
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                let pace = |rate: u32| {
                    (Duration::from_millis(delay.max(0).unsigned_abs().into()), Duration::from_secs(1) / rate)
                };
                self.pace = u32::try_from(rate).ok().filter(|rate| *rate > 0).map(pace);
                return None;
            }
            wl_keyboard::Event::Key { key, state: WEnum::Value(is), .. } => {
                let is_logo = self.layout.as_ref().is_some_and(|layout| layout.is_logo(key));
                self.tapped |= is_logo && self.logo && is == KeyState::Released;
                self.logo = is_logo && is == KeyState::Pressed;
                if is != KeyState::Pressed {
                    self.held = self.held.filter(|(held, _)| *held != key);
                    return None;
                }
                let layout = self.layout.as_ref()?;
                // Another key takes its place, but Shift does not.
                if layout.comes_again(key) {
                    self.held = self.pace.map(|(wait, _)| (key, Instant::now() + wait));
                }
                self.last = combination(layout.held(), layout.plain(key));
                self.number = layout.number(key);
                layout.pressed(key)
            }
            _ => return None,
        };
        self.on.map(|id| (id, told))
    }

    /// Whether somebody has tapped the key with the logo since the last time.
    pub(crate) fn was_tapped(&mut self) -> bool {
        std::mem::take(&mut self.tapped)
    }

    pub(crate) fn typing(&self) -> Typing {
        self.layout.as_ref().map(Layout::typing).unwrap_or_default()
    }

    /// Such as `super+shift+left`. Nothing for a key that only counts together with others.
    pub(crate) fn last(&self) -> Option<&str> {
        self.last.as_deref()
    }

    /// From 1 to 9, whatever that key writes in the layout.
    pub(crate) fn number(&self) -> Option<u8> {
        self.number
    }

    /// When the key that is held comes again.
    pub(crate) fn due(&self) -> Option<Instant> {
        self.on.and(self.held).filter(|_| !self.is_asked).map(|(_, due)| due)
    }

    /// Whether the window manager is to be asked now. Somebody may have let go of the key long ago, and only the news of
    /// it still waits because a picture took its time.
    pub(crate) fn asks(&mut self, now: Instant) -> bool {
        let asks = self.due().is_some_and(|due| due <= now);
        self.is_asked |= asks;
        asks
    }

    /// After the answer to that.
    pub(crate) fn again(&mut self, now: Instant) -> Option<(LayerId, KeyEvent)> {
        self.is_asked = false;
        let (key, _) = self.held.filter(|(_, due)| *due <= now)?;
        // What was missed while the program was busy does not come all at once.
        self.held = self.pace.map(|(_, step)| (key, now + step));
        Some((self.on?, self.layout.as_ref()?.again(key)))
    }
}

impl Layout {
    fn read(file: OwnedFd, size: usize) -> Option<Self> {
        let mut bytes = vec![0; size.min(LARGEST)];
        File::from(file).read_exact_at(&mut bytes, 0).ok()?;
        let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
        bytes.truncate(end);
        Self::from_text(String::from_utf8(bytes).ok()?)
    }

    fn from_text(text: String) -> Option<Self> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keys = Keymap::new_from_string(&context, text, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS)?;
        Some(Self { now: xkb::State::new(&keys), keys })
    }

    /// Enter and Escape do not. What they open or close may bring something else to the same place, and that would hear
    /// them as well while somebody only holds the key for a moment too long.
    fn comes_again(&self, key: u32) -> bool {
        let is = key_of(self.now.key_get_one_sym(code(key)));
        self.keys.key_repeats(code(key)) && !matches!(is, Some(Key::Enter | Key::Escape))
    }

    /// The same while it is held. A space is written again, but it does not press a button again.
    fn again(&self, key: u32) -> KeyEvent {
        match self.pressed(key) {
            KeyEvent::Pressed { key: Some(Key::Char(' ')), text } => KeyEvent::Pressed { key: None, text },
            other => other,
        }
    }

    fn is_logo(&self, key: u32) -> bool {
        matches!(self.now.key_get_one_sym(code(key)), Keysym::Super_L | Keysym::Super_R)
    }

    fn pressed(&self, key: u32) -> KeyEvent {
        let text = self.now.key_get_utf8(code(key)).chars().next().filter(|sign| !sign.is_control());
        let held = self.held();
        // Together with these it is no text.
        let is_command = held.ctrl || held.alt || held.logo;
        let text = text.filter(|_| !is_command);
        let latin = if is_command { self.latin(key) } else { None };
        KeyEvent::Pressed { key: latin.or_else(|| key_of(self.now.key_get_one_sym(code(key)))), text }
    }

    /// Where the layout writes no Latin letters, a shortcut is meant as another one writes it: the C of Ctrl+C is where
    /// Thai has another sign. Without such a layout it is the place on an American keyboard.
    fn latin(&self, key: u32) -> Option<Key> {
        let sign = |layout| self.keys.key_get_syms_by_level(code(key), layout, 0).first().copied().and_then(key_of);
        let now = self.now.key_get_layout(code(key));
        if !matches!(sign(now), Some(Key::Char(sign)) if !sign.is_ascii()) {
            return None;
        }
        let others = (0..self.keys.num_layouts_for_key(code(key))).filter_map(sign);
        let mut others = others.filter(|key| matches!(key, Key::Char(sign) if sign.is_ascii()));
        others.next().or_else(|| by_place(key).map(Key::Char))
    }

    /// The number that stands on the key in the row above the letters. Many layouts write something else with it.
    fn number(&self, key: u32) -> Option<u8> {
        let held = self.held();
        let is_alone = !(held.ctrl || held.alt || held.logo);
        by_place(key)
            .filter(|_| is_alone)
            .and_then(|sign| sign.to_digit(10))
            .filter(|number| *number > 0)
            .map(|it| it as u8)
    }

    /// What the key means in the first layout, without Shift. The window manager looks for it there as well.
    fn plain(&self, key: u32) -> Keysym {
        let signs = self.keys.key_get_syms_by_level(code(key), 0, 0);
        signs.first().copied().unwrap_or(Keysym::NoSymbol)
    }

    fn typing(&self) -> Typing {
        let is_now = |number: &u32| self.now.layout_index_is_active(*number, xkb::STATE_LAYOUT_EFFECTIVE);
        let count = self.keys.num_layouts();
        let now = (0..count).find(is_now).filter(|_| count > 1);
        let layout = now.map(|number| self.keys.layout_get_name(number).to_string()).filter(|name| !name.is_empty());
        Typing { layout, caps: self.now.mod_name_is_active(xkb::MOD_NAME_CAPS, xkb::STATE_MODS_EFFECTIVE) }
    }

    fn held(&self) -> Held {
        let is_held = |name: &str| self.now.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE);
        Held {
            shift: is_held(xkb::MOD_NAME_SHIFT),
            ctrl: is_held(xkb::MOD_NAME_CTRL),
            alt: is_held(xkb::MOD_NAME_ALT),
            logo: is_held(xkb::MOD_NAME_LOGO),
        }
    }
}

/// What an American keyboard writes there, as far as it is a letter or a number.
fn by_place(key: u32) -> Option<char> {
    const ROWS: [(u32, &str); 4] = [(2, "1234567890"), (16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];
    ROWS.iter().find_map(|(first, row)| row.chars().nth(key.checked_sub(*first)? as usize))
}

/// The kernel and XKB count from different numbers.
fn code(key: u32) -> Keycode {
    Keycode::new(key.saturating_add(8))
}

fn key_of(sign: Keysym) -> Option<Key> {
    Some(match sign {
        Keysym::Return | Keysym::KP_Enter => Key::Enter,
        Keysym::Escape => Key::Escape,
        Keysym::Tab | Keysym::ISO_Left_Tab => Key::Tab,
        Keysym::BackSpace => Key::Backspace,
        Keysym::Delete | Keysym::KP_Delete => Key::Delete,
        Keysym::Left | Keysym::KP_Left => Key::Left,
        Keysym::Right | Keysym::KP_Right => Key::Right,
        Keysym::Up | Keysym::KP_Up => Key::Up,
        Keysym::Down | Keysym::KP_Down => Key::Down,
        Keysym::Home | Keysym::KP_Home => Key::Home,
        Keysym::End | Keysym::KP_End => Key::End,
        Keysym::Page_Up | Keysym::KP_Page_Up => Key::PageUp,
        Keysym::Page_Down | Keysym::KP_Page_Down => Key::PageDown,
        Keysym::F1 => Key::Function(1),
        Keysym::F2 => Key::Function(2),
        Keysym::F3 => Key::Function(3),
        Keysym::F4 => Key::Function(4),
        Keysym::F5 => Key::Function(5),
        Keysym::F6 => Key::Function(6),
        Keysym::F7 => Key::Function(7),
        Keysym::F8 => Key::Function(8),
        Keysym::F9 => Key::Function(9),
        Keysym::F10 => Key::Function(10),
        Keysym::F11 => Key::Function(11),
        Keysym::F12 => Key::Function(12),
        other => {
            let sign = other.key_char().filter(|sign| !sign.is_control())?;
            Key::Char(sign.to_lowercase().next().unwrap_or(sign))
        }
    })
}

#[cfg(test)]
mod tests {
    use xkbcommon::xkb::{self, Keymap};

    use super::{Duration, Held, Instant, Key, KeyEvent, KeyState, Keyboard, Layout, Typing, WEnum, wl_keyboard};
    use crate::layer::LayerId;

    /// The layout as the window manager gives it.
    fn layout(name: &str) -> Layout {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keys = Keymap::new_from_names(&context, "", "", name, "", None, xkb::KEYMAP_COMPILE_NO_FLAGS).unwrap();
        Layout::from_text(keys.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)).unwrap()
    }

    /// The numbers of the kernel for the keys Escape, Enter, A, Shift and the arrow down.
    const KEYS: [u32; 5] = [1, 28, 30, 42, 108];

    #[test]
    fn keys_mean_what_the_layout_says() {
        let pressed = |key, text| KeyEvent::Pressed { key, text };
        let mut both = layout("us,th");
        let [escape, enter, a, shift, down] = KEYS;
        assert_eq!(both.pressed(escape), pressed(Some(Key::Escape), None));
        assert_eq!(both.pressed(enter), pressed(Some(Key::Enter), None));
        assert_eq!(both.pressed(down), pressed(Some(Key::Down), None));
        assert_eq!(both.pressed(a), pressed(Some(Key::Char('a')), Some('a')));
        assert_eq!(both.pressed(shift), pressed(None, None));
        assert!(both.comes_again(a) && !both.comes_again(shift));
        let (shift, ctrl) = (1 << both.keys.mod_get_index("Shift"), 1 << both.keys.mod_get_index("Control"));
        both.now.update_mask(shift, 0, 0, 0, 0, 0);
        assert_eq!(both.held(), Held { shift: true, ..Held::default() });
        assert_eq!(both.pressed(a), pressed(Some(Key::Char('a')), Some('A')));
        both.now.update_mask(ctrl, 0, 0, 0, 0, 0);
        assert_eq!(both.pressed(a), pressed(Some(Key::Char('a')), None));
        both.now.update_mask(0, 0, 0, 0, 0, 1);
        assert_eq!(both.pressed(a), pressed(Some(Key::Char('ฟ')), Some('ฟ')));
    }

    #[test]
    fn shortcuts_are_the_same_in_a_layout_without_latin_letters() {
        const Z: u32 = 44;
        const ONE: u32 = 2;
        for (name, group) in [("us,th", 1), ("th,us", 0), ("th", 0), ("us", 0)] {
            let mut keys = layout(name);
            let [shift, ctrl] = ["Shift", "Control"].map(|name| 1 << keys.keys.mod_get_index(name));
            keys.now.update_mask(0, 0, 0, 0, 0, group);
            assert_eq!(keys.number(ONE), Some(1), "{name}");
            assert_eq!(keys.number(Z), None);
            for held in [ctrl, ctrl | shift] {
                keys.now.update_mask(held, 0, 0, 0, 0, group);
                assert_eq!(keys.pressed(Z), KeyEvent::Pressed { key: Some(Key::Char('z')), text: None }, "{name}");
                assert_eq!(keys.number(ONE), None, "it is a shortcut");
            }
            assert_eq!(keys.pressed(KEYS[4]), KeyEvent::Pressed { key: Some(Key::Down), text: None });
        }
        // Where the letters are Latin, they count and not their place.
        let mut german = layout("de,th");
        german.now.update_mask(1 << german.keys.mod_get_index("Control"), 0, 0, 0, 0, 0);
        assert_eq!(german.pressed(Z), KeyEvent::Pressed { key: Some(Key::Char('y')), text: None });
    }

    #[test]
    fn who_types_a_password_hears_how_the_keyboard_writes() {
        let mut both = layout("us,th");
        assert_eq!(both.typing(), Typing { layout: Some("English (US)".into()), caps: false });
        let caps = 1 << both.keys.mod_get_index("Lock");
        both.now.update_mask(0, 0, caps, 0, 0, 1);
        assert_eq!(both.typing(), Typing { layout: Some("Thai".into()), caps: true });
        assert_eq!(layout("us").typing(), Typing::default());
    }

    #[test]
    fn a_key_that_was_let_go_meanwhile_does_not_come_again() {
        let key = |state| wl_keyboard::Event::Key { serial: 0, time: 0, key: KEYS[2], state: WEnum::Value(state) };
        let pace = Some((Duration::ZERO, Duration::from_secs(60)));
        let mut keyboard =
            Keyboard { on: Some(LayerId::default()), layout: Some(layout("us")), pace, ..Keyboard::default() };
        keyboard.told(key(KeyState::Pressed), |_| None);
        let now = Instant::now();
        assert!(keyboard.asks(now) && !keyboard.asks(now) && keyboard.due().is_none());
        assert!(keyboard.again(now).is_some(), "it is still held");
        assert!(keyboard.due().is_some() && !keyboard.asks(now), "not before its time");
        let later = now + Duration::from_secs(61);
        assert!(keyboard.asks(later));
        // The news of it comes before the answer.
        keyboard.told(key(KeyState::Released), |_| None);
        assert!(keyboard.again(later).is_none() && keyboard.due().is_none());
    }

    #[test]
    fn what_chooses_something_does_it_once() {
        const SPACE: u32 = 57;
        let keys = layout("us");
        let [escape, enter, a, _, down] = KEYS;
        assert!(!keys.comes_again(enter) && !keys.comes_again(escape));
        assert!([a, down, SPACE].into_iter().all(|key| keys.comes_again(key)));
        assert_eq!(keys.pressed(SPACE), KeyEvent::Pressed { key: Some(Key::Char(' ')), text: Some(' ') });
        assert_eq!(keys.again(SPACE), KeyEvent::Pressed { key: None, text: Some(' ') });
        assert_eq!(keys.again(down), keys.pressed(down));
    }

    #[test]
    fn the_key_with_the_logo_counts_only_alone() {
        const LOGO: u32 = 125;
        let mut keyboard = Keyboard { layout: Some(layout("us")), ..Keyboard::default() };
        let mut taps = |keys: &[(u32, KeyState)]| {
            for (key, state) in keys.iter().copied() {
                let event = wl_keyboard::Event::Key { serial: 0, time: 0, key, state: WEnum::Value(state) };
                keyboard.told(event, |_| None);
            }
            keyboard.was_tapped()
        };
        let (down, up) = (KeyState::Pressed, KeyState::Released);
        assert!(taps(&[(LOGO, down), (LOGO, up)]));
        assert!(!taps(&[(LOGO, down), (KEYS[2], down), (KEYS[2], up), (LOGO, up)]));
        // It was already held when the layer came.
        assert!(!taps(&[(LOGO, up)]));
        assert!(!taps(&[(KEYS[2], down), (KEYS[2], up)]));
    }

    #[test]
    fn what_is_no_layout_is_left_out() {
        assert!(Layout::from_text("nonsense".into()).is_none());
        assert!(Layout::from_text(String::new()).is_none());
    }
}
