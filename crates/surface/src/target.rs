//! What a graphics card needs to draw into a surface. This is the only place that hands out pointers of Wayland.
#![allow(unsafe_code)]

use std::ptr::NonNull;
use std::sync::Arc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    WaylandDisplayHandle, WaylandWindowHandle, WindowHandle,
};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_surface_v1::ExtSessionLockSurfaceV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1;
use wayland_protocols::xdg::shell::client::xdg_popup::XdgPopup;
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_toplevel::XdgToplevel;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

/// What a surface is for the window manager.
#[derive(Debug)]
pub(crate) enum Role {
    Layer(ZwlrLayerSurfaceV1),
    Lock(ExtSessionLockSurfaceV1),
    Popup(XdgSurface, XdgPopup),
    Window {
        of: XdgSurface,
        own: XdgToplevel,
        frame: Option<ZxdgToplevelDecorationV1>,
        /// As long as the window manager wants none.
        size: (u32, u32),
    },
}

/// The objects of a layer, a popup or a window. They end together, and not before the last one who draws into them.
#[derive(Debug)]
pub(crate) struct Objects {
    pub(crate) connection: Connection,
    pub(crate) surface: WlSurface,
    pub(crate) role: Role,
    pub(crate) viewport: WpViewport,
    pub(crate) scale: WpFractionalScaleV1,
    /// Nothing in the plain window manager, which cannot blur.
    pub(crate) effect: Option<ExtBackgroundEffectSurfaceV1>,
}

impl Drop for Objects {
    fn drop(&mut self) {
        if let Some(effect) = &self.effect {
            effect.destroy();
        }
        self.scale.destroy();
        self.viewport.destroy();
        match &self.role {
            Role::Layer(layer) => layer.destroy(),
            Role::Lock(lock) => lock.destroy(),
            Role::Popup(surface, popup) => {
                popup.destroy();
                surface.destroy();
            }
            Role::Window { of, own, frame, .. } => {
                frame.iter().for_each(ZxdgToplevelDecorationV1::destroy);
                own.destroy();
                of.destroy();
            }
        }
        self.surface.destroy();
    }
}

/// A surface to draw into. It stays there as long as this does, also when its layer is closed.
#[derive(Clone, Debug)]
pub struct Target(pub(crate) Arc<Objects>);

impl HasDisplayHandle for Target {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let display = NonNull::new(self.0.connection.backend().display_ptr()).ok_or(HandleError::Unavailable)?;
        let raw = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display.cast()));
        // SAFETY: the connection lives as long as `self`, from which the handle is borrowed.
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}

impl HasWindowHandle for Target {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let surface = NonNull::new(self.0.surface.id().as_ptr()).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Wayland(WaylandWindowHandle::new(surface.cast()));
        // SAFETY: the surface is only destroyed with the last `Target`, and the handle is borrowed from this one.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}
