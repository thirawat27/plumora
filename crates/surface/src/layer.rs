//! Layers: surfaces at a fixed place of a screen, such as a bar.

use std::collections::HashMap;
use std::sync::Arc;

use plumora_base::Area;
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
};

use crate::globals::Globals;
use crate::screens::ScreenId;
use crate::target::{Objects, Role, Target};

/// How much room there is around a window for its shadow, in points. There is none while it [fills](crate::Client::fills)
/// the screen.
pub const SHADOW: u32 = 14;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LayerId(u32);

/// When a layer has the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keys {
    #[default]
    Never,
    /// Somebody has clicked on it, and on nothing else since. It may also have been before this was chosen.
    Clicked,
    /// As long as it is there, and nothing else has it.
    Always,
}

/// What a layer is in front of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Nothing, such as a wallpaper.
    Background,
    /// The wallpaper.
    Bottom,
    /// The windows.
    Top,
    /// Everything, also a window that fills the screen.
    Overlay,
    /// Everything, and nothing else is seen: [`Client::lock`](crate::Client::lock) has to come before. It lies on all of
    /// its screen, whatever else the layer says.
    Lock,
}

/// The edges of the screen at which a layer lies. Between two that face each other it is as long as they are apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// What it is, for the window manager.
    pub name: &'static str,
    pub screen: ScreenId,
    pub depth: Depth,
    pub edges: Edges,
    /// In points. 0 is as much as there is between the edges.
    pub size: (u32, u32),
    /// How much windows leave free for it, from the edge on.
    pub keeps: i32,
    pub keys: Keys,
}

impl Layer {
    /// What lies below the windows, and what hides the whole screen, is never seen to go.
    pub fn can_fade(&self) -> bool {
        matches!(self.depth, Depth::Top | Depth::Overlay)
    }

    /// Whether it is the same thing for those who look at it, only opened anew.
    pub fn follows(&self, other: &Self) -> bool {
        (self.name, self.screen) == (other.name, other.screen)
    }

    /// Whether one can become the other while it is there. One that waits for a click does not take the keyboard by
    /// itself before it is opened anew.
    pub fn is_same(&self, other: &Self) -> bool {
        let keys = [self.keys, other.keys];
        let stays = self.keys == other.keys || keys.contains(&Keys::Never) || !keys.contains(&Keys::Always);
        stays && Self { keys: other.keys, ..self.clone() } == *other
    }
}

/// What a layer is like for the window manager. It counts with the next picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Where the pointer reaches it, or everywhere.
    pub input: Option<Vec<Area>>,
    /// Behind which parts of it everything is blurred.
    pub blurred: Vec<Area>,
}

#[derive(Debug)]
struct Shown {
    objects: Arc<Objects>,
    /// Nothing until the window manager has said it.
    size: Option<(u32, u32)>,
    /// In parts of 120, as Wayland tells it.
    scale: u32,
    look: Look,
    keys: Keys,
    /// The layer from which this popup takes the keyboard.
    keys_of: Option<LayerId>,
    /// Whether a window is as large as the screen, and its size without its shadow while it is not.
    fills: bool,
    floats: Option<(u32, u32)>,
}

#[derive(Debug, Default)]
pub(crate) struct Layers {
    last: u32,
    all: HashMap<LayerId, Shown>,
}

/// In how many parts Wayland divides a scale.
const PARTS: u32 = 120;

fn interest(keys: Keys) -> KeyboardInteractivity {
    match keys {
        Keys::Never => KeyboardInteractivity::None,
        Keys::Clicked => KeyboardInteractivity::OnDemand,
        Keys::Always => KeyboardInteractivity::Exclusive,
    }
}

impl Layers {
    pub(crate) fn target(&self, id: LayerId) -> Option<Target> {
        self.all.get(&id).map(|shown| Target(shown.objects.clone()))
    }

    pub(crate) fn size(&self, id: LayerId) -> Option<((u32, u32), f32)> {
        let shown = self.all.get(&id)?;
        Some((shown.size?, shown.scale as f32 / PARTS as f32))
    }

    /// Gives what it consists of to somebody who wants it a little longer, if it has ever had a picture.
    pub(crate) fn remove(&mut self, id: LayerId) -> Option<Arc<Objects>> {
        let shown = self.all.remove(&id)?;
        let (gone, objects) = (shown.keys_of, shown.size.map(|_| shown.objects));
        if let Some(layer) = gone.filter(|layer| self.popup_with_keys(*layer).is_none()) {
            let keys = self.all.get(&layer).map(|shown| shown.keys).unwrap_or_default();
            self.ask_for_keys(layer, interest(keys));
        }
        objects
    }

    /// Has to come before the popup takes the clicks: from then on the window manager leaves the keyboard where it is. It
    /// gives it to layers only, so the layer below asks. Says which one that is.
    pub(crate) fn begin_keys(&self, on: LayerId) -> LayerId {
        let layer = self.all.get(&on).and_then(|shown| shown.keys_of).unwrap_or(on);
        self.ask_for_keys(layer, KeyboardInteractivity::Exclusive);
        layer
    }

    pub(crate) fn give_keys(&mut self, popup: LayerId, layer: LayerId) {
        if let Some(shown) = self.all.get_mut(&popup) {
            shown.keys_of = Some(layer);
        }
    }

    /// Whose the keys of a layer are: the last popup that has taken them, or its own.
    pub(crate) fn keys_for(&self, layer: LayerId) -> LayerId {
        self.popup_with_keys(layer).unwrap_or(layer)
    }

    fn popup_with_keys(&self, layer: LayerId) -> Option<LayerId> {
        let popups = self.all.iter().filter(|(_, shown)| shown.keys_of == Some(layer));
        popups.map(|(id, _)| *id).max_by_key(|id| id.0)
    }

    pub(crate) fn set_keys(&mut self, id: LayerId, keys: Keys) {
        if let Some(shown) = self.all.get_mut(&id) {
            shown.keys = keys;
            // A popup gives them back when it goes.
            if self.popup_with_keys(id).is_none() {
                self.ask_for_keys(id, interest(keys));
            }
        }
    }

    fn ask_for_keys(&self, layer: LayerId, how: KeyboardInteractivity) {
        if let Some(Shown { objects, .. }) = self.all.get(&layer)
            && let Role::Layer(role) = &objects.role
        {
            role.set_keyboard_interactivity(how);
            objects.surface.commit();
        }
    }

    pub(crate) fn surface(&self, id: LayerId) -> Option<&WlSurface> {
        self.all.get(&id).map(|shown| &shown.objects.surface)
    }

    /// The layer or popup to which a surface belongs.
    pub(crate) fn of(&self, surface: &WlSurface) -> Option<LayerId> {
        self.all.iter().find(|(_, shown)| shown.objects.surface == *surface).map(|(id, _)| *id)
    }

    pub(crate) fn ask_for_frame<S>(&self, id: LayerId, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlCallback, LayerId> + 'static,
    {
        if let Some(shown) = self.all.get(&id) {
            shown.objects.surface.frame(handle, id);
        }
    }

    /// `output` is its screen, if that is still there.
    pub(crate) fn open<S>(
        &mut self,
        connection: &Connection,
        handle: &QueueHandle<S>,
        globals: &Globals,
        output: Option<&WlOutput>,
        layer: &Layer,
    ) -> LayerId
    where
        S: Dispatch<WlSurface, ()>
            + Dispatch<ZwlrLayerSurfaceV1, LayerId>
            + Dispatch<WpViewport, ()>
            + Dispatch<WpFractionalScaleV1, LayerId>
            + Dispatch<ExtBackgroundEffectSurfaceV1, ()>
            + 'static,
    {
        let id = self.next();
        let depth = match layer.depth {
            Depth::Background => zwlr_layer_shell_v1::Layer::Background,
            Depth::Bottom => zwlr_layer_shell_v1::Layer::Bottom,
            Depth::Top => zwlr_layer_shell_v1::Layer::Top,
            Depth::Overlay | Depth::Lock => zwlr_layer_shell_v1::Layer::Overlay,
        };
        let edges = [
            (layer.edges.top, Anchor::Top),
            (layer.edges.bottom, Anchor::Bottom),
            (layer.edges.left, Anchor::Left),
            (layer.edges.right, Anchor::Right),
        ];
        let surface = globals.compositor.create_surface(handle, ());
        let name = layer.name.to_string();
        let role = globals.layers.get_layer_surface(&surface, output, depth, name, handle, id);
        role.set_anchor(edges.into_iter().filter(|(is_at, _)| *is_at).map(|(_, edge)| edge).collect());
        role.set_size(layer.size.0, layer.size.1);
        role.set_exclusive_zone(layer.keeps);
        role.set_keyboard_interactivity(interest(layer.keys));
        self.add(id, connection, handle, globals, surface, Role::Layer(role));
        if let Some(shown) = self.all.get_mut(&id) {
            shown.keys = layer.keys;
        }
        id
    }

    pub(crate) fn next(&mut self) -> LayerId {
        self.last += 1;
        LayerId(self.last)
    }

    /// Keeps a new surface that has its role, and asks how large it may be.
    pub(crate) fn add<S>(
        &mut self,
        id: LayerId,
        connection: &Connection,
        handle: &QueueHandle<S>,
        globals: &Globals,
        surface: WlSurface,
        role: Role,
    ) where
        S: Dispatch<WpViewport, ()>
            + Dispatch<WpFractionalScaleV1, LayerId>
            + Dispatch<ExtBackgroundEffectSurfaceV1, ()>
            + 'static,
    {
        let objects = Objects {
            connection: connection.clone(),
            viewport: globals.viewports.get_viewport(&surface, handle, ()),
            scale: globals.scales.get_fractional_scale(&surface, handle, id),
            effect: globals.effects.as_ref().map(|effects| effects.get_background_effect(&surface, handle, ())),
            role,
            surface,
        };
        // Without a picture this only asks how large it may be. What locks a screen hears it at once, and has to have one.
        if !matches!(objects.role, Role::Lock(_)) {
            objects.surface.commit();
        }
        let shown = Shown {
            objects: Arc::new(objects),
            size: None,
            scale: PARTS,
            look: Look::default(),
            keys_of: None,
            fills: false,
            floats: None,
            keys: Keys::Never,
        };
        self.all.insert(id, shown);
    }

    pub(crate) fn set_look<S>(&mut self, id: LayerId, look: Look, compositor: &WlCompositor, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlRegion, ()> + 'static,
    {
        let Some(shown) = self.all.get_mut(&id).filter(|shown| shown.look != look) else { return };
        let region = |areas: &[Area]| {
            let region = compositor.create_region(handle, ());
            areas.iter().for_each(|area| region.add(area.x, area.y, area.width, area.height));
            region
        };
        let input = look.input.as_deref().map(region);
        shown.objects.surface.set_input_region(input.as_ref());
        input.iter().for_each(WlRegion::destroy);
        if let Some(effect) = &shown.objects.effect {
            let blurred = region(&look.blurred);
            effect.set_blur_region(Some(&blurred));
            blurred.destroy();
        }
        shown.look = look;
    }

    /// The same for a window, whose size is told without its shadow. It has that of its own choice while the window
    /// manager wants none.
    pub(crate) fn set_window_size(&mut self, id: LayerId, (width, height): (u32, u32), fills: bool) {
        let Some(shown) = self.all.get_mut(&id) else { return };
        let Role::Window { size, of, .. } = &shown.objects.role else { return };
        let own = shown.floats.unwrap_or(*size);
        let now = (if width == 0 { own.0 } else { width }, if height == 0 { own.1 } else { height });
        if !fills {
            shown.floats = Some(now);
        }
        let around = if fills { 0 } else { SHADOW };
        shown.fills = fills;
        let place = around.cast_signed();
        of.set_window_geometry(place, place, now.0.cast_signed(), now.1.cast_signed());
        self.set_size(id, (now.0 + 2 * around, now.1 + 2 * around));
    }

    /// Whether a window is as large as the screen, and has no shadow.
    pub(crate) fn fills(&self, id: LayerId) -> bool {
        self.all.get(&id).is_some_and(|shown| shown.fills)
    }

    /// The window manager has said how large it is. Says whether that is new.
    pub(crate) fn set_size(&mut self, id: LayerId, (width, height): (u32, u32)) -> bool {
        let Some(shown) = self.all.get_mut(&id) else { return false };
        let size = (width.max(1), height.max(1));
        shown.objects.viewport.set_destination(size.0.cast_signed(), size.1.cast_signed());
        shown.size.replace(size) != Some(size)
    }

    /// The same for its scale, in parts of 120. It is only new for one that has a size.
    pub(crate) fn set_scale(&mut self, id: LayerId, scale: u32) -> bool {
        let Some(shown) = self.all.get_mut(&id) else { return false };
        let scale = scale.max(1);
        std::mem::replace(&mut shown.scale, scale) != scale && shown.size.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::{Depth, Edges, Keys, Layer, ScreenId};

    #[test]
    fn a_layer_gives_the_keyboard_away_and_stays() {
        let layer = |keys| {
            let (edges, screen) = (Edges { top: true, bottom: false, left: false, right: false }, ScreenId::default());
            Layer { name: "tools", screen, depth: Depth::Overlay, edges, size: (10, 10), keeps: 0, keys }
        };
        let [never, clicked, always] = [Keys::Never, Keys::Clicked, Keys::Always].map(layer);
        assert!(always.is_same(&never) && never.is_same(&always) && never.is_same(&clicked));
        assert!(!clicked.is_same(&always) && !always.is_same(&clicked));
        assert!(!never.is_same(&Layer { size: (20, 10), ..never.clone() }));
    }
}
