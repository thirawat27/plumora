//! Answers what BlueZ asks while a new device is made known. It only hears about those of its own connection.

use std::future::poll_fn;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

use plumora_link::Question;
use zbus::{OwnedObjectPath, fdo};

use crate::event::Event;

pub const PLACE: &str = "/org/plumora/bluetooth";
/// The longest that Bluetooth lets a word be.
const LONGEST: usize = 16;

/// Where the answer of somebody waits for the one who has asked.
#[derive(Clone, Default)]
pub struct Answer(Arc<Mutex<Waiting>>);

#[derive(Default)]
struct Waiting {
    said: Option<Option<String>>,
    waker: Option<Waker>,
}

impl Answer {
    pub fn give(&self, answer: Option<String>) {
        let mut waiting = self.lock();
        waiting.said = Some(answer);
        if let Some(waker) = waiting.waker.take() {
            waker.wake();
        }
    }

    async fn wait(&self) -> Option<String> {
        poll_fn(|context| {
            let mut waiting = self.lock();
            if let Some(said) = waiting.said.take() {
                return Poll::Ready(said);
            }
            waiting.waker = Some(context.waker().clone());
            Poll::Pending
        })
        .await
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Agent {
    pub events: Sender<Event>,
    pub answer: Answer,
}

impl Agent {
    fn show(&self, question: Option<Question>) {
        let _ = self.events.send(Event::Asks(question));
    }

    async fn ask(&self, question: Question) -> fdo::Result<String> {
        // Whatever was said before was not for this one.
        self.answer.lock().said = None;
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
