//! Help for those who cannot use a keyboard or a mouse as usual. Our labwc does it, because only it sees
//! every key and every click; here is what it says about it, the question for sticky keys, and the small
//! panel that chooses what a pointer that rests does next.

use super::*;
use crate::system::Hands;
use std::os::unix::net::UnixDatagram;
use undora_shared::page::{Page, Shown};

/// What the next click can be: the word for labwc, the drawing and the name.
const CLICKS: [(&str, Icon, Word); 4] = [
    ("left", icons::POINTING_HAND, Word::ClickOnce),
    ("double", icons::CHECKS, Word::ClickTwice),
    ("right", icons::MENU, Word::ClickRight),
    ("drag", icons::DRAG, Word::ClickDrag),
];

const TILE: f32 = 84.0;
const GAP: f32 = 6.0;
/// The file with the corner in which the panel stands.
const CORNER: &str = "clicks-corner";

#[derive(Default)]
pub struct Access {
    /// Whether a pointer that rests clicks.
    pub hover: bool,
    /// What it does next, a place in `CLICKS`.
    next: usize,
    /// Beginning where the language ends at the bottom, and then against the clock.
    corner: usize,
    /// Whether the panel belongs into another corner now.
    pub moved: bool,
}

/// Tells our labwc something. Another compositor does not listen, and nobody ever waits for it.
fn tell_labwc(words: &str) -> std::io::Result<()> {
    let variable = |name: &str| std::env::var_os(name).ok_or(std::io::ErrorKind::NotFound);
    let screen = PathBuf::from(variable("WAYLAND_DISPLAY")?);
    let screen = screen.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let place = Path::new(&variable("XDG_RUNTIME_DIR")?).join(format!("plumora-labwc-{screen}"));
    let socket = UnixDatagram::unbound()?;
    socket.set_nonblocking(true)?;
    socket.send_to(words.as_bytes(), place).map(|_| ())
}

/// Lets the window or the screen flash, if the person wants that in place of a sound. Whether it was done.
pub fn flash() -> bool {
    Hands::read().flash > 0 && tell_labwc("flash").is_ok()
}

impl Shell {
    /// What labwc says.
    pub fn hear_access(&mut self, what: &str, value: &str) {
        match (what, value) {
            // Shift was pressed five times.
            ("sticky", "on") => self.ask_sticky(),
            ("sticky", "off") => {
                self.change_setting("input-sticky", "no");
                self.show_on_or_off(icons::KEYBOARD, self.say(Word::StickyKeys).to_string(), false);
            }
            ("magnifier", "on" | "off") => self.keep_magnifier(value == "on"),
            ("caps", "on" | "off") => {
                self.show_on_or_off(icons::CAPS_LOCK, "Caps Lock".to_string(), value == "on");
            }
            ("num", "on" | "off") => self.show_on_or_off(icons::HASH, "Num Lock".to_string(), value == "on"),
            ("click", "left") => self.access.next = 0,
            _ => {}
        }
    }

    fn ask_sticky(&mut self) {
        const LANE: &str = "sticky";
        // Shift again, while the question is still there. Nobody would see it behind the lock.
        if self.is_locked || self.worker.is_busy(LANE) {
            return;
        }
        let say = |word: Word| self.say(word).to_string();
        let page = Page {
            title: say(Word::Accessibility),
            icon: "accessibility".to_string(),
            head: say(Word::StickyQuestion),
            text: say(Word::StickyNote),
            yes: say(Word::TurnOn),
            no: say(Word::NotNow),
            more: vec![("never".to_string(), say(Word::NeverAsk))],
            enter: true,
            ..Page::default()
        };
        self.worker.ask(LANE, move || page.show(), Self::take_sticky);
    }

    fn take_sticky(&mut self, shown: Shown) {
        let Shown::Answered(answer) = shown else { return };
        match answer.button.as_str() {
            "yes" => {
                self.change_setting("input-sticky", "yes");
                self.show_on_or_off(icons::KEYBOARD, self.say(Word::StickyKeys).to_string(), true);
            }
            "never" => self.change_setting("input-sticky-ask", "no"),
            _ => {}
        }
    }

    /// A key has turned the magnifier. labwc does it already, so that it only has to be kept.
    fn keep_magnifier(&mut self, on: bool) {
        // What waits for the hand to rest would bring back what was before.
        self.settings.hands.magnifier = on;
        self.settle(true);
        Hands { magnifier: on, ..Hands::read() }.write();
        if self.open == Some(View::Settings) {
            self.read_settings();
        }
    }

    /// The settings of the hands are other ones now.
    pub(super) fn follow_hands(&mut self, hands: &Hands) {
        if self.access.hover == hands.hover {
            return;
        }
        let corner = kept(CORNER).and_then(|text| text.trim().parse().ok()).filter(|corner| *corner < 4);
        self.access = Access { hover: hands.hover, corner: corner.unwrap_or(0), ..Access::default() };
    }

    /// Whether the panel for the clicks stands at the right, and whether at the top.
    pub fn clicks_side(&self) -> (bool, bool) {
        let at_end = matches!(self.access.corner, 0 | 1);
        (at_end != self.language.starts_right(), matches!(self.access.corner, 1 | 2))
    }

    pub(super) fn clicks_size() -> (f32, f32) {
        let count = CLICKS.len() as f32 + 1.0;
        (count * TILE + (count - 1.0) * GAP + 16.0, 72.0)
    }

    pub(super) fn show_clicks(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let place = |index: usize| {
            let width = (area.width() + GAP) / (CLICKS.len() + 1) as f32;
            let left = area.min.x + width * index as f32;
            self.turn(area, rect(left, area.min.y, width - GAP, area.height()))
        };
        let mut chosen = None;
        for (index, (_, icon, name)) in CLICKS.into_iter().enumerate() {
            let place = place(index);
            let (r, color) = tile(ui, ("click", index), place, self.access.next == index);
            sign(ui, place, icon, self.say(name), color);
            chosen = if r.clicked { Some(index) } else { chosen };
        }
        let away = place(CLICKS.len());
        let r = spot(ui, "corner", away, false);
        let color = ui.surface.secondary();
        sign(ui, away, icons::MOVE, self.say(Word::OtherCorner), color);
        if let Some(index) = chosen {
            self.access.next = index;
            if let Err(error) = tell_labwc(&format!("click {}", CLICKS[index].0)) {
                eprintln!("the next click stays as it is: {error}");
            }
        }
        if r.clicked {
            (self.access.corner, self.access.moved) = ((self.access.corner + 1) % 4, true);
            keep(CORNER, &format!("{}\n", self.access.corner));
        }
    }
}

/// A drawing with its name below.
fn sign(ui: &mut Ui, place: Rect, icon: Icon, name: &str, color: Color) {
    ui.painter().icon(place.center() - vec2(0.0, 9.0), 20.0, icon, color);
    let text = rect(place.min.x + 4.0, place.max.y - 25.0, place.width() - 8.0, 18.0);
    label(ui, text, name, TextStyle::new(12.0).max_lines(1), color, 0.5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_goes_through_every_corner() {
        let mut shell = Shell::default();
        let mut seen = Vec::new();
        for corner in 0..4 {
            shell.access.corner = corner;
            seen.push(shell.clicks_side());
        }
        assert_eq!(seen, [(true, false), (true, true), (false, true), (false, false)]);
    }

    #[test]
    fn words_that_nobody_knows_change_nothing() {
        let mut shell = Shell::default();
        shell.access.next = 2;
        for (what, value) in [("sticky", "now"), ("caps", "maybe"), ("", ""), ("click", "right"), ("x", "on")]
        {
            shell.hear_access(what, value);
        }
        assert!(shell.level.is_none() && shell.access.next == 2);
        shell.hear_access("click", "left");
        shell.hear_access("caps", "on");
        assert!(shell.level.is_some() && shell.access.next == 0);
    }

    #[test]
    fn the_panel_is_there_while_a_resting_pointer_clicks() {
        let mut shell = Shell::default();
        shell.follow_hands(&Hands { hover: true, ..Hands::default() });
        assert!(shell.access.hover);
        shell.access.next = 3;
        // Another setting has changed.
        shell.follow_hands(&Hands { hover: true, sticky: true, ..Hands::default() });
        assert_eq!(shell.access.next, 3);
        shell.follow_hands(&Hands::default());
        assert!(!shell.access.hover && shell.access.next == 0);
    }

    #[test]
    fn the_kinds_of_a_click_have_names() {
        told::tests::go_through(&mut told::tests::desktop(), View::Clicks);
    }
}
