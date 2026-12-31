//! The bus on which programs send their notices.

use std::sync::mpsc::Sender;

use plumora_bus::{BUS, Later, ask, program_of};
use zbus::message::Header;
use zbus::names::UniqueName;
use zbus::object_server::SignalEmitter;
use zbus::{Connection, connection};

use crate::board::Word;
use crate::events::Event;
use crate::read::{Hints, Told};

pub const NAME: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";

/// Marks in the text are not among them.
const ABLE: [&str; 5] = ["actions", "body", "icon-static", "inline-reply", "persistence"];

struct Desk {
    events: Sender<Event>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Desk {
    fn get_capabilities(&self) -> &[&str] {
        &ABLE
    }

    /// Its name, who has made it, its version, and that of what all agree on.
    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        ("Plumora", "Plumora", env!("CARGO_PKG_VERSION"), "1.3")
    }

    #[expect(clippy::too_many_arguments, reason = "all programs call it like this")]
    async fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: Hints<'_>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
    ) -> u32 {
        let owner = header.sender().map(|sender| sender.to_string()).unwrap_or_default();
        let told = Told {
            name: app_name,
            icon: app_icon,
            title: summary,
            text: body,
            buttons: &actions,
            hints: &hints,
            stays: expire_timeout,
        };
        let program = if told.is_nameless() { program_of(bus, &owner).await } else { None };
        let (came, number) = (Box::new(told.read(&owner, program)), Later::default());
        // It only fails when the desktop ends.
        let _ = self.events.send(Event::Came(came, replaces_id, number.clone()));
        number.wait().await
    }

    fn close_notification(&self, id: u32) {
        let _ = self.events.send(Event::Back(id));
    }

    #[zbus(signal)]
    async fn notification_closed(to: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(to: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn activation_token(to: &SignalEmitter<'_>, id: u32, activation_token: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_replied(to: &SignalEmitter<'_>, id: u32, text: &str) -> zbus::Result<()>;
}

/// Goes to the bus, and asks to be the one who shows the notices. Says whether we are, or only come next.
pub fn begin(address: Option<&str>, events: &Sender<Event>) -> zbus::Result<(Connection, bool)> {
    let builder = address.map_or_else(connection::Builder::session, connection::Builder::address);
    // Somebody has gone.
    let rules = [format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg2=''")];
    let event = |message: Option<_>| message.map_or(Event::Ended, Event::Heard);
    let builder = builder.serve_at(PLACE, Desk { events: events.clone() });
    let connection = plumora_bus::begin(builder, &rules, events, event)?;
    let answer = ask(&connection, "RequestName", &(NAME, 0_u32)).and_then(|answer| answer.body().deserialize::<u32>());
    match answer {
        Ok(answer) => Ok((connection, answer == 1)),
        Err(error) => {
            plumora_bus::end(connection);
            Err(error)
        }
    }
}

/// Tells it only to the program that has sent the notice: an answer is for nobody else.
pub fn say(connection: &Connection, owner: &str, word: &Word) -> zbus::Result<()> {
    let to = SignalEmitter::new(connection, PLACE)?.set_destination(UniqueName::try_from(owner)?.into());
    zbus::block_on(async {
        match word {
            Word::Token(number, token) => Desk::activation_token(&to, *number, token).await,
            Word::Chosen(number, button) => Desk::action_invoked(&to, *number, button).await,
            Word::Replied(number, text) => Desk::notification_replied(&to, *number, text).await,
            Word::Closed(number, why) => Desk::notification_closed(&to, *number, *why as u32).await,
        }
    })
}
