//! A message that wants an answer. Whoever asks waits in a thread of its own until somebody clicks it or takes
//! it away.

use super::wires;
use crate::bus::Notice;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::{Message, Type};
use zbus::zvariant::Value;

const PLACE: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";

static OPEN: Mutex<Open> = Mutex::new(Open { list: Vec::new(), count: 0 });

/// Those that wait for an answer.
#[derive(Default)]
struct Open {
    /// Which one it is, what it is about, and the number of its message as soon as it has one.
    list: Vec<(u64, String, Option<u32>)>,
    count: u64,
}

impl Open {
    fn begin(&mut self, about: &str) -> u64 {
        self.count += 1;
        self.list.push((self.count, about.to_string(), None));
        self.count
    }

    /// Its message has this number now. Returns whether nobody has taken it back in the meantime.
    fn is_shown(&mut self, which: u64, number: Option<u32>) -> bool {
        let one = self.list.iter_mut().find(|(known, ..)| *known == which);
        one.map(|(.., known)| *known = number).is_some()
    }

    fn end(&mut self, which: u64) -> bool {
        let before = self.list.len();
        self.list.retain(|(known, ..)| *known != which);
        self.list.len() < before
    }

    /// The messages that nobody needs any more. One that has no number yet goes as soon as it gets one.
    fn take_back(&mut self, about: &str) -> Vec<u32> {
        self.list.extract_if(.., |(_, known, _)| known == about).filter_map(|(.., number)| number).collect()
    }
}

/// The short name of the button that was pressed. `default` is a click on the message itself.
pub fn ask(about: &str, notice: &Notice) -> Option<String> {
    let which = open().begin(about);
    let answer = wait(which, notice);
    // Nobody hears of an answer to what was taken back.
    if open().end(which) { answer } else { None }
}

fn wait(which: u64, notice: &Notice) -> Option<String> {
    let bus = Connection::session().ok()?;
    // Before the message, so that a quick answer is heard too.
    let signals = MessageIterator::from(&bus);
    wires::listen_to(&bus, &format!("type='signal',interface='{NAME}',path='{PLACE}'"));
    wires::listen_to(
        &bus,
        &format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{NAME}'"),
    );
    let actions: Vec<&str> = notice.actions.iter().flat_map(|(name, text)| [*name, *text]).collect();
    let mut hints = HashMap::from([
        ("urgency", Value::U8(notice.urgency)),
        ("suppress-sound", notice.is_silent.into()),
        ("category", notice.category.into()),
        ("desktop-entry", notice.entry.into()),
    ]);
    hints.retain(|_, value| !matches!(value, Value::Str(text) if text.is_empty()));
    let time = notice.time();
    let text = as_text(notice.text);
    let words = (notice.program, notice.replaces, notice.icon, notice.title, &text, actions, hints, time);
    let mut signals = signals.flatten().filter(|signal| signal.message_type() == Type::Signal);
    // The program that shows messages can start anew, such as for other colors, and forgets them all.
    for _ in 0..3 {
        let answer = bus.call_method(Some(NAME), PLACE, Some(NAME), "Notify", &words).ok()?;
        let number: u32 = answer.body().deserialize().ok()?;
        let shower = answer.header().sender().map(|name| name.to_string())?;
        if !open().is_shown(which, Some(number)) {
            close(&bus, number);
            return None;
        }
        let end = signals.find_map(|signal| end_of(&signal, number, &shower));
        match end? {
            End::Answer(answer) => return answer,
            End::ShowerLeft => _ = open().is_shown(which, None),
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    None
}

enum End {
    Answer(Option<String>),
    ShowerLeft,
}

/// Whether this signal ends the question, and how.
fn end_of(signal: &Message, number: u32, shower: &str) -> Option<End> {
    let (head, body) = (signal.header(), signal.body());
    let sender = head.sender()?.as_str();
    match head.member()?.as_str() {
        "NameOwnerChanged" if sender == "org.freedesktop.DBus" => {
            let (name, old, _) = body.deserialize::<(String, String, String)>().ok()?;
            (name == NAME && old == shower).then_some(End::ShowerLeft)
        }
        // Everybody can send a signal. Only the program that shows the message knows what was clicked.
        "ActionInvoked" if sender == shower => {
            let (which, action) = body.deserialize::<(u32, String)>().ok()?;
            (which == number).then_some(End::Answer(Some(action)))
        }
        "NotificationClosed" if sender == shower => {
            let (which, _) = body.deserialize::<(u32, u32)>().ok()?;
            (which == number).then_some(End::Answer(None))
        }
        _ => None,
    }
}

/// The text of a message can have marks for bold letters and links. The name of a device or of an appointment has
/// none, whatever it looks like.
fn as_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Takes a question away that nobody can answer any more.
pub fn take_back(about: &str) {
    let taken = open().take_back(about);
    if taken.is_empty() {
        return;
    }
    let Ok(bus) = Connection::session() else { return };
    taken.into_iter().for_each(|number| close(&bus, number));
}

fn close(bus: &Connection, number: u32) {
    _ = bus.call_method(Some(NAME), PLACE, Some(NAME), "CloseNotification", &(number,));
}

fn open() -> std::sync::MutexGuard<'static, Open> {
    OPEN.lock().unwrap_or_else(|error| error.into_inner())
}

#[cfg(test)]
mod tests {
    use super::{End, NAME, Open, PLACE, end_of};
    use zbus::message::Message;

    #[test]
    fn a_question_can_be_taken_back_before_it_is_shown() {
        let mut open = Open::default();
        let (one, two) = (open.begin("stick"), open.begin("disk"));
        assert!(open.take_back("stick").is_empty() && !open.is_shown(one, Some(7)) && !open.end(one));
        assert!(open.is_shown(two, Some(8)));
        assert_eq!(open.take_back("disk"), [8]);
        assert!(!open.end(two));
        // One that was answered is nobody's any more.
        let three = open.begin("stick");
        assert!(open.is_shown(three, Some(9)) && open.end(three) && open.take_back("stick").is_empty());
    }

    #[test]
    fn only_who_shows_a_message_says_what_was_clicked() {
        let click = |from: &str, number: u32| {
            let signal = Message::signal(PLACE, NAME, "ActionInvoked").unwrap().sender(from).unwrap();
            end_of(&signal.build(&(number, "eject")).unwrap(), 7, ":1.5")
        };
        assert!(click(":1.9", 7).is_none() && click(":1.5", 8).is_none());
        assert!(matches!(click(":1.5", 7), Some(End::Answer(Some(key))) if key == "eject"));
    }

    #[test]
    fn a_name_has_no_marks() {
        assert_eq!(super::as_text("<b>R&D</b>\n10:00"), "&lt;b&gt;R&amp;D&lt;/b&gt;\n10:00");
    }
}
