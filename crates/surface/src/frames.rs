//! The titles of windows. The window manager says which windows need one, and shows what is drawn here.

use std::fs::File;
use std::io::Write;
use std::ops::Range;
use std::os::fd::{AsFd, BorrowedFd};
use std::time::Instant;

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::{BindError, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop, event_created_child};

use crate::error::Error;
use crate::protocol::luminus_frame_v1::{self, LuminusFrameV1, State as Flags};
use crate::protocol::luminus_frames_v1::{self, LuminusFramesV1};
use crate::waiting::wait;

/// The one program that draws the titles of windows.
#[derive(Debug)]
pub struct Frames {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
    shm: WlShm,
    drawer: LuminusFramesV1,
}

/// A window that needs a title.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameId(u64);

/// What a window is like now.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub title: String,
    /// The `app_id`, or the class of a window for X11.
    pub program: String,
    pub active: bool,
    /// It fills the screen, but still has its title.
    pub filled: bool,
    /// Somebody should look at it.
    pub calls: bool,
    /// Of the title, in points.
    pub width: u32,
    /// How many pixels a point has.
    pub scale: f32,
    /// The button below the pointer, and whether it is held down.
    pub pointed: Option<(FrameButton, bool)>,
    /// All windows that share its place, from the left to the right, or none.
    pub tabs: Vec<FrameTab>,
    /// Which one of them this window is.
    pub own_tab: usize,
    /// The tab below the pointer.
    pub pointed_tab: Option<usize>,
}

/// A window that shares its place with others.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameTab {
    pub title: String,
    pub program: String,
    /// Somebody should look at it.
    pub calls: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameButton {
    Hide,
    Fill,
    Close,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameEvent {
    /// It is new, or something about it is.
    Changed(FrameId),
    Gone(FrameId),
}

/// What titles have in common, also before they are drawn. The colors are `0xRRGGBB`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameStyle {
    /// In points.
    pub height: u32,
    pub ground: u32,
    pub line: u32,
}

/// A picture of a title: three pieces beside each other, for the left end of the window, its name, and the right end.
#[derive(Clone, Copy, Debug)]
pub struct TitlePicture<'a> {
    /// Row by row: blue, green, red and opacity, with which the colors are multiplied.
    pub pixels: &'a [u8],
    /// In pixels.
    pub size: (u32, u32),
    /// How wide the pieces are, in points.
    pub left: u32,
    pub name: u32,
    pub right: u32,
    /// Where the buttons are, in points from the left end of the picture.
    pub buttons: &'a [(FrameButton, Range<u32>)],
    /// Where the tabs are in the piece with the name, counted in the same way.
    pub tabs: &'a [Range<u32>],
}

#[derive(Debug, Default)]
struct State {
    all: Vec<Known>,
    last: u64,
    events: Vec<FrameEvent>,
}

#[derive(Debug)]
struct Known {
    id: FrameId,
    object: LuminusFrameV1,
    frame: Frame,
}

impl Frames {
    pub fn connect() -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (list, queue) = registry_queue_init::<State>(&connection)?;
        let handle = queue.handle();
        let unable = |error: BindError| Error::Unable(error.to_string());
        let shm = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let drawer = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        Ok(Self { connection, queue, state: State::default(), shm, drawer })
    }

    /// Before this no window has a title.
    pub fn set_style(&self, style: FrameStyle) {
        self.drawer.set_style(style.height.cast_signed(), style.ground, style.line);
    }

    pub fn frame(&self, id: FrameId) -> Option<&Frame> {
        self.state.all.iter().find(|known| known.id == id).map(|known| &known.frame)
    }

    /// The window manager keeps the picture, also when this program ends.
    pub fn show(&self, id: FrameId, picture: &TitlePicture<'_>) -> Result<(), Error> {
        let Some(known) = self.state.all.iter().find(|known| known.id == id) else { return Ok(()) };
        let (width, height) = (picture.size.0.cast_signed(), picture.size.1.cast_signed());
        let size = i32::try_from(picture.pixels.len()).ok().filter(|size| *size == width * height * 4);
        let size = size.ok_or_else(|| Error::Unable("the picture of a title has another size".to_string()))?;
        let mut file = File::from(memfd_create("title", MemfdFlags::CLOEXEC).map_err(std::io::Error::from)?);
        file.write_all(picture.pixels)?;

        let handle = self.queue.handle();
        let pool = self.shm.create_pool(file.as_fd(), size, &handle, ());
        let buffer = pool.create_buffer(0, width, height, width * 4, Format::Argb8888, &handle, ());
        for (button, place) in picture.buttons {
            let button = match button {
                FrameButton::Hide => luminus_frame_v1::Button::Hide,
                FrameButton::Fill => luminus_frame_v1::Button::Fill,
                FrameButton::Close => luminus_frame_v1::Button::Close,
            };
            let width = place.end.saturating_sub(place.start);
            known.object.set_button(button, place.start.cast_signed(), width.cast_signed());
        }
        for (number, place) in (1..).zip(picture.tabs) {
            let width = place.end.saturating_sub(place.start);
            known.object.set_tab(number, place.start.cast_signed(), width.cast_signed());
        }
        let points = |points: u32| points.cast_signed();
        known.object.show(&buffer, points(picture.left), points(picture.name), points(picture.right));
        buffer.destroy();
        pool.destroy();
        Ok(())
    }

    /// Waits until something happens, but not longer than `until`, and not when one of the files has something to
    /// read. Then there may be no events.
    pub fn wait(&mut self, until: Option<Instant>, files: &[BorrowedFd<'_>]) -> Result<Vec<FrameEvent>, Error> {
        wait(&self.connection, &mut self.queue, &mut self.state, |state| &mut state.events, until, files)
    }
}

impl State {
    fn known(&mut self, object: &LuminusFrameV1) -> Option<&mut Known> {
        self.all.iter_mut().find(|known| known.object == *object)
    }
}

impl Dispatch<LuminusFramesV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &LuminusFramesV1,
        event: luminus_frames_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let luminus_frames_v1::Event::Frame { id: object } = event;
        state.last += 1;
        let frame = Frame {
            title: String::new(),
            program: String::new(),
            active: false,
            filled: false,
            calls: false,
            width: 0,
            scale: 1.0,
            pointed: None,
            tabs: Vec::new(),
            own_tab: 0,
            pointed_tab: None,
        };
        state.all.push(Known { id: FrameId(state.last), object, frame });
    }

    event_created_child!(State, LuminusFramesV1, [
        luminus_frames_v1::EVT_FRAME_OPCODE => (LuminusFrameV1, ()),
    ]);
}

impl Dispatch<LuminusFrameV1, ()> for State {
    fn event(
        state: &mut Self,
        object: &LuminusFrameV1,
        event: luminus_frame_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(known) = state.known(object) else { return };
        let (id, frame) = (known.id, &mut known.frame);
        match event {
            luminus_frame_v1::Event::Title { title } => frame.title = title,
            luminus_frame_v1::Event::Program { program } => frame.program = program,
            luminus_frame_v1::Event::State { state: WEnum::Value(flags) } => {
                (frame.active, frame.filled) = (flags.contains(Flags::Active), flags.contains(Flags::Filled));
                frame.calls = flags.contains(Flags::Calls);
            }
            luminus_frame_v1::Event::Width { width } => frame.width = u32::try_from(width).unwrap_or(0),
            luminus_frame_v1::Event::Scale { scale } => frame.scale = scale as f32 / 120.0,
            luminus_frame_v1::Event::Tabs { own, .. } => {
                frame.tabs.clear();
                frame.own_tab = own.saturating_sub(1) as usize;
            }
            luminus_frame_v1::Event::Tab { title, program, calls } => {
                frame.tabs.push(FrameTab { title, program, calls: calls != 0 });
            }
            luminus_frame_v1::Event::Pointer { button, down, tab } => {
                frame.pointed_tab = tab.checked_sub(1).map(|tab| tab as usize);
                let button = match button {
                    WEnum::Value(luminus_frame_v1::Button::Hide) => Some(FrameButton::Hide),
                    WEnum::Value(luminus_frame_v1::Button::Fill) => Some(FrameButton::Fill),
                    WEnum::Value(luminus_frame_v1::Button::Close) => Some(FrameButton::Close),
                    _ => None,
                };
                frame.pointed = button.map(|button| (button, down != 0));
            }
            luminus_frame_v1::Event::Done => state.events.push(FrameEvent::Changed(id)),
            luminus_frame_v1::Event::Gone => {
                object.destroy();
                state.all.retain(|known| known.id != id);
                state.events.push(FrameEvent::Gone(id));
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlShm);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: ignore WlBuffer);
