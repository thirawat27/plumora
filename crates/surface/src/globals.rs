//! What the window manager offers.

use wayland_client::globals::{BindError, GlobalList};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::{Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1;
use wayland_protocols::wp::alpha_modifier::v1::client::wp_alpha_modifier_v1::WpAlphaModifierV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gestures_v1::ZwpPointerGesturesV1;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_decoration_manager_v1::ZxdgDecorationManagerV1;
use wayland_protocols::xdg::shell::client::xdg_wm_base::XdgWmBase;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

use crate::error::Error;

#[derive(Debug)]
pub(crate) struct Globals {
    pub(crate) compositor: WlCompositor,
    pub(crate) layers: ZwlrLayerShellV1,
    pub(crate) viewports: WpViewporter,
    pub(crate) scales: WpFractionalScaleManagerV1,
    /// For popups and windows.
    pub(crate) shell: Option<XdgWmBase>,
    /// Knows how large the screens are in points.
    pub(crate) sizes: Option<ZxdgOutputManagerV1>,
    /// They draw the title of a window.
    pub(crate) frames: Option<ZxdgDecorationManagerV1>,
    pub(crate) effects: Option<ExtBackgroundEffectManagerV1>,
    /// Lets a picture fade that nobody draws any more.
    pub(crate) alphas: Option<WpAlphaModifierV1>,
    /// Gives all keys to a window.
    pub(crate) claims: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    /// Lets the window of another program come to the front.
    pub(crate) passes: Option<XdgActivationV1>,
    pub(crate) shapes: Option<WpCursorShapeManagerV1>,
    pub(crate) gestures: Option<ZwpPointerGesturesV1>,
}

impl Globals {
    pub(crate) fn bind<S>(list: &GlobalList, handle: &QueueHandle<S>) -> Result<Self, Error>
    where
        S: Dispatch<WlCompositor, ()>
            + Dispatch<ZwlrLayerShellV1, ()>
            + Dispatch<WpViewporter, ()>
            + Dispatch<WpFractionalScaleManagerV1, ()>
            + Dispatch<XdgWmBase, ()>
            + Dispatch<ZxdgDecorationManagerV1, ()>
            + Dispatch<ZxdgOutputManagerV1, ()>
            + Dispatch<ExtBackgroundEffectManagerV1, ()>
            + Dispatch<WpAlphaModifierV1, ()>
            + Dispatch<ZwpKeyboardShortcutsInhibitManagerV1, ()>
            + Dispatch<XdgActivationV1, ()>
            + Dispatch<WpCursorShapeManagerV1, ()>
            + Dispatch<ZwpPointerGesturesV1, ()>
            + 'static,
    {
        fn needed<T: Proxy>(bound: Result<T, BindError>) -> Result<T, Error> {
            bound.map_err(|error| Error::Unable(format!("{}: {error}", T::interface().name)))
        }
        Ok(Self {
            compositor: needed(list.bind(handle, 4..=6, ()))?,
            layers: needed(list.bind(handle, 4..=5, ()))?,
            viewports: needed(list.bind(handle, 1..=1, ()))?,
            scales: needed(list.bind(handle, 1..=1, ()))?,
            shell: list.bind(handle, 1..=6, ()).ok(),
            frames: list.bind(handle, 1..=1, ()).ok(),
            sizes: list.bind(handle, 2..=3, ()).ok(),
            effects: list.bind(handle, 1..=1, ()).ok(),
            alphas: list.bind(handle, 1..=1, ()).ok(),
            claims: list.bind(handle, 1..=1, ()).ok(),
            passes: list.bind(handle, 1..=1, ()).ok(),
            shapes: list.bind(handle, 1..=1, ()).ok(),
            gestures: list.bind(handle, 1..=3, ()).ok(),
        })
    }
}
