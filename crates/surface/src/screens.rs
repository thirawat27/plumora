//! The screens that there are.

use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::{Dispatch, QueueHandle};

/// A screen has another one each time that it is plugged in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScreenId(pub(crate) u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub id: ScreenId,
    /// The connector, such as `HDMI-A-1`.
    pub name: String,
}

#[derive(Debug, Default)]
pub(crate) struct Screens {
    all: Vec<(Screen, WlOutput)>,
}

impl Screens {
    /// Of which the name is known: the others are still being told about.
    pub(crate) fn known(&self) -> impl Iterator<Item = &Screen> {
        self.all.iter().map(|(screen, _)| screen).filter(|screen| !screen.name.is_empty())
    }

    pub(crate) fn output(&self, id: ScreenId) -> Option<&WlOutput> {
        self.all.iter().find(|(screen, _)| screen.id == id).map(|(_, output)| output)
    }

    pub(crate) fn add<S>(&mut self, registry: &WlRegistry, global: u32, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlOutput, ScreenId> + 'static,
    {
        // The name came with the fourth version.
        let output = registry.bind(global, 4, handle, ScreenId(global));
        self.all.push((Screen { id: ScreenId(global), name: String::new() }, output));
    }

    pub(crate) fn set_name(&mut self, id: ScreenId, name: String) {
        if let Some((screen, _)) = self.all.iter_mut().find(|(screen, _)| screen.id == id) {
            screen.name = name;
        }
    }

    /// Says whether there was one.
    pub(crate) fn remove(&mut self, global: u32) -> bool {
        let Some(place) = self.all.iter().position(|(screen, _)| screen.id == ScreenId(global)) else { return false };
        self.all.remove(place).1.release();
        true
    }
}
