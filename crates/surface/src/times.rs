//! How long the window manager needs for the pictures of each screen, as it measures that itself.

use wayland_client::Proxy;

use crate::protocol::luminus_desktop_v1::{self as desktop, LuminusDesktopV1 as Desktop};

/// The first version that tells it.
pub(crate) const SINCE: u32 = desktop::REQ_GET_FRAMES_SINCE;

/// Of its last pictures. All times are in microseconds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenTimes {
    /// The name of the screen.
    pub screen: String,
    /// From one picture to the next.
    pub room: u32,
    pub mean: u32,
    pub longest: u32,
    /// How many took longer than the room.
    pub late: u32,
    /// What is in the way of sending the picture of a window to the screen directly, in the word of the window manager.
    /// Empty when the last one was sent so.
    pub why: String,
}

#[derive(Debug, Default)]
pub(crate) struct Times {
    coming: Vec<ScreenTimes>,
    known: Vec<ScreenTimes>,
}

impl Times {
    pub(crate) fn told(&mut self, times: ScreenTimes) {
        self.coming.push(times);
    }

    pub(crate) fn done(&mut self) {
        self.known = std::mem::take(&mut self.coming);
    }

    pub(crate) fn known(&self) -> &[ScreenTimes] {
        &self.known
    }
}

/// An older window manager is not asked, as it would end the program for that.
pub(crate) fn ask(desktop: &Desktop) {
    if desktop.version() >= SINCE {
        desktop.get_frames();
    }
}
