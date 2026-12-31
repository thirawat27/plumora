//! Keys that are pressed together, in the words with which the window manager is told what they do.

use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use xkbcommon::xkb::{self, Keysym};

/// The keys that are held while others are pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub logo: bool,
}

/// The names of the window manager where they are others than those of XKB.
const NAMES: [(&str, &str); 24] = [
    ("Return", "return"),
    ("Escape", "escape"),
    ("space", "space"),
    ("Tab", "tab"),
    ("BackSpace", "backspace"),
    ("Delete", "delete"),
    ("Insert", "insert"),
    ("Home", "home"),
    ("End", "end"),
    ("Prior", "page-up"),
    ("Page_Up", "page-up"),
    ("Next", "page-down"),
    ("Page_Down", "page-down"),
    ("Left", "left"),
    ("Right", "right"),
    ("Up", "up"),
    ("Down", "down"),
    ("Print", "print"),
    ("Menu", "menu"),
    ("plus", "plus"),
    ("equal", "equal"),
    ("numbersign", "hash"),
    ("XF86AudioPlay", "play"),
    ("XF86AudioMute", "volume-mute"),
];

/// Nothing for a key that only counts together with others, such as Shift.
pub(crate) fn combination(held: Held, sign: Keysym) -> Option<String> {
    let name = xkb::keysym_get_name(sign);
    let is_beside = ["Shift_", "Control_", "Alt_", "Super_", "Meta_", "Hyper_", "ISO_", "Caps_", "Num_"];
    if name.is_empty() || name == "NoSymbol" || is_beside.iter().any(|start| name.starts_with(start)) {
        return None;
    }
    let known = NAMES.iter().find(|(other, _)| *other == name).map(|(_, own)| (*own).to_string());
    let written = || sign.key_char().filter(|sign| !sign.is_control()).map(|sign| sign.to_lowercase().to_string());
    let key = known.or_else(written).unwrap_or(name);
    let held = [(held.logo, "super+"), (held.ctrl, "ctrl+"), (held.alt, "alt+"), (held.shift, "shift+")];
    let mut all: String = held.iter().filter(|(is, _)| *is).map(|(_, name)| *name).collect();
    all.push_str(&key);
    Some(all)
}

/// As long as this is there, all keys come to one window, also those of the window manager.
#[derive(Debug)]
pub(crate) struct Claim(ZwpKeyboardShortcutsInhibitorV1);

impl Claim {
    pub(crate) fn new<S>(
        manager: &ZwpKeyboardShortcutsInhibitManagerV1,
        window: &WlSurface,
        seat: &WlSeat,
        handle: &QueueHandle<S>,
    ) -> Self
    where
        S: Dispatch<ZwpKeyboardShortcutsInhibitorV1, ()> + 'static,
    {
        Self(manager.inhibit_shortcuts(window, seat, handle, ()))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

#[cfg(test)]
mod tests {
    use xkbcommon::xkb::Keysym;

    use super::{Held, combination};

    #[test]
    fn keys_have_the_names_of_the_window_manager() {
        let all = Held { shift: true, ctrl: true, alt: true, logo: true };
        let one = |held, sign| combination(held, sign).unwrap_or_default();
        assert_eq!(one(all, Keysym::Left), "super+ctrl+alt+shift+left");
        assert_eq!(one(Held { logo: true, ..Held::default() }, Keysym::q), "super+q");
        assert_eq!(one(Held::default(), Keysym::F5), "F5");
        assert_eq!(one(Held::default(), Keysym::Page_Up), "page-up");
        assert_eq!(one(Held { ctrl: true, ..Held::default() }, Keysym::equal), "ctrl+equal");
        assert_eq!(one(Held { alt: true, ..Held::default() }, Keysym::grave), "alt+`");
        assert_eq!(combination(all, Keysym::Super_L), None);
    }
}
