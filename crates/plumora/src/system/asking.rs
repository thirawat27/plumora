//! A message that wants an answer. Whoever asks waits in a thread of its own until somebody clicks it or takes
//! it away.

use super::wires;
use crate::bus::Notice;
use std::collections::HashMap;
use std::sync::Mutex;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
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
        ("category", notice.category.into()),
        ("desktop-entry", notice.entry.into()),
    ]);
    hints.retain(|_, value| !matches!(value, Value::Str(text) if text.is_empty()));
    let time = if notice.stays { 0 } else { -1 };
    let text = as_text(notice.text);
    let words = (notice.program, notice.replaces, notice.icon, notice.title, &text, actions, hints, time);
    let answer = bus.call_method(Some(NAME), PLACE, Some(NAME), "Notify", &words).ok()?;
    let number: u32 = answer.body().deserialize().ok()?;
    let shower = answer.header().sender().map(|name| name.to_string());
    open().push((about.to_string(), number));
    let mut pressed = None;
    for signal in signals.flatten().filter(|signal| signal.message_type() == Type::Signal) {
        let head = signal.header();
        let member = head.member().map(|member| member.as_str());
        // The program that shows it has ended, and the message with it.
        if member == Some("NameOwnerChanged")
            && head.sender().is_some_and(|name| *name == *"org.freedesktop.DBus")
        {
            break;
        }
        // Everybody can send a signal. Only the program that shows the message knows what was clicked.
        if head.sender().map(|name| name.to_string()) != shower {
            continue;
        }
        match member {
            Some("ActionInvoked") => {
                let Ok((which, action)) = signal.body().deserialize::<(u32, String)>() else { continue };
                if which == number {
                    pressed = Some(action);
                    break;
                }
            }
            Some("NotificationClosed") => {
                let Ok((which, _)) = signal.body().deserialize::<(u32, u32)>() else { continue };
                if which == number {
                    break;
                }
            }
            _ => {}
        }
    }
    open().retain(|(_, known)| *known != number);
    pressed
}

/// The text of a message can have marks for bold letters and links. The name of a device or of an appointment has
/// none, whatever it looks like.
fn as_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Takes a question away that nobody can answer any more.
pub fn take_back(about: &str) {
    let numbers: Vec<u32> =
        open().iter().filter(|(known, _)| known == about).map(|(_, number)| *number).collect();
    if numbers.is_empty() {
        return;
    }
    let Ok(bus) = Connection::session() else { return };
    for number in numbers {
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
