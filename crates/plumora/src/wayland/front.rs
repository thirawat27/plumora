//! Lets a program take the front after a click on its sign or on its message. A program cannot do that by
//! itself: it needs a word from the compositor, which gives one to whoever was clicked.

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
        let word = manager.get_activation_token(handle, None);
        word.set_serial(self.front.pressed, seat);
        word.commit();
    }

    /// Tells a program about a click on its message, as soon as there is a word for it.
    pub(super) fn tell_program(&mut self, id: u32, key: String, handle: &QueueHandle<Self>) {
        let (Some(manager), Some(seat)) = (&self.front.manager, &self.seat) else {
            return self.shell.notices.act(id, &key, None);
        };
        let word = manager.get_activation_token(handle, Some((id, key)));
        word.set_serial(self.front.pressed, seat);
        let from = self.panes.iter().find(|pane| matches!(pane.spot.view, View::Popups | View::Quick));
        if let Some(pane) = from {
            word.set_surface(&pane.surface);
        }
        word.commit();
    }
}

/// With the message that was clicked and its button, or without one for a sign.
type Clicked = Option<(u32, String)>;

impl Dispatch<word::XdgActivationTokenV1, Clicked> for Desktop {
    fn event(
        desktop: &mut Self,
        word: &word::XdgActivationTokenV1,
        event: word::Event,
        clicked: &Clicked,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let word::Event::Done { token } = event {
            word.destroy();
            let Some((id, key)) = clicked else { return desktop.shell.take_front(&token) };
            desktop.shell.notices.act(*id, key, Some(token));
            desktop.refresh();
        }
    }
}

delegate_noop!(Desktop: ignore XdgActivationV1);
