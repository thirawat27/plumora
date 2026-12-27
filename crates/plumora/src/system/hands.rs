//! How the mouse, the touchpad and the keyboard behave, in the files of labwc.

use super::*;
use crate::reactions::is_program;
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

/// What flashes in place of a sound, in the words of our labwc.
pub const FLASHES: [(&str, Label); 3] = [
    ("none", Label::Say(Word::Off)),
    ("title", Label::Say(Word::FlashTitle)),
    ("screen", Label::Say(Word::FlashScreen)),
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
        Word::Tap, Act::Tap, [First(Page::Mouse)], Then::Hands;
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
        Word::WhileTyping, Act::Typing, [More(Page::Mouse)], Then::Hands;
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
    /// The keyboards with their variants, such as `us` and `de(nodeadkeys)`.
    layouts: Vec<String> = Vec::new() => "layouts",
        own(read_own_layouts, |all| all.layouts.join(",")),
        Word::Layouts, Act::Layout, [First(Page::Keyboard)], Then::Hands;
    /// Whether Shift, Ctrl, Alt and Super stay after they were let go, and whether five times Shift asks for it.
    sticky: bool = false => "sticky", switch,
        Word::StickyKeys, Act::Sticky, [First(Page::Accessibility)], Then::Hands;
    sticky_ask: bool = true => "sticky-ask", switch,
        Word::StickyAsk, Act::StickyAsk, [More(Page::Accessibility)], Then::Hands;
    /// Whether a key counts only after it was held, for so many thousandths of a second.
    slow: bool = false => "slow-keys", switch,
        Word::SlowKeys, Act::SlowKeys, [First(Page::Accessibility)], Then::Hands;
    slow_time: u32 = 300 => "slow-time", number(50..=5000, 50..=2000, " ms"),
        Word::SlowTime, Act::SlowTime, [First(Page::Accessibility)], Then::Hands;
    /// Whether the same key does not count again within a time.
    bounce: bool = false => "bounce-keys", switch,
        Word::BounceKeys, Act::BounceKeys, [More(Page::Accessibility)], Then::Hands;
    bounce_time: u32 = 500 => "bounce-time", number(50..=5000, 50..=2000, " ms"),
        Word::BounceTime, Act::BounceTime, [More(Page::Accessibility)], Then::Hands;
    lock_sign: bool = true => "lock-sign", switch,
        Word::LockSign, Act::LockSign, [More(Page::Accessibility)], Then::Hands;
    key_sounds: bool = false => "key-sounds", switch,
        Word::KeySounds, Act::KeySounds, [More(Page::Accessibility)], Then::Hands;
    /// Whether the number pad moves the pointer, how far in a second, and how long it takes to be that fast.
    mouse_keys: bool = false => "mouse-keys", switch,
        Word::MouseKeys, Act::MouseKeys, [First(Page::Accessibility)], Then::Hands;
    mouse_keys_speed: u32 = 800 => "mouse-keys-speed", number(50..=5000, 100..=3000, " px/s"),
        Word::MouseKeysSpeed, Act::MouseKeysSpeed, [First(Page::Accessibility)], Then::Hands;
    mouse_keys_ramp: u32 = 800 => "mouse-keys-ramp", number(0..=5000, 0..=3000, " ms"),
        Word::MouseKeysRamp, Act::MouseKeysRamp, [More(Page::Accessibility)], Then::Hands;
    /// Whether a pointer that rests clicks.
    hover: bool = false => "hover-click", switch,
        Word::HoverClick, Act::HoverClick, [First(Page::Accessibility)], Then::Hands;
    hover_time: u32 = 1200 => "hover-time", number(200..=5000, 200..=4000, " ms"),
        Word::HoverTime, Act::HoverTime, [First(Page::Accessibility)], Then::Hands;
    /// Whether the left button is the right one when it is held.
    hold: bool = false => "hold-click", switch,
        Word::HoldClick, Act::HoldClick, [More(Page::Accessibility)], Then::Hands;
    hold_time: u32 = 1200 => "hold-time", number(200..=5000, 200..=4000, " ms"),
        Word::HoldTime, Act::HoldTime, [More(Page::Accessibility)], Then::Hands;
    /// A place in `FLASHES`.
    flash: usize = 0 => "flash", choice(FLASHES),
        Word::Flash, Act::Flash, [First(Page::Accessibility)], Then::Hands;
    find_pointer: bool = false => "find-pointer", switch,
        Word::FindPointer, Act::FindPointer, [More(Page::Accessibility)], Then::Hands;
    /// Whether the magnifier is on, whether it takes the whole screen, how strong it is in percent, and
    /// whether it goes where somebody types.
    magnifier: bool = false => "magnifier", switch,
        Word::Magnifier, Act::Magnifier, [First(Page::Accessibility)], Then::Hands;
    magnifier_whole: bool = false => "magnifier-whole", either((false, Word::MagnifierLens), (true, Word::FlashScreen)),
        Word::MagnifierKind, Act::MagnifierKind, [First(Page::Accessibility)], Then::Hands;
    magnifier_size: u32 = 150 => "magnifier-size", number(125..=1000, 125..=600, "%"),
        Word::MagnifierSize, Act::MagnifierSize, [First(Page::Accessibility)], Then::Hands;
    magnifier_focus: bool = false => "magnifier-focus", switch,
        Word::MagnifierFocus, Act::MagnifierFocus, [First(Page::Accessibility)], Then::Hands;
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

    /// What helps those who cannot use a keyboard or a mouse as usual, for our labwc. Another one does not
    /// know these elements.
    fn help(&self) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        // Nothing is what 0 thousandths mean.
        let time = |on: bool, time: u32| if on { time } else { 0 };
        let parts = [
            ("stickyKeys", yes(self.sticky).to_string()),
            ("fiveShifts", yes(self.sticky_ask).to_string()),
            ("slowKeys", time(self.slow, self.slow_time).to_string()),
            ("bounceKeys", time(self.bounce, self.bounce_time).to_string()),
            ("lockSigns", yes(self.lock_sign).to_string()),
            ("keySounds", yes(self.key_sounds).to_string()),
            ("mouseKeys", yes(self.mouse_keys).to_string()),
            ("mouseSpeed", self.mouse_keys_speed.to_string()),
            ("mouseRamp", self.mouse_keys_ramp.to_string()),
            ("hoverClick", time(self.hover, self.hover_time).to_string()),
            ("holdClick", time(self.hold, self.hold_time).to_string()),
            ("flash", FLASHES[self.flash].0.to_string()),
            ("findPointer", yes(self.find_pointer).to_string()),
            ("magnify", yes(self.magnifier).to_string()),
            ("magnifyFocus", yes(self.magnifier_focus).to_string()),
        ];
        let parts: String =
            parts.iter().map(|(name, value)| format!("      <{name}>{value}</{name}>\n")).collect();
        format!("    <access>\n{parts}    </access>\n")
    }

    /// The part of the settings of labwc that belongs to the hands. It is read together with that
    /// of the system.
    fn window_settings(&self, style: &Style) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        // A touchpad with settings of its own does not look at those of all devices.
        let device = |name: &str| {
            format!(
                "    <device category=\"{name}\">\n      <pointerSpeed>{:.2}</pointerSpeed>\n      \
                 <naturalScroll>{}</naturalScroll>\n      <leftHanded>{}</leftHanded>\n      \
                 <tap>{}</tap>\n      <scrollFactor>{:.2}</scrollFactor>\n      \
                 <accelProfile>{}</accelProfile>\n      <disableWhileTyping>{}</disableWhileTyping>\n      \
                 <middleEmulation>{}</middleEmulation>\n    </device>\n",
                self.speed,
                yes(self.natural),
                yes(self.left),
                yes(self.tap),
                self.wheel as f32 / 100.0,
                if self.faster { "adaptive" } else { "flat" },
                yes(self.typing),
                yes(self.middle)
            )
        };
        let mut keys = frames::keys(style);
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
        let range = if style.snap { 10 } else { 0 };
        let (lens, high) = if self.magnifier_whole { (-1, -1) } else { (640, 360) };
        format!(
            "<?xml version=\"1.0\"?>\n{OURS}\n<labwc_config>\n  <core><gap>{}</gap><adaptiveSync>{}</adaptiveSync><allowTearing>{}</allowTearing></core>\n  \
             {}\n  {}\n  <resize><minimumArea>{}</minimumArea></resize>\n  \
             <placement><policy>{}</policy></placement>\n  \
             <focus><followMouse>{}</followMouse></focus>\n  \
             <snapping><range>{range}</range></snapping>\n  \
             <mouse>\n    <doubleClickTime>{}</doubleClickTime>\n{}  </mouse>\n  <plumora>\n    <tiling>{}</tiling>\n    \
             <animations>{}</animations>\n    <solid>{}</solid>\n    <screens>{}</screens>\n    <reader>{}</reader>\n{}{}  </plumora>\n  \
             <magnifier><width>{lens}</width><height>{high}</height><initScale>{:.2}</initScale></magnifier>\n  \
             <keyboard>\n    \
             <repeatRate>{}</repeatRate>\n    <repeatDelay>{}</repeatDelay>\n{numbers}{keys}  </keyboard>\n  \
             <theme>\n    <icon>{}</icon>\n    <titlebar><layout>{}</layout></titlebar>\n    \
             <dropShadows>{}</dropShadows>\n    <cornerRadius>{}</cornerRadius>\n    \
             <font><name>{}</name><size>10</size></font>\n  </theme>\n  <libinput>\n{}{}  </libinput>\n</labwc_config>\n",
            style.gap,
            yes(style.variable_rate),
            if style.games { "fullscreen" } else { "no" },
            frames::desktops(style),
            frames::switcher(style),
            style.grip,
            PLACES[style.place].0,
            yes(style.follow),
            self.double,
            frames::mouse(style),
            TILINGS[style.tiling].0,
            yes(!crate::shell::is_still()),
            style.others,
            yes(style.screens),
            yes(crate::reader::is_wanted()),
            frames::ours(style),
            self.help(),
            self.magnifier_size as f32 / 100.0,
            self.rate,
            self.delay,
            crate::themes::Kind::Icons.form(&style.icon_theme, false).as_deref().unwrap_or("Plumora"),
            frames::buttons(style),
            yes(style.shadows),
            style.corners,
            style.title_font(),
            device("default"),
            device("touchpad")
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
        let theme = style.pointers();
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

    /// Whether the file of the compositor is written here, and not by the person.
    pub fn are_followed() -> bool {
        let text = home(".config/labwc/rc.xml").map(|file| text_of(&file));
        text.is_none_or(|text| text.is_ok_and(|text| text.is_empty() || text.contains(OURS)))
    }

    /// Keeps them, and lets the compositor read them at once.
    pub fn set(&self) {
        self.write();
        let size = self.pointer.to_string();
        run(&["gsettings", "set", "org.gnome.desktop.interface", "cursor-size", &size]);
        run(&[
            "gsettings",
            "set",
            "org.gnome.desktop.peripherals.mouse",
            "double-click",
            &self.double.to_string(),
        ]);
        run(&["labwc", "--reconfigure"]);
    }

    /// Keeps them. The compositor reads them only when somebody tells it, so that this is enough for what it
    /// does already.
    pub fn write(&self) {
        let style = Style::read();
        keep("hands", &self.text());
        let Some(folder) = home(".config/labwc") else { return };
        let written = std::fs::create_dir_all(&folder).and_then(|()| {
            let own = folder.join("rc.xml");
            // Somebody who writes this file does not want it to be replaced. That holds too if we cannot read it.
            if text_of(&own).is_ok_and(|there| there.is_empty() || there.contains(OURS)) {
                let keys = shortcuts::Shortcuts::kept().bindings();
                write_whole(&own, with_keys(&self.window_settings(&style), &keys).as_bytes())?;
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
    }
}

/// The settings with the shortcuts of the person behind the keys that are there.
fn with_keys(settings: &str, keys: &str) -> String {
    settings.replacen("  </keyboard>\n", &format!("{keys}  </keyboard>\n"), 1)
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
            sticky: true,
            sticky_ask: false,
            slow: true,
            slow_time: 400,
            bounce: true,
            bounce_time: 700,
            lock_sign: false,
            key_sounds: true,
            mouse_keys: true,
            mouse_keys_speed: 1000,
            mouse_keys_ramp: 0,
            hover: true,
            hover_time: 900,
            hold: true,
            hold_time: 800,
            flash: 2,
            find_pointer: true,
            magnifier: true,
            magnifier_whole: true,
            magnifier_size: 300,
            magnifier_focus: true,
        };
        assert_eq!(hands.layouts, ["us", "de(nodeadkeys)", "th"]);
        assert_eq!(Hands::from_text(&hands.text()), hands);
        assert_eq!(Hands::from_text("nonsense\nrate=x\n"), Hands::default());
        // What is kept becomes a command of the compositor.
        assert!(Hands::from_text("layouts=us$(x),`y`,\n").layouts.is_empty());
        let text = hands.environment(&Style::default(), "");
        assert!(text.contains("XKB_DEFAULT_LAYOUT=us,de,th\nXKB_DEFAULT_VARIANT=,nodeadkeys,"));
        assert_eq!(
            hands.window_settings(&Style::default()).matches("<leftHanded>yes</leftHanded>").count(),
            2
        );
        assert!(text.contains("XKB_DEFAULT_OPTIONS=grp:alt_shift_toggle,caps:escape"));
        let style = Style { buttons_left: true, snap: false, place: 1, ..Style::default() };
        let text = hands.window_settings(&style);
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
        assert!(!odd.window_settings(&style).contains("W-F1"));
        assert_eq!(Hands::from_text(&odd.text()).keys[0], "");
    }

    /// People have these files already. The first one was written by version 0.1.0.
    #[test]
    fn a_file_of_the_first_version_is_read_as_before() {
        let file = "speed=-0.50\nnatural=yes\nleft=yes\ntap=no\nrate=40\ndelay=300\npointer=48\nwheel=250\n\
             faster=no\ntyping=no\nmiddle=yes\ndouble=300\nnumbers=yes\ncaps=caps:escape\n\
             change=grp:alt_shift_toggle\nkeys=foot.desktop,,a-b_c.d,,,\nlayouts=us,de(nodeadkeys),th\n";
        let hands = Hands::from_text(file);
        // Every line says something else than usual, so that none can be lost without being seen.
        let usual = Hands::default().text();
        assert!(file.lines().all(|line| !usual.lines().any(|known| known == line)));
        // What came later follows it, and is as usual.
        let later = hands.text().strip_prefix(file).unwrap().to_string();
        assert!(usual.ends_with(&later) && later.starts_with("sticky=no\n"));
        assert_eq!((hands.speed, hands.caps, hands.change), (-0.5, 2, 1));

        let few = Hands::from_text("speed=7\nrate=0\ndelay=5000\npointer=1\nof-later=yes\nwheel=x\ncaps=x\n");
        let wanted = Hands { speed: 1.0, rate: 1, delay: 2000, pointer: 16, ..Hands::default() };
        assert_eq!(few, wanted);
    }

    #[test]
    fn the_compositor_hears_what_helps() {
        let text = |hands: &Hands| hands.window_settings(&Style::default());
        let usual = text(&Hands::default());
        for part in [
            "<stickyKeys>no</stickyKeys>",
            "<fiveShifts>yes</fiveShifts>",
            // The time is kept, but does not count while the switch is off.
            "<slowKeys>0</slowKeys>",
            "<hoverClick>0</hoverClick>",
            "<flash>none</flash>",
            "<magnify>no</magnify>",
            "<width>640</width><height>360</height><initScale>1.50</initScale>",
        ] {
            assert!(usual.contains(part), "{part} is not in {usual}");
        }
        let helped = Hands {
            sticky: true,
            slow: true,
            bounce: true,
            bounce_time: 50,
            hold: true,
            flash: 1,
            magnifier: true,
            magnifier_whole: true,
            magnifier_size: 250,
            ..Hands::default()
        };
        let helped = text(&helped);
        for part in [
            "<stickyKeys>yes</stickyKeys>",
            "<slowKeys>300</slowKeys>",
            "<bounceKeys>50</bounceKeys>",
            "<holdClick>1200</holdClick>",
            "<flash>title</flash>",
            "<width>-1</width><height>-1</height><initScale>2.50</initScale>",
        ] {
            assert!(helped.contains(part), "{part} is not in {helped}");
        }
    }

    #[test]
    fn shortcuts_stand_with_the_other_keys() {
        let settings = Hands::default().window_settings(&Style::default());
        let text = with_keys(&settings, "    <keybind key=\"W-q\"/>\n");
        assert!(text.contains("<keybind key=\"W-q\"/>\n  </keyboard>\n"));
        assert_eq!(with_keys(&settings, ""), settings);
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
