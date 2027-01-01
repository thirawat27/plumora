//! Files that somebody pulls from a layer to somewhere else, with the pointer or with a finger.

use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::path::PathBuf;
use std::time::Instant;

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

use crate::coming::{Coming, Reading};
use crate::contents::{Contents, FILES, files_in};
use crate::globals::Globals;
use crate::layer::LayerId;

/// Files on their way.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    pub files: Vec<PathBuf>,
    /// What is seen of them.
    pub picture: CarriedPicture,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CarriedPicture {
    /// In pixels, and in points.
    pub size: (u32, u32),
    pub points: (u32, u32),
    /// Red, green, blue and opacity, one line after the other.
    pub pixels: Vec<u8>,
    /// Which point of it lies below the pointer.
    pub held: (i32, i32),
}

/// What becomes of them. Places are in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CarryEvent {
    /// They are over a layer of this program.
    Over(f32, f32),
    /// Somebody has let go there.
    Dropped(f32, f32),
    /// They are somewhere else.
    Left,
    /// Somebody has let go, wherever that was. It goes to the layer from which they came.
    Ended,
}

/// Files of another program that somebody has let go over a layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Brought {
    pub files: Vec<PathBuf>,
    /// Where that was, in points.
    pub at: (f32, f32),
    /// They should go from where they are, and not only be copied.
    pub moves: bool,
}

/// Nobody carries more files than such a list has.
const MOST: u64 = 64 << 20;

/// Files that another program still has to name.
#[derive(Debug)]
struct Names {
    to: LayerId,
    coming: Coming,
    offer: WlDataOffer,
    at: (f32, f32),
    moves: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Carrying {
    /// Whether it takes files from other programs as well.
    pub(crate) takes: bool,
    names: Option<Names>,
    brought: Option<Brought>,
    /// What the window manager has chosen for those that are over a layer.
    moves: bool,
    memory: Option<WlShm>,
    now: Option<Way>,
    /// The layer below them.
    over: Option<(LayerId, (f32, f32), Option<WlDataOffer>)>,
}

#[derive(Debug)]
struct Way {
    source: WlDataSource,
    contents: Contents,
    from: LayerId,
    icon: Option<Icon>,
}

#[derive(Debug)]
struct Icon {
    surface: WlSurface,
    view: WpViewport,
    buffer: WlBuffer,
}

impl Drop for Icon {
    fn drop(&mut self) {
        self.view.destroy();
        self.surface.destroy();
        self.buffer.destroy();
    }
}

impl Carrying {
    pub(crate) fn new<S>(list: &GlobalList, handle: &QueueHandle<S>) -> Self
    where
        S: Dispatch<WlShm, ()> + 'static,
    {
        Self { memory: list.bind(handle, 1..=1, ()).ok(), ..Self::default() }
    }

    /// `press` is the number of the button or finger that went down, and is still down.
    pub(crate) fn begin<S>(
        &mut self,
        (manager, device): (&WlDataDeviceManager, &WlDataDevice),
        globals: &Globals,
        (from, surface, press): (LayerId, &WlSurface, u32),
        carried: Carried,
        handle: &QueueHandle<S>,
    ) where
        S: Dispatch<WlDataSource, ()>
            + Dispatch<WlSurface, ()>
            + Dispatch<WpViewport, ()>
            + Dispatch<WlShmPool, ()>
            + Dispatch<WlBuffer, ()>
            + 'static,
    {
        let contents = Contents::Files(carried.files.into(), false);
        let source = manager.create_data_source(handle, ());
        contents.ways().for_each(|way| source.offer(way.into()));
        if source.version() >= 3 {
            // Whoever takes them says which, and does it.
            source.set_actions(DndAction::Copy | DndAction::Move);
        }
        let icon = self.memory.as_ref().and_then(|memory| icon(memory, globals, &carried.picture, handle).ok());
        device.start_drag(Some(&source), surface, icon.as_ref().map(|icon| &icon.surface), press);
        if let Some(Icon { surface, view, buffer }) = &icon {
            // It only counts once the surface is an icon.
            let (x, y) = carried.picture.held;
            let is_new = surface.version() >= 5;
            if is_new {
                surface.offset(-x, -y);
            }
            surface.attach(Some(buffer), if is_new { 0 } else { -x }, if is_new { 0 } else { -y });
            let (width, height) = carried.picture.points;
            view.set_destination(width.max(1).cast_signed(), height.max(1).cast_signed());
            surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
            surface.commit();
        }
        if let Some(old) = self.now.replace(Way { source, contents, from, icon }) {
            old.source.destroy();
        }
    }

    /// Whether this is what lies over a layer now.
    pub(crate) fn holds(&self, offer: &WlDataOffer) -> bool {
        self.over.as_ref().is_some_and(|(_, _, known)| known.as_ref() == Some(offer))
    }

    /// `layer_of` knows to which layer a surface belongs, and `has_files` whether another program brings any.
    pub(crate) fn device_told(
        &mut self,
        event: &wl_data_device::Event,
        has_files: impl Fn(&WlDataOffer) -> bool,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, CarryEvent)> {
        match event {
            wl_data_device::Event::Enter { serial, surface, x, y, id } => {
                let others = || self.takes && id.as_ref().is_some_and(&has_files);
                let layer = layer_of(surface).filter(|_| self.now.is_some() || others());
                self.moves = false;
                if let Some(offer) = id {
                    offer.accept(*serial, layer.map(|_| FILES.into()));
                    if layer.is_some() && offer.version() >= 3 {
                        let can = if self.now.is_some() { DndAction::Move } else { DndAction::Copy | DndAction::Move };
                        offer.set_actions(can, DndAction::Move);
                    }
                }
                let at = (*x as f32, *y as f32);
                self.over = Some((layer?, at, id.clone()));
                Some((layer?, CarryEvent::Over(at.0, at.1)))
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                let (layer, at, _) = self.over.as_mut()?;
                *at = (*x as f32, *y as f32);
                Some((*layer, CarryEvent::Over(at.0, at.1)))
            }
            wl_data_device::Event::Leave => {
                let (layer, _, offer) = self.over.take()?;
                offer.inspect(WlDataOffer::destroy);
                Some((layer, CarryEvent::Left))
            }
            wl_data_device::Event::Drop => {
                let (layer, (x, y), offer) = self.over.take()?;
                if let (None, Some(offer)) = (&self.now, &offer) {
                    let (coming, end) = Coming::new(MOST).ok()?;
                    offer.receive(FILES.into(), end.as_fd());
                    let (offer, moves) = (offer.clone(), self.moves);
                    self.names = Some(Names { to: layer, coming, offer, at: (x, y), moves });
                    return Some((layer, CarryEvent::Left));
                }
                if let Some(offer) = offer {
                    if offer.version() >= 3 {
                        offer.finish();
                    }
                    offer.destroy();
                }
                Some((layer, CarryEvent::Dropped(x, y)))
            }
            _ => None,
        }
    }

    /// About what lies over a layer.
    pub(crate) fn offer_told(&mut self, offer: &WlDataOffer, event: &wl_data_offer::Event) {
        if let wl_data_offer::Event::Action { dnd_action } = event
            && self.holds(offer)
        {
            self.moves = dnd_action.into_result().is_ok_and(|action| action == DndAction::Move);
        }
    }

    /// Has something to read when more names have come.
    pub(crate) fn pipe(&self) -> Option<BorrowedFd<'_>> {
        Some(self.names.as_ref()?.coming.pipe())
    }

    pub(crate) fn due(&self) -> Option<Instant> {
        Some(self.names.as_ref()?.coming.due())
    }

    /// Reads them, and says for whom they are when that was all.
    pub(crate) fn read(&mut self, now: Instant) -> Option<LayerId> {
        let read = self.names.as_mut()?.coming.read(now);
        if read == Reading::Waiting {
            return None;
        }
        let Names { to, offer, at, moves, .. } = self.names.take()?;
        if let Reading::Done(bytes) = &read {
            let (files, _) = files_in(bytes, FILES);
            self.brought = Some(Brought { files, at, moves });
            if offer.version() >= 3 {
                offer.finish();
            }
        }
        offer.destroy();
        matches!(read, Reading::Done(_)).then_some(to)
    }

    pub(crate) fn take(&mut self) -> Option<Brought> {
        self.brought.take()
    }

    /// Of the files that are on their way. Nothing if this source is something else.
    pub(crate) fn source_told(&mut self, source: &WlDataSource, event: wl_data_source::Event) -> Option<LayerId> {
        let way = self.now.as_mut().filter(|way| way.source == *source)?;
        match event {
            wl_data_source::Event::Send { mime_type, fd } => way.contents.send(mime_type, fd),
            // The other program may still ask for them.
            wl_data_source::Event::DndDropPerformed => {
                way.icon = None;
                return Some(way.from);
            }
            wl_data_source::Event::Cancelled | wl_data_source::Event::DndFinished => {
                source.destroy();
                return self.now.take().map(|way| way.from);
            }
            _ => {}
        }
        None
    }
}

fn icon<S>(memory: &WlShm, globals: &Globals, picture: &CarriedPicture, handle: &QueueHandle<S>) -> io::Result<Icon>
where
    S: Dispatch<WlSurface, ()> + Dispatch<WpViewport, ()> + Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
{
    let (width, height) = picture.size;
    let long = u64::from(width) * u64::from(height) * 4;
    let size = i32::try_from(long).ok().filter(|_| long > 0 && picture.pixels.len() as u64 == long);
    let size = size.ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = File::from(memfd_create("carried", MemfdFlags::CLOEXEC)?);
    file.write_all(&mixed(&picture.pixels))?;
    let pool = memory.create_pool(file.as_fd(), size, handle, ());
    let (width, height) = (width.cast_signed(), height.cast_signed());
    let buffer = pool.create_buffer(0, width, height, width * 4, Format::Argb8888, handle, ());
    pool.destroy();
    let compositor: &WlCompositor = &globals.compositor;
    let surface = compositor.create_surface(handle, ());
    let view = globals.viewports.get_viewport(&surface, handle, ());
    Ok(Icon { surface, view, buffer })
}

/// As Wayland wants them: blue first, and each color already mixed with its opacity.
fn mixed(pixels: &[u8]) -> Vec<u8> {
    let part = |color: u8, clear: u8| ((u16::from(color) * u16::from(clear) + 127) / 255) as u8;
    let one =
        |[red, green, blue, clear]: &[u8; 4]| [part(*blue, *clear), part(*green, *clear), part(*red, *clear), *clear];
    pixels.as_chunks::<4>().0.iter().flat_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::mixed;

    #[test]
    fn colors_are_mixed_with_their_opacity() {
        assert_eq!(
            mixed(&[255, 100, 0, 255, 200, 100, 50, 128, 9, 9, 9, 0]),
            [0, 100, 255, 255, 25, 50, 100, 128, 0, 0, 0, 0]
        );
    }
}
