//! An ordinary window of a program of the desktop. The program draws its title, its buttons and its shadow.

use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::{Mode, ZxdgToplevelDecorationV1};
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_toplevel::{ResizeEdge, State, XdgToplevel};

use crate::globals::Globals;
use crate::layer::{Edges, LayerId, Layers};
use crate::target::Role;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnWindow {
    /// The name of its .desktop file without the end, by which others find its icon.
    pub program: &'static str,
    pub title: String,
    /// In points and without its shadow, as long as the window manager does not want another size.
    pub size: (u32, u32),
    pub least: (u32, u32),
}

/// What somebody does with a window at its title and its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// From now on it goes with the pointer, whose button is down.
    Move,
    /// The same for these edges.
    Pull(Edges),
    Hide,
    /// As large as the screen, or as before.
    Fill,
    /// Its menu opens there, counted from its corner without the shadow.
    Menu(i32, i32),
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
    frame.iter().for_each(|frame| frame.set_mode(Mode::ClientSide));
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

/// What the window manager wants. Without a size it leaves it to the window.
pub(crate) fn configured(layers: &mut Layers, id: LayerId, (width, height): (i32, i32), states: &[u8]) {
    let is = |wanted: State| states.as_chunks::<4>().0.iter().any(|state| u32::from_ne_bytes(*state) == wanted as u32);
    let fills = is(State::Maximized) || is(State::Fullscreen);
    layers.set_window_size(id, (width.max(0).unsigned_abs(), height.max(0).unsigned_abs()), fills);
}

/// `click` is the number of the last one.
pub(crate) fn act(layers: &Layers, id: LayerId, deed: Deed, click: Option<(&WlSeat, u32)>) {
    let Some(target) = layers.target(id) else { return };
    let Role::Window { own, .. } = &target.0.role else { return };
    match (deed, click) {
        (Deed::Move, Some((seat, click))) => own._move(seat, click),
        (Deed::Pull(edges), Some((seat, click))) => {
            let edge = match (edges.top, edges.bottom, edges.left, edges.right) {
                (true, _, true, _) => ResizeEdge::TopLeft,
                (true, _, _, true) => ResizeEdge::TopRight,
                (_, true, true, _) => ResizeEdge::BottomLeft,
                (_, true, _, true) => ResizeEdge::BottomRight,
                (true, ..) => ResizeEdge::Top,
                (_, true, ..) => ResizeEdge::Bottom,
                (_, _, true, _) => ResizeEdge::Left,
                _ => ResizeEdge::Right,
            };
            own.resize(seat, click, edge);
        }
        (Deed::Menu(x, y), Some((seat, click))) => own.show_window_menu(seat, click, x, y),
        (Deed::Move | Deed::Pull(_) | Deed::Menu(..), None) => {}
        (Deed::Hide, _) => own.set_minimized(),
        (Deed::Fill, _) if layers.fills(id) => own.unset_maximized(),
        (Deed::Fill, _) => own.set_maximized(),
    }
}
