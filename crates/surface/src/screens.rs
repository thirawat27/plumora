//! The screens that there are.

use std::collections::HashMap;

use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::ZxdgOutputV1;

/// A screen has another one each time that it is plugged in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScreenId(pub(crate) u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub id: ScreenId,
    /// The connector, such as `HDMI-A-1`.
    pub name: String,
    /// In points, if the window manager tells it.
    pub size: Option<(u32, u32)>,
}

#[derive(Debug, Default)]
pub(crate) struct Screens {
    all: Vec<(Screen, WlOutput, Option<ZxdgOutputV1>)>,
    places: HashMap<ScreenId, (i32, i32)>,
}

impl Screens {
    /// Of which the name is known: the others are still being told about.
    pub(crate) fn known(&self) -> impl Iterator<Item = &Screen> {
        self.all.iter().map(|(screen, ..)| screen).filter(|screen| !screen.name.is_empty())
    }

    pub(crate) fn output(&self, id: ScreenId) -> Option<&WlOutput> {
        self.all.iter().find(|(screen, ..)| screen.id == id).map(|(_, output, _)| output)
    }

    pub(crate) fn add<S>(
        &mut self,
        registry: &WlRegistry,
        global: u32,
        sizes: Option<&ZxdgOutputManagerV1>,
        handle: &QueueHandle<S>,
    ) where
        S: Dispatch<WlOutput, ScreenId> + Dispatch<ZxdgOutputV1, ScreenId> + 'static,
    {
        // The name came with the fourth version.
        let output = registry.bind(global, 4, handle, ScreenId(global));
        let size = sizes.map(|sizes| sizes.get_xdg_output(&output, handle, ScreenId(global)));
        self.all.push((Screen { id: ScreenId(global), name: String::new(), size: None }, output, size));
    }

    pub(crate) fn set_name(&mut self, id: ScreenId, name: String) {
        if let Some((screen, ..)) = self.all.iter_mut().find(|(screen, ..)| screen.id == id) {
            screen.name = name;
        }
    }

    /// Says whether that is new.
    pub(crate) fn set_size(&mut self, id: ScreenId, size: (u32, u32)) -> bool {
        let screen = self.all.iter_mut().find(|(screen, ..)| screen.id == id);
        screen.is_some_and(|(screen, ..)| screen.size.replace(size) != Some(size))
    }

    pub(crate) fn set_place(&mut self, id: ScreenId, place: (i32, i32)) {
        self.places.insert(id, place);
    }

    /// Its corner at the left and the top among the others, in points.
    pub(crate) fn place(&self, id: ScreenId) -> Option<(i32, i32)> {
        self.places.get(&id).copied()
    }

    /// Says whether there was one.
    pub(crate) fn remove(&mut self, global: u32) -> bool {
        let Some(place) = self.all.iter().position(|(screen, ..)| screen.id == ScreenId(global)) else { return false };
        let (_, output, size) = self.all.remove(place);
        self.places.remove(&ScreenId(global));
        if let Some(size) = size {
            size.destroy();
        }
        output.release();
        true
    }
}
