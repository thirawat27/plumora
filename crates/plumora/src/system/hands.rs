//! How the mouse, the touchpad and the keyboard behave, in the files of labwc.

use super::pointers::{self, CLICKS, PEN_BUTTONS, Pointers, SCROLLS, TIPS};
use super::*;
use crate::setting::Place::{First, More};
use crate::setting::{self, About, Kind, Label, Limits, Setting, Then, settings};
use crate::shell::{Act, Page};
use crate::words::Word;
use undora_shared::files::{text_of, write_whole};

/// What Caps Lock can be, in the words of the keyboard rules and for people.
pub const CAPS: [(&str, Label); 4] = [
    ("", Label::Sign("Caps Lock")),
    ("ctrl:nocaps", Label::Sign("Ctrl")),
    ("caps:escape", Label::Sign("Esc")),
    ("caps:none", Label::Sign("\u{2014}")),
];
/// The keys that change between the keyboards.
pub const CHANGES: [(&str, Label); 4] = [
    ("grp:win_space_toggle", Label::Sign("Super+Space")),
    ("grp:alt_shift_toggle", Label::Sign("Alt+Shift")),
    ("grp:ctrl_shift_toggle", Label::Sign("Ctrl+Shift")),
    ("grp:caps_toggle", Label::Sign("Caps Lock")),
];

settings! {
    /// How the mouse, the touchpad and the keyboard behave.
    #[derive(Clone, Debug, PartialEq)]
    Hands, INPUT;

    /// From -1 to 1.
    speed: f32 = 0.0 => "speed",
        own(
            |all, value| all.speed = value.parse().unwrap_or(0.0_f32).clamp(-1.0, 1.0),
            |all| format!("{:.2}", all.speed)
        ),
        Word::PointerSpeed, Act::Speed, [First(Page::Mouse)], Then::Hands;
    natural: bool = false => "natural", switch,
        Word::Natural, Act::Natural, [First(Page::Mouse)], Then::Hands;
    left: bool = false => "left", switch,
        Word::LeftHanded, Act::Left, [First(Page::Mouse)], Then::Hands;
    tap: bool = true => "tap", switch,
        Word::Tap, Act::Tap, [First(Page::Touchpad)], Then::Hands;
    /// How often a held key comes in a second, and after how many thousandths of one.
    rate: u32 = 25 => "rate", number(1..=100, 10..=60, " / s"),
        Word::RepeatRate, Act::Rate, [More(Page::Keyboard)], Then::Hands;
    delay: u32 = 600 => "delay", number(100..=2000, 150..=1000, " ms"),
        Word::RepeatDelay, Act::Delay, [More(Page::Keyboard)], Then::Hands;
    /// The size of the pointer.
    pointer: u32 = 30 => "pointer", number(16..=96, " px"),
        Word::PointerSize, Act::PointerSize, [First(Page::Mouse), First(Page::Accessibility)], Then::Hands;
    /// How far the wheel turns the page, in percent.
    wheel: u32 = 100 => "wheel", number(25..=300, "%"),
        Word::WheelSpeed, Act::Wheel, [More(Page::Mouse)], Then::Hands;
    /// Whether the pointer goes further when the mouse is moved quickly.
    faster: bool = true => "faster", switch,
        Word::Faster, Act::Faster, [More(Page::Mouse)], Then::Hands;
    /// Whether the touchpad rests while somebody types.
    typing: bool = true => "typing", switch,
        Word::WhileTyping, Act::Typing, [First(Page::Touchpad)], Then::Hands;
    /// Whether both buttons at once are the one in the middle.
    middle: bool = false => "middle", switch,
        Word::MiddleClick, Act::Middle, [More(Page::Mouse)], Then::Hands;
    /// The longest time between the two parts of a double click, in thousandths of a second.
    double: u32 = 500 => "double", number(200..=1000, " ms"),
        Word::DoubleClick, Act::Double, [More(Page::Mouse)], Then::Hands;
    numbers: bool = false => "numbers", switch,
        Word::NumLock, Act::Numbers, [More(Page::Keyboard)], Then::Hands;
    /// Places in `CAPS` and `CHANGES`.
    caps: usize = 0 => "caps", choice(CAPS),
        Word::CapsLock, Act::Caps, [More(Page::Keyboard)], Then::Hands;
    change: usize = 0 => "change", choice(CHANGES),
        Word::ChangeKeys, Act::ChangeKeys, [First(Page::Keyboard)], Then::Hands;
    /// The programs that Super+F1 and the keys after it start, by their identifiers.
    keys: [String; 6] = Default::default() => "keys",
        own(read_keys, |all| all.keys.join(",")),
        Word::KeysPage, Act::Key(0), [First(Page::Keys)], Then::Hands;
    /// How far the pointer goes with a button held before something moves with it.
    drag: u32 = 8 => "drag", number(1..=100, 1..=40, " px"),
        Word::DragFrom, Act::DragFrom, [More(Page::Mouse)], Then::Hands;
    /// Whether the page moves with the mouse while its middle button is held.
    held_scroll: bool = false => "held-scroll", switch,
        Word::HeldScroll, Act::HeldScroll, [More(Page::Mouse)], Then::Hands;
    /// Whether the touchpad does anything, and whether it does while there is a mouse.
    pad: bool = true => "touchpad", switch,
        Word::Touchpad, Act::Pad, [First(Page::Touchpad)], Then::Hands;
    pad_alone: bool = false => "touchpad-alone", switch,
        Word::PadAlone, Act::PadAlone, [First(Page::Touchpad)], Then::Hands;
    pad_speed: f32 = 0.0 => "touchpad-speed",
        own(
            |all, value| all.pad_speed = value.parse().unwrap_or(0.0_f32).clamp(-1.0, 1.0),
            |all| format!("{:.2}", all.pad_speed)
        ),
        Word::PadSpeed, Act::PadSpeed, [First(Page::Touchpad)], Then::Hands;
    pad_faster: bool = true => "touchpad-faster", switch,
        Word::PadFaster, Act::PadFaster, [More(Page::Touchpad)], Then::Hands;
    /// The page follows the fingers, as on phones and on the touchpads of other systems.
    pad_natural: bool = true => "touchpad-natural", switch,
        Word::PadNatural, Act::PadNatural, [First(Page::Touchpad)], Then::Hands;
    pad_wheel: u32 = 100 => "touchpad-wheel", number(25..=300, "%"),
        Word::PadWheel, Act::PadWheel, [More(Page::Touchpad)], Then::Hands;
    pad_scroll: usize = 0 => "touchpad-scroll", choice(SCROLLS),
        Word::PadScroll, Act::PadScroll, [First(Page::Touchpad)], Then::Hands;
    click: usize = 0 => "touchpad-click", choice(CLICKS),
        Word::PadClick, Act::PadClick, [More(Page::Touchpad)], Then::Hands;
    /// Whether a tap and then a finger that stays moves something, and whether that goes on for a moment
    /// after the finger has left.
    tap_drag: bool = true => "tap-drag", switch,
        Word::TapDrag, Act::TapDrag, [More(Page::Touchpad)], Then::Hands;
    drag_lock: bool = false => "drag-lock", switch,
        Word::DragLock, Act::DragLock, [More(Page::Touchpad)], Then::Hands;
    /// The screen below the finger, or below the pen. Empty is the one that fits by itself.
    touch_screen: String = String::new() => "touch-screen",
        own(|all, value| all.touch_screen = name_of_screen(value), |all| all.touch_screen.clone()),
        Word::TouchScreen, Act::TouchScreen, [First(Page::Display)], Then::Hands;
    pen_screen: String = String::new() => "pen-screen",
        own(|all, value| all.pen_screen = name_of_screen(value), |all| all.pen_screen.clone()),
        Word::PenScreen, Act::PenScreen, [First(Page::Pen)], Then::Hands;
    pen_left: bool = false => "pen-left-handed", switch,
        Word::PenLeft, Act::PenLeft, [First(Page::Pen)], Then::Hands;
    pen_tip: usize = 1 => "pen-tip", choice(TIPS),
        Word::PenTip, Act::PenTip, [First(Page::Pen)], Then::Hands;
    pen_first: usize = 0 => "pen-button", choice(PEN_BUTTONS),
        Word::PenButton, Act::PenFirst, [First(Page::Pen)], Then::Hands;
    pen_second: usize = 1 => "pen-second-button", choice(PEN_BUTTONS),
        Word::PenSecondButton, Act::PenSecond, [First(Page::Pen)], Then::Hands;
    /// Whether the pointer goes on from where it is, as with a mouse, and how far.
    pen_as_mouse: bool = false => "pen-as-mouse", switch,
        Word::PenAsMouse, Act::PenAsMouse, [More(Page::Pen)], Then::Hands;
    pen_speed: u32 = 100 => "pen-speed", number(25..=300, "%"),
        Word::PenSpeed, Act::PenSpeed, [More(Page::Pen)], Then::Hands;
    /// The part of the tablet that is used, in millimeters. 0 is up to its end.
    pen_from_left: u32 = 0 => "pen-from-left", number(0..=600, 0..=300, " mm"),
        Word::PenFromLeft, Act::PenFromLeft, [More(Page::Pen)], Then::Hands;
    pen_from_top: u32 = 0 => "pen-from-top", number(0..=600, 0..=300, " mm"),
        Word::PenFromTop, Act::PenFromTop, [More(Page::Pen)], Then::Hands;
    pen_width: u32 = 0 => "pen-width", number(0..=600, 0..=400, " mm"),
        Word::PenWidth, Act::PenWidth, [More(Page::Pen)], Then::Hands;
    pen_height: u32 = 0 => "pen-height", number(0..=600, 0..=300, " mm"),
        Word::PenHeight, Act::PenHeight, [More(Page::Pen)], Then::Hands;
    /// The keyboards with their variants, such as `us` and `de(nodeadkeys)`.
    layouts: Vec<String> = Vec::new() => "layouts",
        own(read_own_layouts, |all| all.layouts.join(",")),
        Word::Layouts, Act::Layout, [First(Page::Keyboard)], Then::Hands;
}

fn read_keys(hands: &mut Hands, value: &str) {
    for (key, name) in hands.keys.iter_mut().zip(value.split(',')) {
        *key = if is_program(name) { name.to_string() } else { String::new() };
    }
}

fn read_own_layouts(hands: &mut Hands, value: &str) {
    let is_safe = |name: &&str| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-()".contains(c))
    };
    hands.layouts = value.split(',').filter(is_safe).map(str::to_string).collect();
}

fn name_of_screen(value: &str) -> String {
    if pointers::is_screen(value) { value.to_string() } else { String::new() }
}

/// Whether the name of a program can stand in the files of others.
fn is_program(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.+".contains(c))
}

const OURS: &str = "<!-- Written by the settings of Plumora; delete this line to keep your own. -->";
const OUR_BLOCK: [&str; 2] = ["# Plumora settings", "# End of the Plumora settings"];

impl Hands {
    pub fn read() -> Self {
        let mut hands = Self::from_text(&kept("hands").unwrap_or_default());
        if hands.layouts.is_empty() {
            let value = |name: &str| std::env::var(name).unwrap_or_default();
            hands.layouts = layouts(&value("XKB_DEFAULT_LAYOUT"), &value("XKB_DEFAULT_VARIANT"));
        }
        hands
    }

    fn from_text(text: &str) -> Self {
        setting::from_text(INPUT, text)
    }

    /// With another value for one of them, if that is possible.
    pub fn with(&self, name: &str, value: &str) -> Option<Self> {
        setting::with(INPUT, self, name, value)
    }

    pub fn text(&self) -> String {
        setting::text(INPUT, self)
    }

    /// The part of the settings of labwc that belongs to the hands. It is read together with that
    /// of the system.
    fn window_settings(&self, style: &Style, pointers: &str) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        let mut keys = String::new();
        for (index, name) in
            self.keys.iter().enumerate().filter(|(_, name)| !name.is_empty() && is_program(name))
        {
            let key = index + 1;
            keys += &format!(
                "    <keybind key=\"W-F{key}\"><action name=\"Execute\" command=\"plumora start \
                 {name}\"/></keybind>\n"
            );
        }
        let numbers = if self.numbers { "    <numlock>on</numlock>\n" } else { "" };
        let buttons = if style.buttons_left { "close,iconify,max:icon" } else { "icon:iconify,max,close" };
        let range = if style.snap { 10 } else { 0 };
        format!(
            "<?xml version=\"1.0\"?>\n{OURS}\n<labwc_config>\n  <core><gap>{}</gap><adaptiveSync>{}</adaptiveSync><allowTearing>{}</allowTearing></core>\n  \
             <desktops number=\"{}\"/>\n  \
             <placement><policy>{}</policy></placement>\n  \
             <focus><followMouse>{}</followMouse></focus>\n  \
             <snapping><range>{range}</range></snapping>\n  \
             <mouse><doubleClickTime>{}</doubleClickTime></mouse>\n  <plumora>\n    <tiling>{}</tiling>\n    \
             <animations>{}</animations>\n    <solid>{}</solid>\n    <screens>{}</screens>\n    <swipe>{}</swipe>\n    <corner>{}</corner>\n  </plumora>\n  \
             <keyboard>\n    \
             <repeatRate>{}</repeatRate>\n    <repeatDelay>{}</repeatDelay>\n{numbers}{keys}  </keyboard>\n  \
             <theme>\n    <titlebar><layout>{buttons}</layout></titlebar>\n    \
             <dropShadows>{}</dropShadows>\n    <cornerRadius>{}</cornerRadius>\n    \
             <font><name>{}</name><size>10</size></font>\n  </theme>\n{pointers}</labwc_config>\n",
            style.gap,
            yes(style.variable_rate),
            if style.games { "fullscreen" } else { "no" },
            style.spaces,
            PLACES[style.place].0,
            yes(style.follow),
            self.double,
            TILINGS[style.tiling].0,
            yes(!crate::shell::is_still()),
            style.others,
            yes(style.screens),
            yes(style.swipe),
            yes(style.hot_corner),
            self.rate,
            self.delay,
            yes(style.shadows),
            style.corners,
            style.font
        )
    }

    /// The names for the compositor, which knows two lists instead of one. `own` are the options of the
    /// keyboard that the person has chosen for the whole computer.
    fn environment(&self, style: &Style, own: &str) -> String {
        let split = |name: &String| {
            let (name, variant) = name.split_once('(').unwrap_or((name, ""));
            (name.to_string(), variant.trim_end_matches(')').to_string())
        };
        let (names, variants): (Vec<_>, Vec<_>) = self.layouts.iter().map(split).unzip();
        let theme = pointer_theme(style.pointer);
        let mut lines = vec![format!("XCURSOR_SIZE={}", self.pointer), format!("XCURSOR_THEME={theme}")];
        // What was chosen in the settings takes the place of what does the same.
        let is_replaced = |name: &str| {
            let is_caps = name.starts_with("caps:") || name.starts_with("ctrl:") && name.contains("caps");
            (self.change > 0 && name.starts_with("grp:")) || (self.caps > 0 && is_caps)
        };
        let chosen = [CHANGES[self.change].0, CAPS[self.caps].0];
        let own = own.split(',').filter(|name| !chosen.contains(name) && !is_replaced(name));
        let options: Vec<_> = chosen.into_iter().chain(own).filter(|name| !name.is_empty()).collect();
        lines.push(format!("XKB_DEFAULT_OPTIONS={}", options.join(",")));
        if !names.is_empty() {
            lines.push(format!("XKB_DEFAULT_LAYOUT={}", names.join(",")));
            lines.push(format!("XKB_DEFAULT_VARIANT={}", variants.join(",")));
        }
        lines.join("\n")
    }

    /// Keeps them, and lets the compositor read them at once.
    pub fn set(&self) {
        let style = Style::read();
        keep("hands", &self.text());
        let windows = self.window_settings(&style, &self.pointers());
        let Some(folder) = home(".config/labwc") else { return };
        let written = std::fs::create_dir_all(&folder).and_then(|()| {
            let own = folder.join("rc.xml");
            // Somebody who writes this file does not want it to be replaced. That holds too if we cannot read it.
            if text_of(&own).is_ok_and(|there| there.is_empty() || there.contains(OURS)) {
                write_whole(&own, windows.as_bytes())?;
            }
            let file = folder.join("environment");
            let there = text_of(&file)?;
            let options = KEYBOARD.iter().find_map(|file| std::fs::read_to_string(file).ok());
            let options = own_options(&options.unwrap_or_default());
            write_whole(&file, with_block(&there, &self.environment(&style, &options)).as_bytes())
        });
        if let Err(error) = written {
            eprintln!("the settings of the mouse and the keyboard were not kept: {error}");
        }
        let size = self.pointer.to_string();
        run(&["gsettings", "set", "org.gnome.desktop.interface", "cursor-size", &size]);
        run(&[
            "gsettings",
            "set",
            "org.gnome.desktop.peripherals.mouse",
            "double-click",
            &self.double.to_string(),
        ]);
        run(&[
            "gsettings",
            "set",
            "org.gnome.desktop.peripherals.mouse",
            "drag-threshold",
            &self.drag.to_string(),
        ]);
        run(&["labwc", "--reconfigure"]);
    }

    fn pointers(&self) -> String {
        pointers::settings_of(self, &pointers::plugged_screens(), Pointers::read().pen_on_glass)
    }

    /// A touchscreen or a pen belongs to a screen, which can have come since these files were written. Until then
    /// a finger does not hit what is below it on a screen that is turned, or on one of two.
    pub fn follow_screens() {
        let there = Pointers::read();
        if there.glasses.is_empty() && !there.pen_on_glass {
            return;
        }
        let hands = Self::read();
        let written = home(".config/labwc/rc.xml").and_then(|file| text_of(&file).ok()).unwrap_or_default();
        if !written.contains(&hands.pointers()) {
            hands.set();
        }
    }
}

/// Where Debian and then all others keep the keyboard, in the same form. `plumora-session` begins with it,
/// but the file of the compositor comes later and replaces that.
const KEYBOARD: [&str; 2] = ["/etc/default/keyboard", "/etc/vconsole.conf"];

/// The options in that file, without what could be more than a name for the compositor.
fn own_options(text: &str) -> String {
    let line = text.lines().rev().find_map(|line| line.trim().strip_prefix("XKBOPTIONS="));
    let is_safe = |name: &&str| name.chars().all(|c| c.is_ascii_alphanumeric() || "_-:.+()".contains(c));
    let names = line.unwrap_or_default().trim_matches(['"', '\'']).split(',').map(str::trim);
    names.filter(is_safe).collect::<Vec<_>>().join(",")
}

/// A text with our lines in it, in the place of those of the last time. If somebody has deleted the
/// line that ends them, nobody knows which lines are ours: all stay, and the new ones come later.
fn with_block(text: &str, block: &str) -> String {
    let mut rest = String::new();
    let mut ours: Option<String> = None;
    for line in text.lines() {
        if line == OUR_BLOCK[0] {
            rest += &ours.replace(String::new()).unwrap_or_default();
        } else if line == OUR_BLOCK[1] {
            ours = None;
        } else {
            let kept = ours.as_mut().unwrap_or(&mut rest);
            kept.push_str(line);
            kept.push('\n');
        }
    }
    rest += &ours.unwrap_or_default();
    format!("{rest}{}\n{block}\n{}\n", OUR_BLOCK[0], OUR_BLOCK[1])
}

/// `us,de` and `,nodeadkeys` as `us` and `de(nodeadkeys)`.
fn layouts(names: &str, variants: &str) -> Vec<String> {
    let variants: Vec<&str> = variants.split(',').collect();
    let names = names.split(',').enumerate().filter(|(_, name)| !name.is_empty());
    names
        .map(|(index, name)| match variants.get(index) {
            Some(variant) if !variant.is_empty() => format!("{name}({variant})"),
            _ => name.to_string(),
        })
        .collect()
}

/// All keyboards that the system knows, with their names.
pub fn known_layouts() -> Vec<(String, String)> {
    let text = std::fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default();
    read_layouts(&text)
}

fn read_layouts(text: &str) -> Vec<(String, String)> {
    let lines = text.lines().skip_while(|line| !line.starts_with("! layout")).skip(1);
    let lines = lines.take_while(|line| !line.starts_with('!'));
    let mut found: Vec<(String, String)> = lines
        .filter_map(|line| line.trim().split_once(char::is_whitespace))
        .filter(|(code, _)| *code != "custom")
        .map(|(code, name)| (code.to_string(), name.trim().to_string()))
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_are_kept_as_they_are() {
        let hands = Hands {
            speed: -0.5,
            natural: true,
            left: true,
            tap: false,
            rate: 40,
            delay: 300,
            pointer: 48,
            wheel: 250,
            faster: false,
            typing: false,
            middle: true,
            double: 300,
            numbers: true,
            caps: 2,
            change: 1,
            keys: ["foot.desktop", "", "a-b_c.d", "", "", ""].map(str::to_string),
            layouts: layouts("us,de,th", ",nodeadkeys"),
            pad: false,
            pad_speed: 0.25,
            click: 1,
            touch_screen: "eDP-1".to_string(),
            pen_width: 120,
            ..Hands::default()
        };
        assert_eq!(hands.layouts, ["us", "de(nodeadkeys)", "th"]);
        assert_eq!(Hands::from_text(&hands.text()), hands);
        assert_eq!(Hands::from_text("nonsense\nrate=x\n"), Hands::default());
        // What is kept becomes a command of the compositor.
        assert!(Hands::from_text("layouts=us$(x),`y`,\n").layouts.is_empty());
        let text = hands.environment(&Style::default(), "");
        assert!(text.contains("XKB_DEFAULT_LAYOUT=us,de,th\nXKB_DEFAULT_VARIANT=,nodeadkeys,"));
        assert_eq!(
            hands
                .window_settings(&Style::default(), &pointers::settings_of(&hands, &[], false))
                .matches("<leftHanded>yes</leftHanded>")
                .count(),
            2
        );
        assert!(text.contains("XKB_DEFAULT_OPTIONS=grp:alt_shift_toggle,caps:escape"));
        let style = Style { buttons_left: true, snap: false, place: 1, ..Style::default() };
        let text = hands.window_settings(&style, &pointers::settings_of(&hands, &[], false));
        for part in [
            "<keybind key=\"W-F1\"><action name=\"Execute\" command=\"plumora start foot.desktop\"/>",
            "<keybind key=\"W-F3\">",
            "<layout>close,iconify,max:icon</layout>",
            "<range>0</range>",
            "<policy>center</policy>",
            "<numlock>on</numlock>",
            "<accelProfile>flat</accelProfile>",
        ] {
            assert!(text.contains(part), "{part} is not in {text}");
        }
        assert!(!text.contains("W-F2"));
        // The name of a program comes from a file, and goes into one that starts programs.
        let odd = Hands { keys: ["a\"/><b", "", "", "", "", ""].map(str::to_string), ..Hands::default() };
        assert!(!odd.window_settings(&style, "").contains("W-F1"));
        assert_eq!(Hands::from_text(&odd.text()).keys[0], "");
    }

    /// People have these files already. The first one was written by version 0.1.0.
    #[test]
    fn a_file_of_the_first_version_is_read_as_before() {
        let file = "speed=-0.50\nnatural=yes\nleft=yes\ntap=no\nrate=40\ndelay=300\npointer=48\nwheel=250\n\
             faster=no\ntyping=no\nmiddle=yes\ndouble=300\nnumbers=yes\ncaps=caps:escape\n\
             change=grp:alt_shift_toggle\nkeys=foot.desktop,,a-b_c.d,,,\ndrag=20\nheld-scroll=yes\ntouchpad=no\ntouchpad-alone=yes\n\
             touchpad-speed=0.25\ntouchpad-faster=no\ntouchpad-natural=no\ntouchpad-wheel=50\n\
             touchpad-scroll=edge\ntouchpad-click=clickfinger\ntap-drag=no\ndrag-lock=yes\n\
             touch-screen=eDP-1\npen-screen=HDMI-A-1\npen-left-handed=yes\npen-tip=firm\npen-button=middle\n\
             pen-second-button=left\npen-as-mouse=yes\npen-speed=50\npen-from-left=5\npen-from-top=6\n\
             pen-width=120\npen-height=80\nlayouts=us,de(nodeadkeys),th\n";
        let hands = Hands::from_text(file);
        // Every line says something else than usual, so that none can be lost without being seen.
        let usual = Hands::default().text();
        assert!(file.lines().all(|line| !usual.lines().any(|known| known == line)));
        assert_eq!(hands.text(), file);
        assert_eq!((hands.speed, hands.caps, hands.change), (-0.5, 2, 1));

        let few = Hands::from_text("speed=7\nrate=0\ndelay=5000\npointer=1\nof-later=yes\nwheel=x\ncaps=x\n");
        let wanted = Hands { speed: 1.0, rate: 1, delay: 2000, pointer: 16, ..Hands::default() };
        assert_eq!(few, wanted);
    }

    #[test]
    fn options_of_the_keyboard_stay() {
        let options = |hands: Hands, file: &str| {
            let text = hands.environment(&Style::default(), &own_options(file));
            text.lines().find_map(|line| line.strip_prefix("XKB_DEFAULT_OPTIONS=")).unwrap().to_string()
        };
        let file = "XKBLAYOUT=\"us\"\nXKBOPTIONS=\"ctrl:nocaps,compose:ralt,grp:win_space_toggle\"\n";
        assert_eq!(options(Hands::default(), file), "grp:win_space_toggle,ctrl:nocaps,compose:ralt");
        // Two ways to change, or two meanings of one key, are not what somebody has chosen.
        let chosen = Hands { change: 1, caps: 2, ..Hands::default() };
        assert_eq!(options(chosen, file), "grp:alt_shift_toggle,caps:escape,compose:ralt");
        for nothing in
            ["", "XKBOPTIONS=\n", "XKBOPTIONS=\"\"\n", "#XKBOPTIONS=a:b\n", "XKBOPTIONS=$(x),`y`\n"]
        {
            assert_eq!(options(Hands::default(), nothing), "grp:win_space_toggle", "{nothing}");
        }
    }

    #[test]
    fn lines_of_the_person_stay() {
        let own = "GTK_THEME=x\n";
        let first = with_block(own, "A=1");
        assert_eq!(first, "GTK_THEME=x\n# Plumora settings\nA=1\n# End of the Plumora settings\n");
        assert_eq!(with_block(&first, "A=2"), first.replace("A=1", "A=2"));
        // The end of our lines is gone: what a person wrote after them stays.
        let broken = format!("{}\nA=1\nMINE=1\n", OUR_BLOCK[0]);
        assert_eq!(
            with_block(&broken, "A=2"),
            format!("A=1\nMINE=1\n{}\nA=2\n{}\n", OUR_BLOCK[0], OUR_BLOCK[1])
        );
    }

    #[test]
    fn keyboards_are_read() {
        let text = "! model\n  pc101 Generic\n\n! layout\n  us              English (US)\n  \
            ara             Arabic\n  custom          A user-defined custom Layout\n\n! variant\n  chr us: Cherokee\n";
        let names = [("ara", "Arabic"), ("us", "English (US)")];
        assert_eq!(read_layouts(text), names.map(|(a, b)| (a.to_string(), b.to_string())));
    }
}
