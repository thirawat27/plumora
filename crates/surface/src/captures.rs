//! Pictures of windows, for what shows them small. They are made small while they are read: nobody needs the others.

use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Dispatch, QueueHandle, WEnum};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
use wayland_protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1 as Sources;
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1 as Source;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{
    self, ExtImageCopyCaptureFrameV1 as Frame,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::{
    ExtImageCopyCaptureManagerV1 as Copies, Options,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{
    self, ExtImageCopyCaptureSessionV1 as Session,
};

use crate::windows::WindowId;

/// How a window looks now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowPicture {
    pub size: (u32, u32),
    /// How many pixels it has on the screen, before it was made smaller.
    pub whole: (u32, u32),
    /// Row by row: red, green, blue and opacity.
    pub pixels: Vec<u8>,
}

/// No screen is larger.
const LONGEST: u32 = 16384;

#[derive(Debug, Default)]
pub(crate) struct Captures {
    makers: Option<Makers>,
    all: Vec<Watched>,
}

#[derive(Debug)]
struct Makers {
    sources: Sources,
    copies: Copies,
    shm: WlShm,
}

#[derive(Debug)]
struct Watched {
    window: WindowId,
    session: Session,
    /// Somebody shows it as large as this, in pixels.
    shown: (u32, u32),
    size: (u32, u32),
    format: Option<Format>,
    memory: Option<Memory>,
    frame: Option<Frame>,
    /// Somebody waits for the next one.
    wanted: bool,
    picture: Option<WindowPicture>,
}

/// Where the window manager puts the pixels.
#[derive(Debug)]
pub(crate) struct Memory {
    file: File,
    buffer: WlBuffer,
    size: (u32, u32),
    format: Format,
}

/// What the parts of a picture have to tell to.
pub(crate) trait Hears:
    Dispatch<Sources, ()>
    + Dispatch<Source, ()>
    + Dispatch<Copies, ()>
    + Dispatch<Session, WindowId>
    + Dispatch<Frame, WindowId>
    + Dispatch<WlShm, ()>
    + Dispatch<WlShmPool, ()>
    + Dispatch<WlBuffer, ()>
    + 'static
{
}

impl Captures {
    /// Without them the window manager gives no pictures, and there are none.
    pub(crate) fn follow<S: Hears>(&mut self, list: &GlobalList, handle: &QueueHandle<S>) {
        let bind = || {
            let sources = list.bind(handle, 1..=1, ()).ok()?;
            Some(Makers {
                sources,
                copies: list.bind(handle, 1..=1, ()).ok()?,
                shm: list.bind(handle, 1..=1, ()).ok()?,
            })
        };
        self.makers = self.makers.take().or_else(bind);
    }

    /// `shown` is how large somebody shows it.
    pub(crate) fn watch<S: Hears>(
        &mut self,
        window: WindowId,
        listed: &ExtForeignToplevelHandleV1,
        shown: (u32, u32),
        handle: &QueueHandle<S>,
    ) {
        if let Some(known) = self.all.iter_mut().find(|it| it.window == window) {
            known.shown = shown;
            return;
        }
        let Some(makers) = &self.makers else { return };
        let source = makers.sources.create_source(listed, handle, ());
        let session = makers.copies.create_session(&source, Options::empty(), handle, window);
        source.destroy();
        let (size, format, memory, frame, picture) = ((0, 0), None, None, None, None);
        self.all.push(Watched { window, session, shown, size, format, memory, frame, wanted: true, picture });
    }

    /// Only these are still wanted.
    pub(crate) fn keep(&mut self, windows: &[WindowId]) {
        self.all.retain(|it| windows.contains(&it.window));
    }

    pub(crate) fn picture(&self, window: WindowId) -> Option<&WindowPicture> {
        self.all.iter().find(|it| it.window == window)?.picture.as_ref()
    }

    /// The next one comes as soon as the window looks different.
    pub(crate) fn go_on<S: Hears>(&mut self, window: WindowId, handle: &QueueHandle<S>) {
        if let Some(known) = self.all.iter_mut().find(|it| it.window == window && it.frame.is_none()) {
            known.wanted = true;
            known.take(handle);
        }
    }

    pub(crate) fn told<S: Hears>(
        &mut self,
        session: &Session,
        event: ext_image_copy_capture_session_v1::Event,
        handle: &QueueHandle<S>,
    ) {
        use ext_image_copy_capture_session_v1::Event;
        let Some(place) = self.all.iter().position(|it| it.session == *session) else { return };
        let known = &mut self.all[place];
        match event {
            Event::BufferSize { width, height } => (known.size, known.format) = ((width, height), None),
            Event::ShmFormat { format: WEnum::Value(format) }
                if known.format.is_none() && Order::of(format).is_some() =>
            {
                known.format = Some(format);
            }
            Event::Done => {
                // One that is under way would have the size from before.
                known.wanted |= known.frame.take().inspect(Frame::destroy).is_some();
                let shm = self.makers.as_ref().map(|makers| &makers.shm);
                known.memory =
                    shm.zip(known.format).and_then(|(shm, format)| Memory::new(shm, known.size, format, handle));
                known.take(handle);
            }
            Event::Stopped => drop(self.all.remove(place)),
            _ => {}
        }
    }

    /// Says whether there is a new picture.
    pub(crate) fn told_frame(&mut self, frame: &Frame, event: &ext_image_copy_capture_frame_v1::Event) -> bool {
        use ext_image_copy_capture_frame_v1::Event;
        let Some(known) = self.all.iter_mut().find(|it| it.frame.as_ref() == Some(frame)) else { return false };
        let is_ready = matches!(event, Event::Ready);
        if is_ready || matches!(event, Event::Failed { .. }) {
            known.frame.take().iter().for_each(Frame::destroy);
        }
        let picture = known.memory.as_ref().filter(|_| is_ready).and_then(|memory| memory.read(known.shown).ok());
        let is_new = picture.is_some();
        known.picture = picture.or(known.picture.take());
        is_new
    }
}

impl Watched {
    fn take<S: Hears>(&mut self, handle: &QueueHandle<S>) {
        let Some(memory) = self.memory.as_ref().filter(|_| self.wanted && self.frame.is_none()) else { return };
        (self.frame, self.wanted) = (Some(memory.take(&self.session, self.window, handle)), false);
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.frame.iter().for_each(Frame::destroy);
        self.session.destroy();
    }
}

impl Memory {
    pub(crate) fn new<S>(shm: &WlShm, size: (u32, u32), format: Format, handle: &QueueHandle<S>) -> Option<Self>
    where
        S: Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
    {
        let (width, height) = size;
        if width.min(height) == 0 || width.max(height) > LONGEST {
            return None;
        }
        let file = memfd_create("window", MemfdFlags::CLOEXEC).ok()?;
        ftruncate(&file, u64::from(width) * u64::from(height) * 4).ok()?;
        Self::of(file.into(), shm, size, format, handle)
    }

    /// In a file that somebody else has made, which has to be long enough.
    pub(crate) fn of<S>(
        file: File,
        shm: &WlShm,
        size: (u32, u32),
        format: Format,
        handle: &QueueHandle<S>,
    ) -> Option<Self>
    where
        S: Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
    {
        let (width, height) = size;
        let bytes = i32::try_from(u64::from(width) * u64::from(height) * 4).ok()?;
        let pool = shm.create_pool(file.as_fd(), bytes, handle, ());
        let (across, down) = (width.cast_signed(), height.cast_signed());
        let buffer = pool.create_buffer(0, across, down, across * 4, format, handle, ());
        pool.destroy();
        Some(Self { file, buffer, size, format })
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.size
    }

    pub(crate) fn buffer(&self) -> &WlBuffer {
        &self.buffer
    }

    pub(crate) fn file(&self) -> &File {
        &self.file
    }

    /// As the window manager has drawn them.
    pub(crate) fn bytes(&self) -> std::io::Result<Vec<u8>> {
        let mut all = vec![0; self.size.0 as usize * self.size.1 as usize * 4];
        self.file.read_exact_at(&mut all, 0)?;
        Ok(all)
    }

    /// Asks for a picture in it.
    pub(crate) fn take<S, U>(&self, session: &Session, name: U, handle: &QueueHandle<S>) -> Frame
    where
        S: Dispatch<Frame, U> + 'static,
        U: Send + Sync + 'static,
    {
        let frame = session.create_frame(handle, name);
        frame.attach_buffer(&self.buffer);
        frame.damage_buffer(0, 0, self.size.0.cast_signed(), self.size.1.cast_signed());
        frame.capture();
        frame
    }

    pub(crate) fn read(&self, shown: (u32, u32)) -> std::io::Result<WindowPicture> {
        let part = parts(self.size, shown);
        let row = self.size.0 as usize * 4;
        let mut rows = vec![0; row * part];
        let size = (self.size.0 / part as u32, self.size.1 / part as u32);
        let mut pixels = Vec::with_capacity(size.0 as usize * size.1 as usize * 4);
        let (order, step) = (Order::of(self.format).unwrap_or_default(), rows.len() as u64);
        for at in 0..u64::from(size.1) {
            self.file.read_exact_at(&mut rows, at * step)?;
            pixels.extend((0..size.0 as usize).flat_map(|across| order.middle(&rows, row, across, part)));
        }
        Ok(WindowPicture { size, whole: self.size, pixels })
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

/// How many pixels in a row become one, so that what is left is not smaller than it is shown.
fn parts(size: (u32, u32), shown: (u32, u32)) -> usize {
    (size.0 / shown.0.max(1)).min(size.1 / shown.1.max(1)).max(1) as usize
}

/// How the colors of a pixel follow each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Order {
    blue_first: bool,
    has_opacity: bool,
}

impl Order {
    pub(crate) fn of(format: Format) -> Option<Self> {
        let (blue_first, has_opacity) = match format {
            Format::Argb8888 => (true, true),
            Format::Xrgb8888 => (true, false),
            Format::Abgr8888 => (false, true),
            Format::Xbgr8888 => (false, false),
            _ => return None,
        };
        Some(Self { blue_first, has_opacity })
    }

    /// The middle of a square of pixels. `rows` has as many rows as it is high, each of them `row` bytes long.
    fn middle(self, rows: &[u8], row: usize, across: usize, part: usize) -> [u8; 4] {
        let mut sums = [0u32; 4];
        for line in rows.chunks_exact(row) {
            for pixel in line[across * part * 4..][..part * 4].as_chunks::<4>().0 {
                sums.iter_mut().zip(pixel).for_each(|(sum, value)| *sum += u32::from(*value));
            }
        }
        if self.blue_first {
            sums.swap(0, 2);
        }
        let count = (part * part) as u32;
        let opacity = if self.has_opacity { sums[3] } else { count * 255 };
        // The colors are multiplied with the opacity.
        let color = |sum: u32| (sum * 255 + opacity / 2).checked_div(opacity).unwrap_or(0).min(255) as u8;
        [color(sums[0]), color(sums[1]), color(sums[2]), ((opacity + count / 2) / count) as u8]
    }
}

#[cfg(test)]
mod tests {
    use wayland_client::protocol::wl_shm::Format;

    use super::{Order, parts};

    #[test]
    fn a_picture_is_never_smaller_than_it_is_shown() {
        assert_eq!(parts((1920, 1080), (240, 150)), 7);
        assert_eq!(parts((200, 100), (240, 150)), 1);
        assert_eq!(parts((1920, 100), (240, 100)), 1);
        assert_eq!(parts((10, 10), (0, 0)), 10);
    }

    #[test]
    fn colors_come_in_their_order_and_without_the_opacity() {
        let order = |format| Order::of(format).unwrap();
        assert_eq!(order(Format::Argb8888).middle(&[10, 20, 30, 255], 4, 0, 1), [30, 20, 10, 255]);
        assert_eq!(order(Format::Xbgr8888).middle(&[10, 20, 30, 0], 4, 0, 1), [10, 20, 30, 255]);
        // Half of it is nothing, and the rest is still white.
        let rows = [255, 255, 255, 255, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0];
        assert_eq!(order(Format::Argb8888).middle(&rows, 8, 0, 2), [255, 255, 255, 128]);
        assert_eq!(order(Format::Argb8888).middle(&[0; 4], 4, 0, 1), [0; 4]);
        assert_eq!(Order::of(Format::Rgb565), None);
    }
}
