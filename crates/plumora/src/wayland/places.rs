//! Where the screens stand beside each other, for a picture that goes across all of them.

use super::*;
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{Event, ZxdgOutputV1},
};

#[derive(Default)]
pub(super) struct Places {
    /// Without it every screen stands for itself.
    pub(super) manager: Option<ZxdgOutputManagerV1>,
    asked: Vec<(u32, ZxdgOutputV1)>,
}

impl Places {
    pub(super) fn add(&mut self, number: u32, screen: &wl_output::WlOutput, handle: &QueueHandle<Desktop>) {
        if let Some(manager) = &self.manager {
            self.asked.push((number, manager.get_xdg_output(screen, handle, number)));
        }
    }

    pub(super) fn remove(&mut self, number: u32) {
        self.asked.iter().filter(|(known, _)| *known == number).for_each(|(_, screen)| screen.destroy());
        self.asked.retain(|(known, _)| *known != number);
    }
}

delegate_noop!(Desktop: ignore ZxdgOutputManagerV1);

impl Dispatch<ZxdgOutputV1, u32> for Desktop {
    fn event(
        desktop: &mut Self,
        _: &ZxdgOutputV1,
        event: Event,
        number: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let screen = desktop.shell.output(*number);
        match event {
            Event::LogicalPosition { x, y } => screen.corner = [x, y].map(f64::from),
            Event::LogicalSize { width, height } => screen.size = [width, height].map(f64::from),
            _ => {}
        }
    }
}
