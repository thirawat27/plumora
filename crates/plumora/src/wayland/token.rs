//! Lets a program come to the front because the person has clicked on its message: the compositor gives a word
//! for that, which the program gets with the click.

use super::*;
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{self as token, XdgActivationTokenV1},
    xdg_activation_v1::XdgActivationV1,
};

pub(super) type Activation = XdgActivationV1;

impl Desktop {
    /// Tells a program about a click on its message, as soon as there is a word for it.
    pub(super) fn ask_token(&mut self, id: u32, key: String, handle: &QueueHandle<Self>) {
        let (Some(activation), Some(seat)) = (&self.activation, &self.seat) else {
            return self.shell.notices.act(id, &key, None);
        };
        let token = activation.get_activation_token(handle, (id, key));
        token.set_serial(self.serial, seat);
        let from = self.panes.iter().find(|pane| matches!(pane.spot.view, View::Popups | View::Quick));
        if let Some(pane) = from {
            token.set_surface(&pane.surface);
        }
        token.commit();
    }
}

impl Dispatch<XdgActivationTokenV1, (u32, String)> for Desktop {
    fn event(
        desktop: &mut Self,
        token: &XdgActivationTokenV1,
        event: token::Event,
        (id, key): &(u32, String),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let token::Event::Done { token: word } = event {
            desktop.shell.notices.act(*id, key, Some(word));
            token.destroy();
            desktop.refresh();
        }
    }
}

delegate_noop!(Desktop: ignore XdgActivationV1);
