//! Which mice, touchpads, pens and touchscreens there are, and what labwc hears of them.

use super::*;
use crate::setting::Label;
use crate::words::Word;

/// How a touchpad turns the page, and how a click on it is meant, in the words of labwc.
pub const SCROLLS: [(&str, Label); 3] = [
    ("twofinger", Label::Say(Word::TwoFingers)),
    ("edge", Label::Say(Word::AtEdge)),
    ("none", Label::Say(Word::Off)),
];
pub const CLICKS: [(&str, Label); 2] =
    [("buttonAreas", Label::Say(Word::InCorner)), ("clickfinger", Label::Say(Word::TwoFingers))];
/// What a button of a pen does.
pub const PEN_BUTTONS: [(&str, Label); 3] = [
    ("right", Label::Say(Word::RightClick)),
    ("middle", Label::Say(Word::CenterClick)),
    ("left", Label::Say(Word::LeftClick)),
];
/// How hard the hand presses.
pub const TIPS: [(&str, Label); 3] = [
    ("soft", Label::Say(Word::Soft)),
    ("usual", Label::Say(Word::Balanced)),
    ("firm", Label::Say(Word::Firm)),
];

/// What there is to point with. The names are those that the kernel gives the devices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointers {
    pub mouse: bool,
    pub touchpad: bool,
    pub pens: Vec<String>,
    /// Whether one of the pens writes on a screen.
    pub pen_on_glass: bool,
    /// The touchscreens.
    pub glasses: Vec<String>,
}

/// A computer has a few dozen devices. Nobody shows a list of hundreds.
const MOST: usize = 256;

impl Pointers {
    pub fn read() -> Self {
        Self::of(&std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default())
    }

    /// From the list of the kernel: what a device can do says what it is, by the rules of udev.
    fn of(text: &str) -> Self {
        // The numbers from `input-event-codes.h`.
        let (x, y, on_glass) = (0, 1, 1);
        let (left, pen, finger, touch, stylus) = (0x110, 0x140, 0x145, 0x14a, 0x14b);
        let mut all = Self::default();
        for device in text.split("\n\n").take(MOST) {
            let bits = |name: &str| {
                let line = device.lines().find_map(|line| line.strip_prefix("B: ")?.strip_prefix(name));
                line.and_then(|line| line.strip_prefix('=')).unwrap_or_default()
            };
            let (keys, on, by) = (bits("KEY"), bits("ABS"), bits("REL"));
            let name = device.lines().find_map(|line| line.strip_prefix("N: Name="));
            let name: String = name.unwrap_or_default().trim_matches('"').chars().take(120).collect();
            let has_place = has(on, x) && has(on, y);
            let is_pen = has(keys, stylus) || has(keys, pen);
            let is_glass = has(bits("PROP"), on_glass);
            if has_place && is_pen {
                all.pens.push(name);
                all.pen_on_glass |= is_glass;
            } else if has_place && has(keys, finger) && !is_glass {
                all.touchpad = true;
            } else if has_place && (has(keys, touch) || is_glass) {
                all.glasses.push(name);
            } else if has(keys, left) && has(by, x) && has(by, y) {
                all.mouse = true;
            }
        }
        all
    }
}

/// Whether a bit is in the words of the kernel, of which the last one has the lowest bits.
fn has(words: &str, bit: usize) -> bool {
    let size = usize::BITS as usize;
    let word = words.split_whitespace().rev().nth(bit / size);
    word.and_then(|word| usize::from_str_radix(word, 16).ok())
        .is_some_and(|word| word >> (bit % size) & 1 == 1)
}

/// The screens that are a part of the computer or are plugged in, by the names that the compositor has for them
/// too. The one in the computer is the first.
pub fn plugged_screens() -> Vec<String> {
    plugged_in(Path::new("/sys/class/drm"))
}

fn plugged_in(folder: &Path) -> Vec<String> {
    let cards = folder.read_dir().into_iter().flatten().flatten();
    let is_plugged = |card: &std::fs::DirEntry| {
        std::fs::read_to_string(card.path().join("status")).is_ok_and(|text| text.trim() == "connected")
    };
    let name = |card: std::fs::DirEntry| {
        Some(card.file_name().to_str()?.strip_prefix("card")?.split_once('-')?.1.to_string())
    };
    let mut names: Vec<String> = cards.filter(is_plugged).filter_map(name).collect();
    names.sort_by_key(|name| (!is_inner(name), name.clone()));
    names
}

/// Whether a screen is a part of the computer, by its name.
pub fn is_inner(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|kind| name.starts_with(kind))
}

/// Which screen something belongs to that lies on one: the chosen one, else the one of the computer, else the
/// only one. With this the finger also hits when the screen is turned.
fn screen_for(chosen: &str, plugged: &[String]) -> Option<String> {
    let first = plugged.first().filter(|first| plugged.len() == 1 || is_inner(first));
    if chosen.is_empty() { first.cloned() } else { Some(chosen.to_string()) }
}

/// Whether the name of a screen can stand in the files of others.
pub fn is_screen(name: &str) -> bool {
    name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
}

/// The part of the settings of labwc for all that points.
pub(super) fn settings_of(hands: &Hands, plugged: &[String], pen_on_glass: bool) -> String {
    let yes = |on: bool| if on { "yes" } else { "no" }.to_string();
    let shape = |faster: bool| if faster { "adaptive" } else { "flat" }.to_string();
    let part = |percent: u32| format!("{:.2}", percent as f32 / 100.0);
    let device = |name: &str, lines: &[(&str, String)]| {
        let lines = lines.iter().map(|(key, value)| format!("      <{key}>{value}</{key}>\n"));
        format!("    <device category=\"{name}\">\n{}    </device>\n", lines.collect::<String>())
    };
    let mut mouse = vec![
        ("pointerSpeed", format!("{:.2}", hands.speed)),
        ("accelProfile", shape(hands.faster)),
        ("naturalScroll", yes(hands.natural)),
        ("leftHanded", yes(hands.left)),
        ("middleEmulation", yes(hands.middle)),
        ("scrollFactor", part(hands.wheel)),
    ];
    if hands.held_scroll {
        // The button in the middle has this number in the kernel.
        mouse.extend([("scrollMethod", "onbutton".to_string()), ("scrollButton", "274".to_string())]);
    }
    let events = match (hands.pad, hands.pad_alone) {
        (false, _) => "no",
        (true, true) => "disabledOnExternalMouse",
        (true, false) => "yes",
    };
    // A touchpad with settings of its own does not look at those of all devices.
    let touchpad = [
        ("sendEventsMode", events.to_string()),
        ("pointerSpeed", format!("{:.2}", hands.pad_speed)),
        ("accelProfile", shape(hands.pad_faster)),
        ("naturalScroll", yes(hands.pad_natural)),
        ("scrollFactor", part(hands.pad_wheel)),
        ("scrollMethod", SCROLLS[hands.pad_scroll].0.to_string()),
        ("leftHanded", yes(hands.left)),
        ("tap", yes(hands.tap)),
        ("tapAndDrag", yes(hands.tap_drag)),
        ("dragLock", yes(hands.drag_lock)),
        ("clickMethod", CLICKS[hands.click].0.to_string()),
        ("disableWhileTyping", yes(hands.typing)),
        ("middleEmulation", yes(hands.middle)),
    ];
    let devices = device("default", &mouse) + &device("touchpad", &touchpad);

    let on = |name: Option<String>| {
        let name = name.filter(|name| !name.is_empty() && is_screen(name));
        name.map_or(String::new(), |name| format!("<mapToOutput>{name}</mapToOutput>"))
    };
    let touch = on(screen_for(&hands.touch_screen, plugged));
    // The tablet that lies on the table reaches all screens until somebody chooses one.
    let usual = if pen_on_glass { plugged } else { &[] };
    let pen = on(screen_for(&hands.pen_screen, usual));
    // The hand comes from the other side, and the tablet lies the other way round.
    let turn = if hands.pen_left { 180 } else { 0 };
    let button = |name: &str, way: usize| format!("<map button=\"{name}\" to=\"{}\"/>", PEN_BUTTONS[way].0);
    let buttons = button("Stylus", hands.pen_first) + &button("Stylus2", hands.pen_second);
    // How much of the strength of the hand is no line yet, and how much is the thickest one.
    let (least, most) = [(0.0, 0.6), (0.0, 1.0), (0.15, 1.0)][hands.pen_tip];
    format!(
        "  <libinput>\n{devices}  </libinput>\n  <touch>{touch}</touch>\n  <tablet>{pen}<rotate>{turn}</rotate>\
         <area><left>{}</left><top>{}</top><width>{}</width><height>{}</height></area>{buttons}</tablet>\n  \
         <tabletTool><motion>{}</motion><relativeMotionSensitivity>{}</relativeMotionSensitivity>\
         <minPressure>{least}</minPressure><maxPressure>{most}</maxPressure></tabletTool>\n",
        hands.pen_from_left,
        hands.pen_from_top,
        hands.pen_width,
        hands.pen_height,
        if hands.pen_as_mouse { "relative" } else { "absolute" },
        part(hands.pen_speed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a laptop with everything tells: a touchpad, a mouse, a touchscreen with a pen, and a keyboard.
    const DEVICES: &str = "I: Bus=0011\nN: Name=\"AT Translated Set 2 keyboard\"\nB: PROP=0\nB: EV=120013\n\
        B: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe\n\n\
        N: Name=\"SynPS/2 Synaptics TouchPad\"\nB: PROP=5\nB: EV=b\nB: KEY=e520 10000 0 0 0 0\nB: ABS=660800011000003\n\n\
        N: Name=\"Logitech USB Receiver Mouse\"\nB: PROP=0\nB: EV=17\nB: KEY=ffff0000 0 0 0 0\nB: REL=1943\n\n\
        N: Name=\"Wacom Pen and multitouch sensor Finger\"\nB: PROP=2\nB: KEY=400 0 0 0 0 0\nB: ABS=6608000 3\n\n\
        N: Name=\"Wacom Pen and multitouch sensor Pen\"\nB: PROP=2\nB: KEY=1c03 0 0 0 0 0\nB: ABS=1000d000003\n";

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn devices_are_what_they_can_do() {
        let all = Pointers::of(DEVICES);
        assert!(all.mouse && all.touchpad && all.pen_on_glass);
        assert_eq!(all.pens, ["Wacom Pen and multitouch sensor Pen"]);
        assert_eq!(all.glasses, ["Wacom Pen and multitouch sensor Finger"]);
        assert_eq!(Pointers::of(DEVICES.split("\n\n").next().unwrap()), Pointers::default());
        for odd in ["", "\n\n\n", "B: KEY=\nB: ABS=zz", "B: ABS=ffffffffffffffffffffffffff 3\nB: KEY=x 1"] {
            assert_eq!(Pointers::of(odd), Pointers::default(), "{odd:?}");
        }
    }

    #[test]
    fn a_finger_belongs_to_the_screen_below_it() {
        let screens = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let two = screens(&["eDP-1", "HDMI-A-1"]);
        assert_eq!(screen_for("", &two).as_deref(), Some("eDP-1"));
        assert_eq!(screen_for("HDMI-A-1", &two).as_deref(), Some("HDMI-A-1"));
        assert_eq!(screen_for("", &screens(&["HDMI-A-1"])).as_deref(), Some("HDMI-A-1"));
        assert_eq!(screen_for("", &screens(&["DP-1", "HDMI-A-1"])), None);
        assert_eq!(screen_for("", &[]), None);
        let text = |hands: &Hands, on_glass: bool| settings_of(hands, &two, on_glass);
        let usual = Hands::default();
        assert!(text(&usual, false).contains("<touch><mapToOutput>eDP-1</mapToOutput></touch>"));
        assert!(text(&usual, false).contains("<tablet><rotate>"));
        assert!(text(&usual, true).contains("<tablet><mapToOutput>eDP-1</mapToOutput>"));
        // The name comes from a file, and goes into one that starts programs.
        let odd =
            Hands { touch_screen: "a\"/><b".into(), pen_screen: "</tablet>".into(), ..Hands::default() };
        assert!(!text(&odd, false).contains("mapToOutput"));
    }

    #[test]
    fn screens_are_found_by_their_plugs() {
        let folder = std::env::temp_dir().join(format!("undora-plugs-{}", std::process::id()));
        for (name, state) in
            [("card0", ""), ("card0-HDMI-A-1", "connected\n"), ("card0-DP-1", "disconnected\n")]
                .into_iter()
                .chain([("card1-eDP-1", "connected\n"), ("renderD128", "connected\n")])
        {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            std::fs::write(folder.join(name).join("status"), state).unwrap();
        }
        assert_eq!(plugged_in(&folder), ["eDP-1", "HDMI-A-1"]);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(plugged_in(&folder).is_empty());
    }

    #[test]
    fn the_touchpad_can_rest() {
        let events = |pad: bool, pad_alone: bool| {
            let hands = Hands { pad, pad_alone, ..Hands::default() };
            let text = settings_of(&hands, &[], false);
            assert_eq!(text.matches("<sendEventsMode>").count(), 1);
            text.split("<sendEventsMode>").nth(1).unwrap().split('<').next().unwrap().to_string()
        };
        assert_eq!([events(true, false), events(true, true)], ["yes", "disabledOnExternalMouse"]);
        assert_eq!([events(false, false), events(false, true)], ["no", "no"]);
        let held = Hands { held_scroll: true, ..Hands::default() };
        assert_eq!(settings_of(&held, &[], false).matches("onbutton").count(), 1);
    }
}
