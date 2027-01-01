//! Popups: surfaces beside a place on a layer, such as a menu. The window manager keeps them on the screen.

use std::sync::Arc;

use plumora_base::Area;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::xdg::shell::client::xdg_popup::{self, XdgPopup};
use wayland_protocols::xdg::shell::client::xdg_positioner::{Anchor, ConstraintAdjustment, Gravity, XdgPositioner};
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_wm_base::XdgWmBase;

use crate::globals::Globals;
use crate::layer::{LayerId, Layers, SHADOW};
use crate::target::Role;

/// On which side of its place a popup opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Popup {
    /// The layer beside which it opens.
    pub on: LayerId,
    /// A place on that layer, in its points.
    pub around: Area,
    pub side: Side,
    pub size: (u32, u32),
    /// It has the keyboard, and a click beside it closes it. That only works right after a click or a key.
    pub takes_clicks: bool,
}

impl Popup {
    /// The window manager counts from the corner of a window without its shadow.
    fn inside(&self, layers: &Layers) -> Self {
        let is_window = layers.target(self.on).is_some_and(|on| matches!(on.0.role, Role::Window { .. }));
        let away = if is_window && !layers.fills(self.on) { SHADOW.cast_signed() } else { 0 };
        let around = Area { x: self.around.x - away, y: self.around.y - away, ..self.around };
        Self { around, ..self.clone() }
    }

    fn place<S>(&self, shell: &XdgWmBase, handle: &QueueHandle<S>) -> XdgPositioner
    where
        S: Dispatch<XdgPositioner, ()> + 'static,
    {
        let place = shell.create_positioner(handle, ());
        let points = |size: u32| size.clamp(1, 10_000).cast_signed();
        place.set_size(points(self.size.0), points(self.size.1));
        let around = self.around;
        place.set_anchor_rect(around.x, around.y, around.width.max(1), around.height.max(1));
        let (anchor, gravity, slides) = match self.side {
            Side::Above => (Anchor::Top, Gravity::Top, ConstraintAdjustment::SlideX),
            Side::Below => (Anchor::Bottom, Gravity::Bottom, ConstraintAdjustment::SlideX),
            Side::Left => (Anchor::Left, Gravity::Left, ConstraintAdjustment::SlideY),
            Side::Right => (Anchor::Right, Gravity::Right, ConstraintAdjustment::SlideY),
        };
        place.set_anchor(anchor);
        place.set_gravity(gravity);
        place.set_constraint_adjustment(slides);
        place
    }
}

/// Nothing if its layer has gone, or the window manager knows no popups. `click` is the seat with the number of the last
/// click or key.
pub(crate) fn open<S>(
    layers: &mut Layers,
    connection: &Connection,
    handle: &QueueHandle<S>,
    globals: &Globals,
    popup: &Popup,
    click: Option<(&WlSeat, u32)>,
) -> Option<LayerId>
where
    S: Dispatch<WlSurface, ()>
        + Dispatch<XdgPositioner, ()>
        + Dispatch<XdgSurface, LayerId>
        + Dispatch<XdgPopup, LayerId>
        + Dispatch<WpViewport, ()>
        + Dispatch<WpFractionalScaleV1, LayerId>
        + Dispatch<ExtBackgroundEffectSurfaceV1, ()>
        + 'static,
{
    let shell = globals.shell.as_ref()?;
    let on = layers.target(popup.on)?;
    let parent = match &on.0.role {
        Role::Layer(_) => None,
        Role::Popup(parent, _) | Role::Window { of: parent, .. } => Some(parent),
        Role::Lock(_) => return None,
    };
    let keys = popup.takes_clicks.then(|| layers.begin_keys(popup.on));
    let id = layers.next();
    let surface = globals.compositor.create_surface(handle, ());
    let of = shell.get_xdg_surface(&surface, handle, id);
    let place = popup.inside(layers).place(shell, handle);
    let own = of.get_popup(parent, &place, handle, id);
    if let Role::Layer(layer) = &on.0.role {
        layer.get_popup(&own);
    }
    place.destroy();
    if let Some((seat, serial)) = click.filter(|_| popup.takes_clicks) {
        own.grab(seat, serial);
    }
    layers.add(id, connection, handle, globals, surface, Role::Popup(of, own));
    if let Some(layer) = keys {
        layers.give_keys(id, layer);
    }
    Some(id)
}

/// Says whether it could be moved. An older window manager only knows new ones.
pub(crate) fn change<S>(layers: &Layers, globals: &Globals, handle: &QueueHandle<S>, id: LayerId, popup: &Popup) -> bool
where
    S: Dispatch<XdgPositioner, ()> + 'static,
{
    let (Some(shell), Some(target)) = (&globals.shell, layers.target(id)) else { return false };
    let objects = Arc::clone(&target.0);
    let Role::Popup(_, own) = &objects.role else { return false };
    if own.version() < xdg_popup::REQ_REPOSITION_SINCE {
        return false;
    }
    let place = popup.inside(layers).place(shell, handle);
    own.reposition(&place, 0);
    place.destroy();
    true
}
