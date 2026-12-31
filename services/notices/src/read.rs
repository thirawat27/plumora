//! What a program sends, which can be anything.

use std::collections::HashMap;
use std::time::Duration;

use plumora_base::{clean_to, plain};
use plumora_link::{Button, Drawn, Notice, Reply, Sender, Weight};
use zbus::Variant;

use crate::pixels;

/// The one of KDE for an answer at once, which others have too.
const REPLY: &str = "inline-reply";
const NAME: usize = 80;
const TITLE: usize = 200;
const LINES: usize = 12;
const LINE: usize = 600;
const BUTTON: usize = 60;
/// More buttons are not shown.
const MOST: usize = 4;
/// No program may ask for more.
const LONGEST: Duration = Duration::from_secs(120);

pub type Hints<'a> = HashMap<String, Variant<'a>>;

/// How long one is on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stays {
    Usual,
    /// At least so long, and then its program wants to hear that it has gone.
    For(Duration),
    UntilClosed,
}

/// A notice that has just come.
#[derive(Clone, Debug, PartialEq)]
pub struct Came {
    /// Without its number.
    pub notice: Notice,
    /// The connection of its program, if one waits for what becomes of it.
    pub owner: Option<String>,
    pub stays: Stays,
    /// It is not kept when it leaves the screen.
    pub is_transient: bool,
    /// It stays when somebody has chosen something.
    pub is_resident: bool,
}

/// The words of a program, in the order in which they come.
pub struct Told<'a> {
    pub name: &'a str,
    pub icon: &'a str,
    pub title: &'a str,
    pub text: &'a str,
    pub buttons: &'a [String],
    pub hints: &'a Hints<'a>,
    /// In milliseconds. 0 is until somebody closes it, and less leaves it to us.
    pub stays: i32,
}

impl Told<'_> {
    /// `program` is what the kernel calls it, for one that does not say who it is.
    pub fn read(&self, owner: &str, program: Option<String>) -> Came {
        let from = self.sender(program);
        let title = plain(self.title, 1, TITLE);
        let (buttons, reply) = self.buttons();
        let picture = ["image-data", "image_data", "icon_data"].iter().find_map(|name| self.hints.get(*name));
        let pixels = picture.and_then(pixels::read).map(|pixels| Drawn { pixels: Some(pixels), ..Drawn::default() });
        let named =
            || named(["image-path", "image_path"].iter().map(|name| self.word(name)).find(|it| !it.is_empty())?);
        let weight = match self.number("urgency") {
            Some(0) => Weight::Light,
            Some(2) => Weight::Urgent,
            _ => Weight::Usual,
        };
        let notice = Notice {
            // Something has to be there.
            title: if title.is_empty() { from.name.clone() } else { title },
            from,
            text: plain(self.text, LINES, LINE),
            icon: named_or_none(self.icon),
            picture: pixels.or_else(named),
            weight,
            done: self.number("value").map(|done| done.clamp(0, 100) as u8),
            buttons,
            opens: self.pairs().any(|(name, _)| name == Button::WHOLE),
            reply,
            ..Notice::default()
        };
        let stays = match (weight, u64::try_from(self.stays)) {
            (Weight::Urgent, _) | (_, Ok(0)) => Stays::UntilClosed,
            (_, Ok(millis)) => Stays::For(Duration::from_millis(millis).min(LONGEST)),
            (_, Err(_)) => Stays::Usual,
        };
        let (is_transient, is_resident) = (self.is("transient"), self.is("resident"));
        Came { notice, owner: Some(owner.to_string()), stays, is_transient, is_resident }
    }

    /// Whether it does not say from which program it comes.
    pub fn is_nameless(&self) -> bool {
        self.sender(None).program.is_empty()
    }

    fn sender(&self, program: Option<String>) -> Sender {
        let entry = clean_to(self.word("desktop-entry"), TITLE);
        let entry = entry.strip_suffix(".desktop").unwrap_or(&entry);
        let entry = entry.rsplit('/').next().unwrap_or_default().to_string();
        let own = |said: &str| Some(clean_to(said, NAME)).filter(|said| !said.is_empty());
        let name = own(self.name).or(program).or_else(|| own(&entry)).unwrap_or_default();
        Sender { program: if entry.is_empty() { name.clone() } else { entry }, name }
    }

    /// The name of each button with its text.
    fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        let pairs = self.buttons.as_chunks::<2>().0.iter().take(4 * MOST);
        pairs.map(|[name, text]| (name.as_str(), text.as_str())).filter(|(name, _)| name.len() <= 1000)
    }

    fn buttons(&self) -> (Vec<Button>, Option<Reply>) {
        let (mut buttons, mut reply) = (Vec::new(), None);
        for (name, text) in self.pairs().filter(|(name, _)| *name != Button::WHOLE) {
            let text = plain(text, 1, BUTTON);
            if name == REPLY {
                let hint = |name| plain(self.word(name), 1, TITLE);
                let send = hint("x-kde-reply-submit-button-text").chars().take(BUTTON).collect();
                reply = Some(Reply { button: text, hint: hint("x-kde-reply-placeholder-text"), send });
            } else if !text.is_empty() && buttons.len() < MOST {
                buttons.push(Button { name: name.into(), text });
            }
        }
        (buttons, reply)
    }

    fn word(&self, name: &str) -> &str {
        match self.hints.get(name) {
            Some(Variant::Str(word)) => word.as_str(),
            _ => "",
        }
    }

    /// Programs do not agree on the kind of their numbers.
    fn number(&self, name: &str) -> Option<i64> {
        match self.hints.get(name)? {
            Variant::U8(is) => Some((*is).into()),
            Variant::I16(is) => Some((*is).into()),
            Variant::U16(is) => Some((*is).into()),
            Variant::I32(is) => Some((*is).into()),
            Variant::U32(is) => Some((*is).into()),
            Variant::I64(is) => Some(*is),
            Variant::U64(is) => i64::try_from(*is).ok(),
            _ => None,
        }
    }

    fn is(&self, name: &str) -> bool {
        matches!(self.hints.get(name), Some(Variant::Bool(true))) || self.number(name).is_some_and(|is| is != 0)
    }
}

fn named_or_none(name: &str) -> Drawn {
    named(name).unwrap_or_default()
}

/// The name of an icon, or the place of a file on this computer.
fn named(name: &str) -> Option<Drawn> {
    let name = match name.strip_prefix("file://") {
        // The name of the computer can stand in front of the place.
        Some(place) => written(&place[place.find('/')?..])?,
        None => name.to_string(),
    };
    let is_possible =
        !name.is_empty() && name.len() <= 1000 && !name.contains("://") && !name.contains(char::is_control);
    is_possible.then(|| Drawn { name, ..Drawn::default() })
}

/// `%20` is a space.
fn written(place: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(place.len());
    let mut rest = place.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(if byte == b'%' {
            let mut half = || char::from(rest.next()?).to_digit(16);
            (half()? << 4 | half()?) as u8
        } else {
            byte
        });
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use plumora_link::{Button, Drawn, Reply, Sender, Weight};
    use zbus::Variant;

    use super::{Came, Hints, Stays, Told, named};

    fn read(title: &str, text: &str, buttons: &[&str], hints: Vec<(&str, Variant<'static>)>, stays: i32) -> Came {
        let hints: Hints<'_> = hints.into_iter().map(|(name, value)| (name.to_string(), value)).collect();
        let buttons: Vec<String> = buttons.iter().map(ToString::to_string).collect();
        Told { name: "Mail", icon: "mail-unread", title, text, buttons: &buttons, hints: &hints, stays }
            .read(":1.5", None)
    }

    #[test]
    fn everything_that_a_program_says_is_read() {
        let hints = vec![
            ("desktop-entry", Variant::new("org.a.Mail.desktop")),
            ("urgency", Variant::new(1_u8)),
            ("image-path", Variant::new("file:///home/me/a%20face.png")),
            ("value", Variant::new(140)),
            ("transient", Variant::new(true)),
            ("resident", Variant::new(1)),
            ("x-kde-reply-placeholder-text", Variant::new("Write to Ann")),
        ];
        let buttons = ["default", "", "inline-reply", "Answer", "read", "Mark as _read", "none", ""];
        let came = read("<b>Ann</b>", "Come at 5?<br>See &amp; hear", &buttons, hints, 2500);
        let notice = came.notice;
        assert_eq!(notice.from, Sender { program: "org.a.Mail".into(), name: "Mail".into() });
        assert_eq!((notice.title.as_str(), notice.text.as_str()), ("Ann", "Come at 5?\nSee & hear"));
        assert_eq!(
            (notice.icon.name.as_str(), notice.picture.unwrap().name.as_str()),
            ("mail-unread", "/home/me/a face.png")
        );
        assert_eq!((notice.done, notice.weight, notice.opens), (Some(100), Weight::Usual, true));
        assert_eq!(notice.buttons, [Button { name: "read".into(), text: "Mark as _read".into() }]);
        assert_eq!(
            notice.reply,
            Some(Reply { button: "Answer".into(), hint: "Write to Ann".into(), send: String::new() })
        );
        assert!(came.is_transient && came.is_resident && came.stays == Stays::For(Duration::from_millis(2500)));
    }

    #[test]
    fn nonsense_is_cut_and_never_fails() {
        let long = "ก<".repeat(100_000);
        let many: Vec<String> = (0..999).map(|number| format!("button {number}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let wrong = vec![
            ("urgency", Variant::new("very")),
            ("desktop-entry", Variant::new(5)),
            ("image-data", Variant::new((1, 2, 3))),
            ("image-path", Variant::new("https://example.org/a.png")),
            ("value", Variant::new(i64::MIN)),
            ("transient", Variant::new("yes")),
        ];
        let notice = read(&long, &long, &many, wrong, i32::MIN).notice;
        assert!(notice.title.chars().count() <= 200 && notice.text.chars().count() <= 12 * 601);
        assert_eq!((notice.buttons.len(), notice.picture, notice.done), (4, None, Some(0)));
        assert_eq!((notice.weight, notice.from.program.as_str()), (Weight::Usual, "Mail"));
        assert_eq!(read("", "", &["alone"], Vec::new(), 0).notice.title, "Mail");
    }

    #[test]
    fn what_is_urgent_or_has_no_end_stays() {
        let stays = |weight: u8, stays| read("a", "", &[], vec![("urgency", Variant::new(weight))], stays).stays;
        assert_eq!([stays(2, 1000), stays(1, 0), stays(1, -1)], [Stays::UntilClosed, Stays::UntilClosed, Stays::Usual]);
        assert_eq!(stays(0, i32::MAX), Stays::For(Duration::from_secs(120)));
    }

    #[test]
    fn a_picture_is_on_this_computer() {
        let name = |text| named(text).map(|Drawn { name, .. }| name);
        assert_eq!(name("file://host/a/b%C3%A9.png").as_deref(), Some("/a/bé.png"));
        assert_eq!(name("dialog-warning").as_deref(), Some("dialog-warning"));
        for wrong in ["", "http://a/b.png", "file://", "file:///a%2", "file:///%ff", "a\nb"] {
            assert_eq!(name(wrong), None, "{wrong}");
        }
    }
}
