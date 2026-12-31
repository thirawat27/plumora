//! What lets a window of another program come to the front, because somebody has just clicked on something of ours.

use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_token_v1::{self, XdgActivationTokenV1};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

use crate::state::State;

/// Asks for one. The window manager answers at once, and [`State`] keeps it.
pub(crate) fn ask(
    passes: &XdgActivationV1,
    (seat, click): (&WlSeat, u32),
    handle: &QueueHandle<State>,
) -> XdgActivationTokenV1 {
    let asked = passes.get_activation_token(handle, ());
    asked.set_serial(click, seat);
    asked.commit();
    asked
}

impl Dispatch<XdgActivationTokenV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            state.pass = Some(token);
        }
    }
}

delegate_noop!(State: XdgActivationV1);
