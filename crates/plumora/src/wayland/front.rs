//! Lets a program take the front after a click on its sign. A program cannot do that by itself: it needs a
//! word from the compositor, which gives one to whoever was clicked.

use super::*;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_token_v1 as word;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

#[derive(Default)]
pub(super) struct Front {
    pub(super) manager: Option<XdgActivationV1>,
    /// The number of the last key or button that was pressed.
    pub(super) pressed: u32,
}

impl Desktop {
    /// Asks for the word if the shell wants to give one to a program.
    pub(super) fn ask_for_front(&mut self, handle: &QueueHandle<Self>) {
        if !self.shell.wants_front() {
            return;
        }
        let (Some(manager), Some(seat)) = (&self.front.manager, &self.seat) else {
            return self.shell.take_front("");
        };
        let word = manager.get_activation_token(handle, ());
        word.set_serial(self.front.pressed, seat);
        word.commit();
    }
}

impl Dispatch<word::XdgActivationTokenV1, ()> for Desktop {
    fn event(
        desktop: &mut Self,
        word: &word::XdgActivationTokenV1,
        event: word::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let word::Event::Done { token } = event {
            word.destroy();
            desktop.shell.take_front(&token);
        }
    }
}

delegate_noop!(Desktop: ignore XdgActivationV1);
