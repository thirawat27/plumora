//! An ordinary window of a program of the desktop. Its title and its buttons come from the window manager.

use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::{Mode, ZxdgToplevelDecorationV1};
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_toplevel::XdgToplevel;

use crate::globals::Globals;
use crate::layer::{LayerId, Layers};
use crate::target::Role;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnWindow {
    /// The name of its .desktop file without the end, by which others find its icon.
    pub program: &'static str,
    pub title: String,
    /// In points, as long as the window manager does not want another size.
    pub size: (u32, u32),
    pub least: (u32, u32),
}

/// Nothing if the window manager knows no windows.
pub(crate) fn open<S>(
    layers: &mut Layers,
    connection: &Connection,
    handle: &QueueHandle<S>,
    globals: &Globals,
    window: &OwnWindow,
) -> Option<LayerId>
where
    S: Dispatch<WlSurface, ()>
        + Dispatch<XdgSurface, LayerId>
        + Dispatch<XdgToplevel, LayerId>
        + Dispatch<ZxdgToplevelDecorationV1, ()>
        + Dispatch<WpViewport, ()>
        + Dispatch<WpFractionalScaleV1, LayerId>
        + Dispatch<ExtBackgroundEffectSurfaceV1, ()>
        + 'static,
{
    let shell = globals.shell.as_ref()?;
    let id = layers.next();
    let surface = globals.compositor.create_surface(handle, ());
    let of = shell.get_xdg_surface(&surface, handle, id);
    let own = of.get_toplevel(handle, id);
    own.set_app_id(window.program.to_string());
    own.set_title(window.title.clone());
    own.set_min_size(window.least.0.cast_signed(), window.least.1.cast_signed());
    let frame = globals.frames.as_ref().map(|frames| frames.get_toplevel_decoration(&own, handle, ()));
    frame.iter().for_each(|frame| frame.set_mode(Mode::ServerSide));
    layers.add(id, connection, handle, globals, surface, Role::Window { of, own, frame, size: window.size });
    Some(id)
}

pub(crate) fn set_title(layers: &Layers, id: LayerId, title: &str) {
    if let Some(target) = layers.target(id)
        && let Role::Window { own, .. } = &target.0.role
    {
        own.set_title(title.to_string());
    }
}
