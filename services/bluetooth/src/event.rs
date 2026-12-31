//! What the keeper hears of.

use plumora_link::{BlueWhy, BluetoothAct, Question};
use zbus::Message;

pub enum Event {
    Heard(Message),
    /// The bus has ended.
    Ended,
    Does(BluetoothAct),
    /// The device that is about to be connected wants to know something, or not any more.
    Asks(Option<Question>),
    /// What has come of a job.
    Done(Result<(), BlueWhy>),
}
