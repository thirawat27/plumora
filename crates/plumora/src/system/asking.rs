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

/// The numbers of those that wait, by what they are about.
static OPEN: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());

/// The short name of the button that was pressed. `default` is a click on the message itself.
pub fn ask(about: &str, notice: &Notice) -> Option<String> {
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
        open().push((about.to_string(), number));
        let end = signals.find_map(|signal| end_of(&signal, number, &shower));
        if let End::ShowerLeft = end.as_ref()? {
            std::thread::sleep(Duration::from_secs(1));
        }
        let mut open = open();
        // Somebody has taken it back in the meantime.
        let place = open.iter().position(|(_, known)| *known == number)?;
        open.swap_remove(place);
        if let Some(End::Answer(answer)) = end {
            return answer;
        }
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
    let taken: Vec<_> = open().extract_if(.., |(known, _)| known == about).collect();
    if taken.is_empty() {
        return;
    }
    let Ok(bus) = Connection::session() else { return };
    for (_, number) in taken {
        _ = bus.call_method(Some(NAME), PLACE, Some(NAME), "CloseNotification", &(number,));
    }
}

fn open() -> std::sync::MutexGuard<'static, Vec<(String, u32)>> {
    OPEN.lock().unwrap_or_else(|error| error.into_inner())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_has_no_marks() {
        assert_eq!(super::as_text("<b>R&D</b>\n10:00"), "&lt;b&gt;R&amp;D&lt;/b&gt;\n10:00");
    }
}
