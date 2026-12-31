//! Locking the screens. From then on the window manager shows nothing but what this program draws, also when it ends
//! without a word.

use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_manager_v1::ExtSessionLockManagerV1;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_surface_v1::{self, ExtSessionLockSurfaceV1};
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_v1::{self, ExtSessionLockV1};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

use crate::error::Error;
use crate::globals::Globals;
use crate::layer::{LayerId, Layers};
use crate::state::{Event, Stand, State};
use crate::target::Role;

pub(crate) fn begin<S>(list: &GlobalList, handle: &QueueHandle<S>) -> Result<ExtSessionLockV1, Error>
where
    S: Dispatch<ExtSessionLockManagerV1, ()> + Dispatch<ExtSessionLockV1, ()> + 'static,
{
    let manager: ExtSessionLockManagerV1 =
        list.bind(handle, 1..=1, ()).map_err(|error| Error::Unable(format!("locking the screens: {error}")))?;
    let lock = manager.lock(handle, ());
    manager.destroy();
    Ok(lock)
}

/// What is seen on this screen while it is locked.
pub(crate) fn open<S>(
    layers: &mut Layers,
    connection: &Connection,
    handle: &QueueHandle<S>,
    globals: &Globals,
    lock: &ExtSessionLockV1,
    output: &WlOutput,
) -> LayerId
where
    S: Dispatch<WlSurface, ()>
        + Dispatch<ExtSessionLockSurfaceV1, LayerId>
        + Dispatch<WpViewport, ()>
        + Dispatch<WpFractionalScaleV1, LayerId>
        + Dispatch<ExtBackgroundEffectSurfaceV1, ()>
        + 'static,
{
    let id = layers.next();
    let surface = globals.compositor.create_surface(handle, ());
    let role = lock.get_lock_surface(&surface, output, handle, id);
    layers.add(id, connection, handle, globals, surface, Role::Lock(role));
    id
}

impl Dispatch<ExtSessionLockV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => {
                state.lock = Stand::Locked;
                state.events.push(Event::Locked);
            }
            ext_session_lock_v1::Event::Finished => {
                state.lock = Stand::Refused;
                state.events.push(Event::Refused);
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtSessionLockSurfaceV1, LayerId> for State {
    fn event(
        state: &mut Self,
        role: &ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_session_lock_surface_v1::Event::Configure { serial, width, height } = event {
            role.ack_configure(serial);
            if state.layers.set_size(*id, (width, height)) {
                state.events.push(Event::Resized(*id));
            }
        }
    }
}

delegate_noop!(State: ExtSessionLockManagerV1);
