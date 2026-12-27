//! Asks the compositor to keep the screens on, for the person and for programs that ask over the bus. This goes
//! by itself if the desktop ends.

use super::*;
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};

#[derive(Default)]
pub(super) struct Keeper {
    manager: Option<ZwpIdleInhibitManagerV1>,
    /// What asks for it now. The surface has no picture, so that nobody sees it.
    now: Option<(wl_surface::WlSurface, ZwpIdleInhibitorV1)>,
}

impl Keeper {
    pub(super) fn new(globals: &GlobalList, handle: &QueueHandle<Desktop>) -> Self {
        let manager = globals.bind(handle, 1..=1, ()).ok();
        if manager.is_none() {
            eprintln!("nothing here can keep the screen on: the compositor does not know how");
        }
        Self { manager, now: None }
    }
}

impl Desktop {
    pub(super) fn follow_keeper(&mut self, handle: &QueueHandle<Self>) {
        let is_wanted = self.shell.keeps_screen();
        if is_wanted == self.keeper.now.is_some() {
            return;
        }
        if let Some((surface, inhibitor)) = self.keeper.now.take() {
            inhibitor.destroy();
            surface.destroy();
        } else if let Some(manager) = &self.keeper.manager {
            let surface = self.compositor.create_surface(handle, ());
            let inhibitor = manager.create_inhibitor(&surface, handle, ());
            self.keeper.now = Some((surface, inhibitor));
        }
    }
}

delegate_noop!(Desktop: ignore wl_surface::WlSurface);
delegate_noop!(Desktop: ZwpIdleInhibitManagerV1);
delegate_noop!(Desktop: ZwpIdleInhibitorV1);
