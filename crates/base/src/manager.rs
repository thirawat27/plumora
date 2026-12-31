//! The window manager Luminus, as far as whoever starts it has to know: its programs, and what it says when it is ready.

use std::io::Read;

/// The second one needs no 3D, and has no blur.
pub const ALL: [&str; 2] = ["luminus", "luminus-plain"];
/// How a window manager ends that cannot draw on this computer.
pub const CANNOT_DRAW: i32 = 3;

/// Where programs find the window manager.
#[derive(Debug, PartialEq)]
pub struct Places {
    /// For `WAYLAND_DISPLAY`.
    pub wayland: String,
    /// For `DISPLAY`, if programs for X11 can be shown.
    pub x11: Option<String>,
}

impl Places {
    /// Reads the two lines with the places. They are not there if the program ends before.
    pub fn read(mut output: impl Read) -> Option<Self> {
        let mut lines = String::new();
        output.read_to_string(&mut lines).ok()?;
        let (wayland, x11) = lines.strip_suffix('\n')?.split_once('\n')?;
        let plain = |sign: char| sign.is_ascii_alphanumeric() || sign == '-' || sign == '_';
        if wayland.is_empty() || !wayland.chars().all(plain) {
            return None;
        }
        let x11 = match x11.strip_prefix(':') {
            Some(number) if !number.is_empty() && number.chars().all(|sign| sign.is_ascii_digit()) => {
                Some(x11.to_string())
            }
            None if x11.is_empty() => None,
            _ => return None,
        };
        Some(Self { wayland: wayland.to_string(), x11 })
    }
}

#[cfg(test)]
mod tests {
    use super::Places;

    #[test]
    fn the_places_are_two_plain_lines() {
        let places = |x11: Option<&str>| Some(Places { wayland: "wayland-1".to_string(), x11: x11.map(String::from) });
        assert_eq!(Places::read(&b"wayland-1\n:12\n"[..]), places(Some(":12")));
        assert_eq!(Places::read(&b"wayland-1\n\n"[..]), places(None));
        for wrong in [
            "",
            "\n",
            "\n\n",
            "wayland-1\n",
            "wayland-1\n:1",
            "../other\n:1\n",
            "one\ntwo\n",
            "one\n:\n",
            "one\n:1\n:2\n",
        ] {
            assert_eq!(Places::read(wrong.as_bytes()), None, "{wrong:?}");
        }
    }
}
