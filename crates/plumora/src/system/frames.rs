//! What labwc does with the windows and the workspaces, in the words of its file.

use crate::reactions::{CORNERS, EDGES, FINGERS, Reaction, WAYS};
use crate::setting::Label;
use crate::style::Style;
use crate::words::Word;

/// What a click on the title of a window can do.
pub const CLICKS: [(&str, Label); 8] = [
    ("nothing", Label::Say(Word::Nothing)),
    ("fill", Label::Say(Word::FillScreen)),
    ("roll", Label::Say(Word::RollUp)),
    ("hide", Label::Say(Word::PutAway)),
    ("behind", Label::Say(Word::BehindOthers)),
    ("top", Label::Say(Word::OnTop)),
    ("everywhere", Label::Say(Word::OnEverySpace)),
    ("menu", Label::Say(Word::WindowMenu)),
];

/// The same with the wheel, which has a way back.
pub const WHEELS: [(&str, Label); 5] = [
    ("nothing", Label::Say(Word::Nothing)),
    ("fill", Label::Say(Word::FillScreen)),
    ("roll", Label::Say(Word::RollUp)),
    ("hide", Label::Say(Word::PutAway)),
    ("behind", Label::Say(Word::BehindOthers)),
];

/// The keys with which the mouse moves a window that is taken anywhere.
pub const MOVE_KEYS: [(&str, Label); 3] =
    [("super", Label::Sign("Super")), ("alt", Label::Sign("Alt")), ("none", Label::Say(Word::Nothing))];

/// How Alt+Tab shows the windows, in the words of labwc.
pub const SWITCHERS: [(&str, Label); 3] = [
    ("thumbnail", Label::Say(Word::Pictures)),
    ("icons", Label::Say(Word::AsIcons)),
    ("classic", Label::Say(Word::AsList)),
];

/// How long a window waits at the edge of the screen before the next workspace comes.
const TURN: u32 = 500;

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

/// For text that a person has typed.
pub fn escaped(text: &str) -> String {
    let sign = |c: char| match c {
        '&' => "&amp;".to_string(),
        '<' => "&lt;".to_string(),
        '>' => "&gt;".to_string(),
        '"' => "&quot;".to_string(),
        '\'' => "&apos;".to_string(),
        c => c.to_string(),
    };
    text.chars().map(sign).collect()
}

// ---- The buttons on the title

/// What can stand on a title, in the words of labwc and for people.
pub const BUTTONS: [(&str, Word); 7] = [
    ("icon", Word::ProgramIcon),
    ("menu", Word::WindowMenu),
    ("iconify", Word::PutAway),
    ("max", Word::FillScreen),
    ("close", Word::Close),
    ("shade", Word::RollUp),
    ("desk", Word::OnEverySpace),
];

/// The buttons at the left and at the right of the title, as places in `BUTTONS`.
pub type Sides = [Vec<usize>; 2];

pub fn usual_sides(left: bool) -> Sides {
    read_sides(if left { "close,iconify,max:icon" } else { "icon:iconify,max,close" }).unwrap_or_default()
}

/// `icon:iconify,max,close`, with each button once. Without a colon it is nothing of the kind.
pub fn read_sides(text: &str) -> Option<Sides> {
    let (left, right) = text.split_once(':')?;
    let mut sides = Sides::default();
    for (side, names) in [left, right].into_iter().enumerate() {
        for name in names.split(',').map(str::trim) {
            let known = BUTTONS.iter().position(|(known, _)| *known == name);
            if let Some(button) = known.filter(|button| !sides.iter().flatten().any(|other| other == button))
            {
                sides[side].push(button);
            }
        }
    }
    Some(sides)
}

pub fn write_sides(sides: &Sides) -> String {
    let side = |side: &Vec<usize>| side.iter().map(|button| BUTTONS[*button].0).collect::<Vec<_>>().join(",");
    format!("{}:{}", side(&sides[0]), side(&sides[1]))
}

/// Moves a button by one place. At the title it goes to the other side of it.
pub fn moved(mut sides: Sides, button: usize, to_right: bool) -> Sides {
    let Some(side) = sides.iter().position(|side| side.contains(&button)) else { return sides };
    let place = sides[side].iter().position(|known| *known == button).unwrap_or(0);
    let last = sides[side].len() - 1;
    match (to_right, side) {
        (true, _) if place < last => sides[side].swap(place, place + 1),
        (false, _) if place > 0 => sides[side].swap(place, place - 1),
        (true, 0) => {
            sides[0].remove(place);
            sides[1].insert(0, button);
        }
        (false, 1) => {
            sides[1].remove(place);
            sides[0].push(button);
        }
        _ => {}
    }
    sides
}

// ---- The parts of the file

pub fn desktops(style: &Style) -> String {
    let count = style.spaces as usize;
    if style.space_names.iter().take(count).all(String::is_empty) {
        return format!("<desktops number=\"{count}\"/>");
    }
    let name = |index: usize| match style.space_names.get(index) {
        Some(name) if !name.is_empty() => escaped(name),
        _ => (index + 1).to_string(),
    };
    let names: String = (0..count).map(|index| format!("<name>{}</name>", name(index))).collect();
    format!("<desktops number=\"{count}\"><names>{names}</names></desktops>")
}

fn click(name: &str) -> &'static str {
    match name {
        "fill" => "<action name=\"ToggleMaximize\"/>",
        "roll" => "<action name=\"ToggleShade\"/>",
        "hide" => "<action name=\"Iconify\"/>",
        "behind" => "<action name=\"Lower\"/>",
        "top" => "<action name=\"ToggleAlwaysOnTop\"/>",
        "everywhere" => "<action name=\"ToggleOmnipresent\"/>",
        "menu" => "<action name=\"ShowMenu\" menu=\"client-menu\" atCursor=\"yes\"/>",
        _ => "",
    }
}

/// What the wheel does when it turns up and when it turns down.
fn wheel(name: &str) -> [&'static str; 2] {
    const TAKE: &str = "<action name=\"Focus\"/><action name=\"Raise\"/>";
    match name {
        "fill" => [
            "<action name=\"Focus\"/><action name=\"Raise\"/><action name=\"Maximize\"/>",
            "<action name=\"UnMaximize\"/>",
        ],
        "roll" => [
            "<action name=\"Unfocus\"/><action name=\"Shade\"/>",
            "<action name=\"Unshade\"/><action name=\"Focus\"/>",
        ],
        "hide" => ["", "<action name=\"Iconify\"/>"],
        "behind" => [TAKE, "<action name=\"Lower\"/>"],
        _ => ["", ""],
    }
}

/// What the buttons of the mouse and the wheel do. What is empty takes away what labwc does otherwise.
pub fn mouse(style: &Style) -> String {
    let bind = |button: &str, event: &str, actions: &str| {
        format!("<mousebind button=\"{button}\" action=\"{event}\">{actions}</mousebind>")
    };
    let title = [
        ("Left", "DoubleClick", style.title_double),
        ("Middle", "Click", style.title_middle),
        ("Right", "Click", style.title_right),
    ];
    let title: String = title.map(|(button, event, now)| bind(button, event, click(CLICKS[now].0))).concat();
    let [up, down] = wheel(WHEELS[style.title_wheel].0);
    let turn = |way: &str, actions: &str| {
        format!("<mousebind direction=\"{way}\" action=\"Scroll\">{actions}</mousebind>")
    };
    let bar = turn("Up", up) + &turn("Down", down);
    let moves = |key: &str| {
        let take = "<action name=\"Focus\"/><action name=\"Raise\"/>";
        [("Left", "Move"), ("Right", "Resize")].map(|(button, action)| {
            let button = format!("{key}-{button}");
            bind(&button, "Press", take) + &bind(&button, "Drag", &format!("<action name=\"{action}\"/>"))
        })
    };
    let nothing =
        || ["W-Left", "W-Right"].map(|button| bind(button, "Press", "") + &bind(button, "Drag", ""));
    let frame = match MOVE_KEYS[style.move_key].0 {
        "alt" => nothing().concat() + &moves("A").concat(),
        "none" => nothing().concat(),
        _ => String::new(),
    };
    let context = |name: &str, binds: &str| format!("    <context name=\"{name}\">{binds}</context>\n");
    let mut text = format!("    <default/>\n{}{}", context("Title", &title), context("Titlebar", &bar));
    // Where nothing of the desktop is, labwc would show a menu of its own.
    text += &context("Root", &["Left", "Middle", "Right"].map(|button| bind(button, "Press", "")).concat());
    if !frame.is_empty() {
        text += &context("Frame", &frame);
    }
    text
}

/// What the keys do that depend on the settings of the windows.
pub fn keys(style: &Style) -> String {
    let workspace = if style.switch_all { "all" } else { "current" };
    let output = if style.switch_here { "focused" } else { "all" };
    let round = yes(style.round);
    let mut text = String::new();
    for (key, action) in [("A-Tab", "NextWindow"), ("A-S-Tab", "PreviousWindow")] {
        text += &format!(
            "    <keybind key=\"{key}\"><action name=\"{action}\" workspace=\"{workspace}\" \
             output=\"{output}\"/></keybind>\n"
        );
    }
    for (key, to) in [("C-W-Left", "left"), ("C-W-Right", "right")] {
        text += &format!(
            "    <keybind key=\"{key}\"><action name=\"GoToDesktop\" to=\"{to}\" wrap=\"{round}\"/></keybind>\n"
        );
    }
    text
}

/// What only our labwc can do, between the tags of its own part.
pub fn ours(style: &Style) -> String {
    let mut text = format!(
        "    <wrap>{}</wrap>\n    <turn>{}</turn>\n    <quiet>{}</quiet>\n    \
         <switcherDelay>{}</switcherDelay>\n    <cornerDelay>{}</cornerDelay>\n",
        yes(style.round),
        if style.turn { TURN } else { 0 },
        yes(style.keep_focus),
        style.switch_delay,
        style.corner_delay
    );
    let mut add = |tag: &str, place: String, reaction: &Reaction| {
        text += &format!("    <{tag} {place}>{}</{tag}>\n", reaction.action(style.round));
    };
    let nothing = Reaction::default();
    for ((corner, _), reaction) in CORNERS.iter().zip(&style.corner_actions) {
        let reaction = if style.hot_corner { reaction } else { &nothing };
        add("corner", format!("place=\"{corner}\""), reaction);
    }
    for (index, reaction) in style.gestures.iter().enumerate() {
        let (fingers, way) = (FINGERS[index / WAYS.len()], WAYS[index % WAYS.len()].0);
        let reaction = if style.swipe { reaction } else { &nothing };
        add("gesture", format!("fingers=\"{fingers}\" direction=\"{way}\""), reaction);
    }
    for ((edge, _), reaction) in EDGES.iter().zip(&style.touch_edges) {
        add("edge", format!("side=\"{edge}\""), reaction);
    }
    text
}

pub fn switcher(style: &Style) -> String {
    format!("<windowSwitcher><osd style=\"{}\"/></windowSwitcher>", SWITCHERS[style.switcher].0)
}

pub fn buttons(style: &Style) -> String {
    let sides = read_sides(&style.title_buttons).unwrap_or_else(|| usual_sides(style.buttons_left));
    write_sides(&sides)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stand_where_the_person_puts_them() {
        let text = |sides: &Sides| write_sides(sides);
        let usual = usual_sides(false);
        assert_eq!(text(&usual), "icon:iconify,max,close");
        assert_eq!(text(&usual_sides(true)), "close,iconify,max:icon");
        // Over the title, and not further than the edge.
        let mut sides = usual.clone();
        for wanted in ["icon:max,iconify,close", "icon:max,close,iconify", "icon:max,close,iconify"] {
            sides = moved(sides, 2, true);
            assert_eq!(text(&sides), wanted);
        }
        for wanted in ["icon:max,iconify,close", "icon:iconify,max,close", "icon,iconify:max,close"] {
            sides = moved(sides, 2, false);
            assert_eq!(text(&sides), wanted);
        }
        assert_eq!(text(&moved(usual.clone(), 0, true)), ":icon,iconify,max,close");
        assert_eq!(moved(usual.clone(), 6, true), usual);
        // Nothing that is unknown, and nothing twice.
        assert_eq!(text(&read_sides("close,odd,close:close, max").unwrap()), "close:max");
        assert_eq!(read_sides("close"), None);
        assert_eq!(text(&read_sides(":").unwrap()), ":");
    }

    #[test]
    fn workspaces_have_the_names_of_the_person() {
        let mut style = Style { spaces: 3, ..Style::default() };
        assert_eq!(desktops(&style), "<desktops number=\"3\"/>");
        style.space_names = vec![String::new(), "R&D <1>".to_string()];
        assert_eq!(
            desktops(&style),
            "<desktops number=\"3\"><names><name>1</name><name>R&amp;D &lt;1&gt;</name><name>3</name></names></desktops>"
        );
        // A name for one that is gone changes nothing.
        style.spaces = 1;
        assert_eq!(desktops(&style), "<desktops number=\"1\"/>");
    }

    #[test]
    fn labwc_hears_what_the_mouse_does() {
        let usual = mouse(&Style::default());
        for part in [
            "<default/>",
            "<mousebind button=\"Left\" action=\"DoubleClick\"><action name=\"ToggleMaximize\"/></mousebind>",
            "<mousebind button=\"Middle\" action=\"Click\"></mousebind>",
            "<action name=\"ShowMenu\" menu=\"client-menu\" atCursor=\"yes\"/>",
            "<mousebind direction=\"Up\" action=\"Scroll\"><action name=\"Unfocus\"/><action name=\"Shade\"/>",
        ] {
            assert!(usual.contains(part), "{part} is not in {usual}");
        }
        assert!(!usual.contains("Frame"));
        assert!(
            usual.contains("<context name=\"Root\"><mousebind button=\"Left\" action=\"Press\"></mousebind>")
        );
        let place = |name: &str| MOVE_KEYS.iter().position(|(key, _)| *key == name).unwrap();
        let alt = mouse(&Style { move_key: place("alt"), ..Style::default() });
        assert!(alt.contains("<mousebind button=\"A-Right\" action=\"Drag\"><action name=\"Resize\"/>"));
        assert!(alt.contains("<mousebind button=\"W-Left\" action=\"Drag\"></mousebind>"));
        assert!(!mouse(&Style { move_key: place("none"), ..Style::default() }).contains("\"A-"));
    }

    #[test]
    fn labwc_hears_what_corners_and_fingers_do() {
        let corner =
            "<corner place=\"top-left\"><action name=\"Execute\" command=\"plumora overview\"/></corner>";
        let swipe = "<gesture fingers=\"3\" direction=\"left\"><action name=\"GoToDesktop\" to=\"right\" wrap=\"yes\"/>";
        let usual = ours(&Style::default());
        assert!(!usual.contains(corner) && usual.contains("<corner place=\"top-left\"></corner>"));
        assert!(
            usual.contains(swipe) && usual.contains("<gesture fingers=\"5\" direction=\"hold\"></gesture>")
        );
        let other = ours(&Style { hot_corner: true, swipe: false, turn: true, ..Style::default() });
        assert!(other.contains(corner) && !other.contains(swipe) && other.contains("<turn>500</turn>"));
        let keys = keys(&Style { switch_all: true, switch_here: true, round: false, ..Style::default() });
        assert!(keys.contains("name=\"NextWindow\" workspace=\"all\" output=\"focused\""));
        assert!(keys.contains("to=\"right\" wrap=\"no\""));
    }
}
