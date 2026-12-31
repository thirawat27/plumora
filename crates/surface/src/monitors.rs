//! What each screen can show, for a page on which somebody chooses. It has a connection of its own for a moment.

use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, event_created_child};
use wayland_protocols_wlr::output_management::v1::client::zwlr_output_head_v1::{
    self as head, AdaptiveSyncState, ZwlrOutputHeadV1,
};
use wayland_protocols_wlr::output_management::v1::client::zwlr_output_manager_v1::{
    self as manager, ZwlrOutputManagerV1,
};
use wayland_protocols_wlr::output_management::v1::client::zwlr_output_mode_v1::{self as mode, ZwlrOutputModeV1};

use crate::error::Error;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    /// The connector, such as `HDMI-A-1`.
    pub name: String,
    /// For people: who made it, and what it is called.
    pub about: String,
    pub is_on: bool,
    pub modes: Vec<Mode>,
    /// Which of them it shows.
    pub mode: Option<usize>,
    /// Its upper left corner among all screens, in points.
    pub place: (i32, i32),
    pub scale: f64,
    /// By how many quarters its picture is turned.
    pub turns: u8,
    /// Whether it waits for the pictures of a game. Nothing if the window manager does not say.
    pub waits: Option<bool>,
}

/// A size in pixels, and how many pictures it shows in a second, times 1000.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode {
    pub size: (u32, u32),
    pub rate: u32,
    /// The one for which the screen was made.
    pub is_best: bool,
}

/// Those that there are now, from the left to the right.
pub fn monitors() -> Result<Vec<Monitor>, Error> {
    let connection = Connection::connect_to_env()?;
    let (list, mut queue) = registry_queue_init::<Heads>(&connection)?;
    let bound: Result<ZwlrOutputManagerV1, _> = list.bind(&queue.handle(), 1..=4, ());
    bound.map_err(|error| Error::Unable(error.to_string()))?;
    let mut heads = Heads::default();
    queue.roundtrip(&mut heads)?;
    Ok(heads.told())
}

#[derive(Default)]
struct Heads {
    heads: Vec<(ObjectId, Monitor, Vec<ObjectId>, Option<ObjectId>)>,
    modes: Vec<(ObjectId, Mode)>,
}

impl Heads {
    fn told(self) -> Vec<Monitor> {
        let mode_of = |id: &ObjectId| self.modes.iter().find(|(known, _)| known == id).map(|(_, mode)| *mode);
        let all = self.heads.into_iter().map(|(_, monitor, modes, now)| Monitor {
            mode: modes.iter().position(|id| Some(id) == now.as_ref()),
            modes: modes.iter().map(|id| mode_of(id).unwrap_or_default()).collect(),
            ..monitor
        });
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|monitor| (!monitor.is_on, monitor.place));
        all
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Heads {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrOutputManagerV1, ()> for Heads {
    fn event(
        heads: &mut Self,
        _: &ZwlrOutputManagerV1,
        event: manager::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let manager::Event::Head { head } = event {
            heads.heads.push((head.id(), Monitor { scale: 1.0, ..Monitor::default() }, Vec::new(), None));
        }
    }

    event_created_child!(Heads, ZwlrOutputManagerV1, [manager::EVT_HEAD_OPCODE => (ZwlrOutputHeadV1, ())]);
}

impl Dispatch<ZwlrOutputHeadV1, ()> for Heads {
    fn event(
        heads: &mut Self,
        proxy: &ZwlrOutputHeadV1,
        event: head::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some((_, monitor, modes, now)) = heads.heads.iter_mut().find(|(id, ..)| *id == proxy.id()) else { return };
        match event {
            head::Event::Name { name } => monitor.name = name,
            head::Event::Description { description } => monitor.about = description,
            head::Event::Mode { mode } => {
                modes.push(mode.id());
                heads.modes.push((mode.id(), Mode::default()));
            }
            head::Event::Enabled { enabled } => monitor.is_on = enabled != 0,
            head::Event::CurrentMode { mode } => *now = Some(mode.id()),
            head::Event::Position { x, y } => monitor.place = (x, y),
            head::Event::Transform { transform } => {
                let turn = match transform {
                    WEnum::Value(turn) => turn as u32,
                    WEnum::Unknown(turn) => turn,
                };
                // From 4 on the picture is a mirror image too.
                monitor.turns = (turn % 4) as u8;
            }
            head::Event::Scale { scale } => monitor.scale = scale,
            head::Event::AdaptiveSync { state } => {
                monitor.waits = Some(state == WEnum::Value(AdaptiveSyncState::Enabled));
            }
            _ => {}
        }
    }

    event_created_child!(Heads, ZwlrOutputHeadV1, [head::EVT_MODE_OPCODE => (ZwlrOutputModeV1, ())]);
}

impl Dispatch<ZwlrOutputModeV1, ()> for Heads {
    fn event(
        heads: &mut Self,
        proxy: &ZwlrOutputModeV1,
        event: mode::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some((_, known)) = heads.modes.iter_mut().find(|(id, _)| *id == proxy.id()) else { return };
        match event {
            mode::Event::Size { width, height } => {
                known.size = (width.max(0).unsigned_abs(), height.max(0).unsigned_abs());
            }
            mode::Event::Refresh { refresh } => known.rate = refresh.max(0).unsigned_abs(),
            mode::Event::Preferred => known.is_best = true,
            _ => {}
        }
    }
}
