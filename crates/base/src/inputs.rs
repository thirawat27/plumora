//! With what somebody writes on this computer, as far as the kernel tells everybody.

/// All devices, and all that they can.
pub const INPUTS: &str = "/proc/bus/input/devices";

const FIRST_ROW: std::ops::RangeInclusive<usize> = 16..=25;
/// Where one of several fingers is.
const FINGER: usize = 0x35;
/// What lies under the finger is what it touches, as on a screen and not as on a touchpad.
const DIRECT: usize = 1;

/// Whether there is a screen for fingers and no keyboard with letters. A keyboard that is only folded away is still there:
/// nobody but the window manager could know it.
pub fn is_tablet(devices: &str) -> bool {
    let is_keyboard = |device: &str| FIRST_ROW.into_iter().all(|key| has(device, "B: KEY=", key));
    takes_fingers(devices) && !real(devices).any(is_keyboard)
}

/// Whether there is a screen for fingers, with a keyboard or without.
pub fn takes_fingers(devices: &str) -> bool {
    real(devices).any(|device| has(device, "B: PROP=", DIRECT) && has(device, "B: ABS=", FINGER))
}

fn real(devices: &str) -> impl Iterator<Item = &str> {
    devices.split("\n\n").filter(|device| !device.contains("/devices/virtual/"))
}

/// The bits stand in words of the kernel, the last one first.
fn has(device: &str, what: &str, bit: usize) -> bool {
    let words = device.lines().find_map(|line| line.strip_prefix(what)).unwrap_or_default();
    let word = words.split_whitespace().rev().nth(bit / usize::BITS as usize);
    let word = word.and_then(|word| usize::from_str_radix(word, 16).ok()).unwrap_or_default();
    word >> (bit % usize::BITS as usize) & 1 == 1
}

#[cfg(test)]
#[cfg(target_pointer_width = "64")]
mod tests {
    use super::{is_tablet, takes_fingers};

    const KEYBOARD: &str = "I: Bus=0011 Vendor=0001 Product=0001 Version=ab41\nN: Name=\"AT Translated Set 2 keyboard\"\n\
        S: Sysfs=/devices/platform/i8042/serio0/input/input3\nB: PROP=0\nB: EV=120013\n\
        B: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe\nB: MSC=10\n";
    const SCREEN: &str = "N: Name=\"ELAN Touchscreen\"\nS: Sysfs=/devices/pci0000:00/i2c-1/input/input9\nB: PROP=2\n\
        B: EV=b\nB: KEY=400 0 0 0 0 0\nB: ABS=3273800000000003\n";
    const TOUCHPAD: &str = "N: Name=\"SynPS/2 Synaptics TouchPad\"\nS: Sysfs=/devices/platform/i8042/serio1/input/input5\n\
        B: PROP=5\nB: KEY=e520 10000 0 0 0 0\nB: ABS=660800011000003\n";
    const BUTTONS: &str = "N: Name=\"gpio-keys\"\nS: Sysfs=/devices/platform/gpio-keys/input/input1\nB: PROP=0\n\
        B: KEY=c000000000000 0\n";

    #[test]
    fn a_tablet_has_a_screen_for_fingers_and_no_keyboard() {
        assert!(is_tablet(&[BUTTONS, SCREEN].join("\n")));
        assert!(!is_tablet(&[BUTTONS, SCREEN, KEYBOARD].join("\n")));
        assert!(!is_tablet(&[TOUCHPAD, BUTTONS].join("\n")) && !is_tablet(""));
        assert!(takes_fingers(&[SCREEN, KEYBOARD].join("\n")) && !takes_fingers(&[TOUCHPAD, KEYBOARD].join("\n")));
        let written_by_a_program = KEYBOARD.replace("platform/i8042/serio0", "virtual");
        assert!(is_tablet(&[SCREEN, &written_by_a_program].join("\n")));
    }
}
