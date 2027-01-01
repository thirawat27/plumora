//! The pointer and the keyboard of somebody far away. Their keys are those of a real keyboard, or they say what a key
//! writes.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::time::Instant;

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_keyboard::{KeyState, KeymapFormat};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_pointer::{Axis, AxisSource, ButtonState};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;
use xkbcommon::xkb::{self, KeyDirection, Keycode, Keymap, Keysym};

use crate::board::with_more;
use crate::error::Error;
use crate::protocol::typing::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use crate::protocol::typing::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use crate::screens::ScreenId;

/// A place within a screen is told in so many parts of its width and height.
const PARTS: u32 = 1 << 16;
/// How far one step of a wheel goes, as with a real one.
const STEP: f64 = 15.0;
/// The modifiers that choose among the signs of a key: Shift, Caps Lock and the one that is mostly AltGr.
const CHOOSES: u32 = 1 | 1 << 1 | 1 << 7;

/// All that is still pressed is let go when it is dropped.
pub struct Distant {
    connection: Connection,
    began: Instant,
    pointer: ZwlrVirtualPointerV1,
    /// One for each screen that they can point at.
    screens: Vec<(ScreenId, ZwlrVirtualPointerV1)>,
    buttons: BTreeSet<u32>,
    keyboard: ZwpVirtualKeyboardV1,
    keys: Typist,
}

impl Distant {
    pub(crate) fn new<S>(
        connection: &Connection,
        (list, seat): (&GlobalList, &WlSeat),
        outputs: &[(ScreenId, &WlOutput)],
        (layouts, variants): (&str, &str),
        handle: &QueueHandle<S>,
    ) -> Result<Self, Error>
    where
        S: Dispatch<ZwlrVirtualPointerManagerV1, ()>
            + Dispatch<ZwlrVirtualPointerV1, ()>
            + Dispatch<ZwpVirtualKeyboardManagerV1, ()>
            + Dispatch<ZwpVirtualKeyboardV1, ()>
            + 'static,
    {
        let unable = |error: &dyn ToString| Error::Unable(error.to_string());
        let pointers: ZwlrVirtualPointerManagerV1 = list.bind(handle, 2..=2, ()).map_err(|error| unable(&error))?;
        let boards: ZwpVirtualKeyboardManagerV1 = list.bind(handle, 1..=1, ()).map_err(|error| unable(&error))?;
        let keys = Typist::new(layouts, variants).or_else(|| Typist::new("us", ""));
        let keys = keys.ok_or_else(|| Error::Unable("there are no keyboard layouts".into()))?;
        let keyboard = boards.create_virtual_keyboard(seat, handle, ());
        let on = |output| pointers.create_virtual_pointer_with_output(Some(seat), Some(output), handle, ());
        let screens = outputs.iter().map(|(id, output)| (*id, on(*output))).collect();
        let pointer = pointers.create_virtual_pointer(Some(seat), handle, ());
        pointers.destroy();
        let connection = connection.clone();
        let (began, buttons) = (Instant::now(), BTreeSet::new());
        let own = Self { connection, began, pointer, screens, buttons, keyboard, keys };
        own.show_keys()?;
        Ok(own)
    }

    /// What each of them writes, in the words of XKB.
    pub fn keys(&self) -> &str {
        &self.keys.text
    }

    fn show_keys(&self) -> Result<(), Error> {
        let mut file = File::from(memfd_create("plumora-keys", MemfdFlags::CLOEXEC).map_err(std::io::Error::from)?);
        file.write_all(self.keys.text.as_bytes())?;
        file.write_all(&[0])?;
        let size = u32::try_from(self.keys.text.len() + 1).map_err(|error| Error::Unable(error.to_string()))?;
        self.keyboard.keymap(KeymapFormat::XkbV1.into(), file.as_fd(), size);
        // The file has to be on its way before it is closed here.
        self.flush();
        Ok(())
    }

    /// Whoever asks for something waits for it, and the end of the connection is seen elsewhere.
    fn flush(&self) {
        let _ = self.connection.flush();
    }

    fn now(&self) -> u32 {
        // It begins anew after 49 days, as the protocol wants it.
        (self.began.elapsed().as_millis() & u128::from(u32::MAX)) as u32
    }

    pub fn move_by(&self, x: f64, y: f64) {
        self.pointer.motion(self.now(), x, y);
        self.pointer.frame();
        self.flush();
    }

    /// From 0 to 1, from the left and from the top of this screen.
    pub fn move_to(&self, screen: ScreenId, x: f64, y: f64) {
        let Some((_, pointer)) = self.screens.iter().find(|(id, _)| *id == screen) else { return };
        let part = |at: f64| (at.clamp(0.0, 1.0) * f64::from(PARTS)).min(f64::from(PARTS - 1)) as u32;
        pointer.motion_absolute(self.now(), part(x), part(y), PARTS, PARTS);
        pointer.frame();
        self.flush();
    }

    /// By the number of the kernel.
    pub fn button(&mut self, button: u32, is_down: bool) {
        let is_new = if is_down { self.buttons.insert(button) } else { self.buttons.remove(&button) };
        if is_new {
            let state = if is_down { ButtonState::Pressed } else { ButtonState::Released };
            self.pointer.button(self.now(), button, state);
            self.pointer.frame();
            self.flush();
        }
    }

    /// As with two fingers, in points.
    pub fn scroll(&self, x: f64, y: f64, is_over: bool) {
        self.pointer.axis_source(AxisSource::Finger);
        for (axis, by) in [(Axis::HorizontalScroll, x), (Axis::VerticalScroll, y)] {
            if by != 0.0 {
                self.pointer.axis(self.now(), axis, by);
            }
            if is_over {
                self.pointer.axis_stop(self.now(), axis);
            }
        }
        self.pointer.frame();
        self.flush();
    }

    /// Steps of a wheel, to the right or down.
    pub fn turn(&self, is_across: bool, steps: i32) {
        let axis = if is_across { Axis::HorizontalScroll } else { Axis::VerticalScroll };
        self.pointer.axis_source(AxisSource::Wheel);
        self.pointer.axis_discrete(self.now(), axis, f64::from(steps) * STEP, steps);
        self.pointer.frame();
        self.flush();
    }

    /// By the number of the kernel.
    pub fn key(&mut self, key: u32, is_down: bool) {
        let all = self.keys.key(key, is_down);
        self.press(&all);
    }

    /// By what it writes, in the numbers of X11.
    pub fn sign(&mut self, sign: u32, is_down: bool) -> Result<(), Error> {
        let sign = Keysym::new(sign);
        if is_down && self.keys.learn(sign) {
            self.show_keys()?;
        }
        let all = self.keys.sign(sign, is_down);
        self.press(&all);
        Ok(())
    }

    fn press(&self, all: &[Does]) {
        for does in all {
            match *does {
                Does::Key(key, true) => self.keyboard.key(self.now(), key, KeyState::Pressed.into()),
                Does::Key(key, false) => self.keyboard.key(self.now(), key, KeyState::Released.into()),
                Does::Hold([held, next, locked, layout]) => self.keyboard.modifiers(held, next, locked, layout),
            }
        }
        self.flush();
    }
}

impl Drop for Distant {
    fn drop(&mut self) {
        for button in std::mem::take(&mut self.buttons) {
            self.pointer.button(self.now(), button, ButtonState::Released);
            self.pointer.frame();
        }
        let all = self.keys.let_go();
        self.press(&all);
        self.keyboard.destroy();
        self.pointer.destroy();
        self.screens.iter().for_each(|(_, pointer)| pointer.destroy());
        self.flush();
    }
}

/// What the keyboard of the window manager is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Key(u32, bool),
    /// What is held, what counts for the next key, what is locked, and the layout.
    Hold([u32; 4]),
}

/// Knows what each key writes, and what is held.
struct Typist {
    text: String,
    map: Keymap,
    state: xkb::State,
    pressed: BTreeSet<u32>,
    /// The key that each sign was pressed with.
    signs: HashMap<Keysym, u32>,
    /// Those that no layout has.
    more: BTreeSet<char>,
    names: (String, String),
    told: [u32; 4],
}

/// The kernel and XKB count from different numbers.
fn code(key: u32) -> Keycode {
    Keycode::new(key + 8)
}

impl Typist {
    fn new(layouts: &str, variants: &str) -> Option<Self> {
        let (text, map) = Self::map((layouts, variants), &BTreeSet::new())?;
        let (state, names) = (xkb::State::new(&map), (layouts.to_string(), variants.to_string()));
        let (pressed, signs, more) = (BTreeSet::new(), HashMap::new(), BTreeSet::new());
        Some(Self { text, map, state, pressed, signs, more, names, told: [0; 4] })
    }

    fn map((layouts, variants): (&str, &str), more: &BTreeSet<char>) -> Option<(String, Keymap)> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map = Keymap::new_from_names(&context, "", "", layouts, variants, None, xkb::KEYMAP_COMPILE_NO_FLAGS)?;
        let text = with_more(map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1), &map, more)?;
        let (format, flags) = (xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS);
        let map = Keymap::new_from_string(&context, text.clone(), format, flags)?;
        Some((text, map))
    }

    /// Puts a sign on a key if none has it. Says whether the keys are others now.
    fn learn(&mut self, sign: Keysym) -> bool {
        if self.place_of(sign).is_some() {
            return false;
        }
        let Some(written) = sign.key_char().filter(|written| !written.is_control()) else { return false };
        // Nobody writes so many that no layout has, and there are not many free keys.
        if self.more.len() >= 64 {
            self.more.clear();
        }
        self.more.insert(written);
        let Some((text, map)) = Self::map((&self.names.0, &self.names.1), &self.more) else { return false };
        let mut state = xkb::State::new(&map);
        for key in &self.pressed {
            state.update_key(code(*key), KeyDirection::Down);
        }
        let locked = self.state.serialize_mods(xkb::STATE_MODS_LOCKED);
        let held = state.serialize_mods(xkb::STATE_MODS_DEPRESSED);
        state.update_mask(held, 0, locked, 0, 0, self.state.serialize_layout(xkb::STATE_LAYOUT_LOCKED));
        (self.text, self.map, self.state) = (text, map, state);
        true
    }

    fn held(&self) -> [u32; 4] {
        let mods = |which| self.state.serialize_mods(which);
        let layout = self.state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);
        [mods(xkb::STATE_MODS_DEPRESSED), mods(xkb::STATE_MODS_LATCHED), mods(xkb::STATE_MODS_LOCKED), layout]
    }

    fn hold(&mut self, held: [u32; 4], all: &mut Vec<Does>) {
        if std::mem::replace(&mut self.told, held) != held {
            all.push(Does::Hold(held));
        }
    }

    fn key(&mut self, key: u32, is_down: bool) -> Vec<Does> {
        // Whoever is far away may say anything, and the numbers of XKB end somewhere.
        let is_known = key < 0x2ff;
        let is_new = is_known && if is_down { self.pressed.insert(key) } else { self.pressed.remove(&key) };
        if !is_new {
            return Vec::new();
        }
        let mut all = vec![Does::Key(key, is_down)];
        self.state.update_key(code(key), if is_down { KeyDirection::Down } else { KeyDirection::Up });
        self.hold(self.held(), &mut all);
        all
    }

    fn sign(&mut self, sign: Keysym, is_down: bool) -> Vec<Does> {
        if !is_down {
            return self.signs.remove(&sign).map_or_else(Vec::new, |key| self.key(key, false));
        }
        let Some((key, layout, needs)) = self.place_of(sign) else { return Vec::new() };
        if self.signs.insert(sign, key).is_some() {
            return Vec::new();
        }
        let mut all = Vec::new();
        let held = self.held();
        // Ctrl stays what it is, but whether Shift is needed for a sign is known here, and not far away.
        let writes = sign.key_char().is_some_and(|written| !written.is_control() && written != ' ');
        if writes {
            self.hold([held[0] & !CHOOSES | needs, 0, held[2] & !CHOOSES, layout], &mut all);
        }
        all.extend(self.key(key, true));
        all
    }

    /// The easiest key for it, with what has to be held, in the layout that is used if that one has it.
    fn place_of(&self, sign: Keysym) -> Option<(u32, u32, u32)> {
        let used = self.state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);
        let layouts = std::iter::once(used).chain((0..self.map.num_layouts()).filter(|layout| *layout != used));
        let keys = || self.map.min_keycode().raw().max(8)..=self.map.max_keycode().raw();
        layouts.into_iter().find_map(|layout| {
            let on = |key: u32| {
                let key = Keycode::new(key);
                // A key with fewer layouts is the same in all of them.
                let own = if self.map.num_layouts_for_key(key) > layout { layout } else { 0 };
                let has = move |level: &u32| self.map.key_get_syms_by_level(key, own, *level) == [sign];
                (0..self.map.num_levels_for_key(key, own)).filter(has).filter_map(move |level| {
                    let mut masks = [0; 8];
                    let count = self.map.key_get_mods_for_level(key, own, level, &mut masks);
                    let locks = |mask: &&u32| **mask & 1 << 1 == 0;
                    let needs = *masks[..count].iter().filter(locks).min_by_key(|mask| mask.count_ones())?;
                    Some((key.raw() - 8, layout, needs))
                })
            };
            keys().flat_map(on).min_by_key(|(_, _, needs)| needs.count_ones())
        })
    }

    fn let_go(&mut self) -> Vec<Does> {
        self.signs.clear();
        let pressed: Vec<u32> = self.pressed.iter().copied().collect();
        let mut all: Vec<Does> = pressed.into_iter().flat_map(|key| self.key(key, false)).collect();
        self.hold([0; 4], &mut all);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::{Does, Typist};
    use xkbcommon::xkb::{Keymap, Keysym, State};

    /// What a program writes that hears this.
    fn read(map: &Keymap, all: &[Does]) -> String {
        let (mut state, mut text) = (State::new(map), String::new());
        for does in all {
            match *does {
                Does::Key(key, true) => text += &state.key_get_utf8(super::code(key)),
                Does::Key(_, false) => {}
                Does::Hold([held, next, locked, layout]) => {
                    state.update_mask(held, next, locked, 0, 0, layout);
                }
            }
        }
        text
    }

    fn write(keys: &mut Typist, text: &str) -> String {
        let all: Vec<Does> = text
            .chars()
            .flat_map(|sign| {
                let sign = Keysym::from_char(sign);
                keys.learn(sign);
                let mut all = keys.sign(sign, true);
                all.extend(keys.sign(sign, false));
                all
            })
            .collect();
        read(&keys.map, &all)
    }

    #[test]
    fn signs_are_written_in_any_layout_and_without_one() {
        let mut keys = Typist::new("us,th", ",").unwrap();
        for text in ["Ab c!", "สวัสดี", "a ก B ฌ"] {
            assert_eq!(write(&mut keys, text), text);
        }
        // Each new one is on a key of its own from then on.
        assert_eq!(write(&mut keys, "日"), "日");
        assert_eq!(write(&mut keys, "é日x"), "é日x");
    }

    #[test]
    fn what_is_held_far_away_does_not_change_a_sign() {
        let mut keys = Typist::new("us", "").unwrap();
        let mut all = keys.sign(Keysym::Shift_L, true);
        // It says what it wants, and that Shift is held as well.
        all.extend(keys.sign(Keysym::from_char('A'), true));
        all.extend(keys.sign(Keysym::from_char('A'), false));
        all.extend(keys.sign(Keysym::from_char('b'), true));
        all.extend(keys.sign(Keysym::from_char('b'), false));
        all.extend(keys.sign(Keysym::Shift_L, false));
        assert_eq!(read(&keys.map, &all), "Ab");
        // Ctrl counts.
        let mut all = keys.sign(Keysym::Control_L, true);
        all.extend(keys.sign(Keysym::from_char('c'), true));
        assert_eq!(read(&keys.map, &all), "\u{3}");
        assert!(!keys.let_go().is_empty());
        assert_eq!(keys.held(), [0; 4]);
    }

    #[test]
    fn keys_of_a_real_keyboard_are_pressed_once_and_let_go() {
        let mut keys = Typist::new("us", "").unwrap();
        assert_eq!(keys.key(42, true), [Does::Key(42, true), Does::Hold([1, 0, 0, 0])]);
        assert_eq!(keys.key(42, true), []);
        assert_eq!(keys.key(30, true), [Does::Key(30, true)]);
        assert_eq!(keys.let_go(), [Does::Key(30, false), Does::Key(42, false), Does::Hold([0; 4])]);
        assert_eq!(keys.key(42, false), []);
        assert_eq!(keys.key(u32::MAX, true), []);
    }
}
