//! Answers what BlueZ asks while a new device is made known. It only hears about those of its own connection.

use std::sync::mpsc::Sender;

use plumora_bus::Later;
use plumora_link::Question;
use zbus::{OwnedObjectPath, fdo};

use crate::event::Event;

pub const PLACE: &str = "/org/plumora/bluetooth";
/// The longest that Bluetooth lets a word be.
const LONGEST: usize = 16;

pub struct Agent {
    pub events: Sender<Event>,
    pub answer: Later<Option<String>>,
}

impl Agent {
    fn show(&self, question: Option<Question>) {
        let _ = self.events.send(Event::Asks(question));
    }

    async fn ask(&self, question: Question) -> fdo::Result<String> {
        // Whatever was said before was not for this one.
        self.answer.forget();
        self.show(Some(question));
        let said = self.answer.wait().await;
        self.show(None);
        said.ok_or_else(|| fdo::Error::AuthFailed("somebody has said no".into()))
    }
}

#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    #[zbus(name = "RequestPinCode")]
    async fn word(&self, _device: OwnedObjectPath) -> fdo::Result<String> {
        let word = self.ask(Question::Tell).await?;
        let fits = (1..=LONGEST).contains(&word.len());
        if fits { Ok(word) } else { Err(fdo::Error::InvalidArgs("1 to 16 letters".into())) }
    }

    #[zbus(name = "RequestPasskey")]
    async fn number(&self, _device: OwnedObjectPath) -> fdo::Result<u32> {
        let number = self.ask(Question::Tell).await?.trim().parse().ok().filter(|number| *number < 1_000_000);
        number.ok_or_else(|| fdo::Error::InvalidArgs("a number of 6 digits".into()))
    }

    #[zbus(name = "DisplayPinCode")]
    fn show_word(&self, _device: OwnedObjectPath, word: &str) {
        self.show(Some(Question::Type(plumora_base::clean(word))));
    }

    /// Again for each digit that somebody types there.
    #[zbus(name = "DisplayPasskey")]
    fn show_number(&self, _device: OwnedObjectPath, number: u32, _typed: u16) {
        self.show(Some(Question::Type(format!("{number:06}"))));
    }

    #[zbus(name = "RequestConfirmation")]
    async fn is_same(&self, _device: OwnedObjectPath, number: u32) -> fdo::Result<()> {
        self.ask(Question::Same(format!("{number:06}"))).await.map(drop)
    }

    /// Somebody has just asked for this device, so that nothing more has to be said.
    #[zbus(name = "RequestAuthorization")]
    fn is_wanted(&self, _device: OwnedObjectPath) {}

    #[zbus(name = "AuthorizeService")]
    fn is_service_wanted(&self, _device: OwnedObjectPath, _service: &str) {}

    /// BlueZ does not wait any longer.
    fn cancel(&self) {
        self.answer.give(None);
        self.show(None);
    }

    fn release(&self) {}
}
