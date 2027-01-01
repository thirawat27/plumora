//! How long the pictures of the desktop take, for whoever asks. Nobody measures anything otherwise.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// A picture that a program of the desktop has drawn, and how long each step of it took, in microseconds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub program: String,
    /// Such as the name of a layer.
    pub part: String,
    /// While the program drew other parts first.
    pub waited: u32,
    /// Deciding what is where.
    pub laid: u32,
    /// Everything else that the processor does for it.
    pub drawn: u32,
    /// Until the window manager wants the next one. Nothing for a part that does not hear of it.
    pub seen: u32,
}

/// What the window manager needs for the last pictures of a screen, in microseconds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenTimes {
    pub screen: String,
    /// From one picture to the next.
    pub room: u32,
    pub mean: u32,
    pub longest: u32,
    /// How many took longer than that.
    pub late: u32,
    /// What is in the way of sending the picture of a window to the screen directly. Empty when it was sent so.
    pub why: String,
}

impl Frame {
    /// What the program itself needs, in the order in which it happens.
    pub const fn work(&self) -> [(&'static str, u32); 3] {
        [("waited", self.waited), ("laid", self.laid), ("drawn", self.drawn)]
    }

    pub fn whole(&self) -> u32 {
        self.work().iter().fold(0, |all, (_, step)| all.saturating_add(*step))
    }

    pub fn micros(time: Duration) -> u32 {
        u32::try_from(time.as_micros()).unwrap_or(u32::MAX)
    }
}
