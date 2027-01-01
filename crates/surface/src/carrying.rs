//! Files that somebody pulls from a layer to somewhere else, with the pointer or with a finger, and what comes from others.

use std::collections::HashSet;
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
use crate::contents::{Contents, FILES, Thing, files_in};
use crate::globals::Globals;
use crate::layer::LayerId;

/// Files on their way.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    pub files: Vec<PathBuf>,
    /// What a program gets that wants no files.
    pub thing: Option<Thing>,
    /// Whoever takes them only copies them.
    pub stays: bool,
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
    /// In place of files, only for a layer that [takes everything](crate::Client::take_everything).
    pub thing: Option<Thing>,
    /// Where that was, in points.
    pub at: (f32, f32),
    /// They should go from where they are, and not only be copied.
    pub moves: bool,
}

/// Nobody carries more files than such a list has.
const MOST: u64 = 64 << 20;

/// What another program still has to send, and in which way it does.
#[derive(Debug)]
struct Names {
    to: LayerId,
    way: Chosen,
    coming: Coming,
    offer: WlDataOffer,
    at: (f32, f32),
    moves: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Carrying {
    /// Whether it takes files from other programs as well.
    pub(crate) takes: bool,
    /// These take texts and pictures too, and only copies of everything.
    pub(crate) greedy: HashSet<LayerId>,
    names: Option<Names>,
    brought: Option<Brought>,
    /// What the window manager has chosen for those that are over a layer.
    moves: bool,
    memory: Option<WlShm>,
    now: Option<Way>,
    over: Option<Over>,
    /// What nobody here takes. Without its offer the window manager would end the whole way, so it stays until it leaves.
    passes: Option<WlDataOffer>,
}

#[derive(Debug)]
struct Over {
    layer: LayerId,
    at: (f32, f32),
    offer: Option<WlDataOffer>,
    way: Chosen,
}

/// The ways in which another program brings something, as far as somebody here knows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ways {
    pub(crate) has_files: bool,
    pub(crate) text: Option<&'static str>,
    /// With the end of the name for its file.
    pub(crate) picture: Option<(String, &'static str)>,
}

/// One of them, and for a picture that end as well.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Chosen {
    way: String,
    picture: Option<&'static str>,
}

impl Chosen {
    fn plain(way: &str) -> Self {
        Self { way: way.into(), picture: None }
    }
}

impl Ways {
    /// Programs that show a picture often name its address as well, and files often come with their names as a text.
    fn best(self, takes_everything: bool) -> Option<Chosen> {
        if let Some((way, end)) = self.picture.filter(|_| takes_everything) {
            return Some(Chosen { way, picture: Some(end) });
        }
        let text = self.text.filter(|_| takes_everything);
        self.has_files.then_some(FILES).or(text).map(Chosen::plain)
    }
}

/// Files and a thing, out of what has come in this way.
fn sorted(bytes: Vec<u8>, chosen: &Chosen, takes_everything: bool) -> (Vec<PathBuf>, Option<Thing>) {
    if let Some(end) = chosen.picture {
        return (Vec::new(), (!bytes.is_empty()).then(|| Thing::Picture(bytes.into(), end)));
    }
    let files = if chosen.way == FILES { files_in(&bytes, FILES).0 } else { Vec::new() };
    // Addresses of pages come in the same way as files.
    let text = (files.is_empty() && takes_everything).then(|| String::from_utf8_lossy(&bytes).trim().to_string());
    (files, text.filter(|text| !text.is_empty()).map(|text| Thing::Text(text.into())))
}

#[derive(Debug)]
struct Way {
    source: WlDataSource,
    contents: Contents,
    stays: bool,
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
        let contents = match carried.thing {
            Some(thing) => Contents::Thing(thing, carried.files.into()),
            None => Contents::Files(carried.files.into(), false),
        };
        let source = manager.create_data_source(handle, ());
        contents.ways().for_each(|way| source.offer(way.into()));
        if source.version() >= 3 {
            // Whoever takes them says which, and does it.
            source.set_actions(if carried.stays { DndAction::Copy } else { DndAction::Copy | DndAction::Move });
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
        if let Some(old) = self.now.replace(Way { source, contents, stays: carried.stays, from, icon }) {
            old.source.destroy();
        }
    }

    /// Whether this is what lies over a layer now.
    pub(crate) fn holds(&self, offer: &WlDataOffer) -> bool {
        let over = self.over.as_ref().and_then(|over| over.offer.as_ref());
        [over, self.passes.as_ref()].contains(&Some(offer))
    }

    /// `layer_of` knows to which layer a surface belongs, and `ways_of` how another program brings something.
    pub(crate) fn device_told(
        &mut self,
        event: &wl_data_device::Event,
        ways_of: impl Fn(&WlDataOffer) -> Ways,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, CarryEvent)> {
        let is_end = matches!(
            event,
            wl_data_device::Event::Enter { .. } | wl_data_device::Event::Leave | wl_data_device::Event::Drop
        );
        if let Some(offer) = self.passes.take_if(|_| is_end) {
            offer.destroy();
        }
        match event {
            wl_data_device::Event::Enter { serial, surface, x, y, id } => {
                let layer = layer_of(surface);
                let is_greedy = layer.is_some_and(|layer| self.greedy.contains(&layer));
                let own = self.now.as_ref().map(|_| Chosen::plain(FILES));
                let others = || ways_of(id.as_ref()?).best(is_greedy).filter(|_| self.takes || is_greedy);
                let way = own.or_else(others).filter(|_| layer.is_some());
                self.moves = false;
                if let Some(offer) = id {
                    offer.accept(*serial, way.as_ref().map(|chosen| chosen.way.clone()));
                    if way.is_some() && offer.version() >= 3 {
                        let stays = self.now.as_ref().is_some_and(|way| way.stays);
                        let (can, best) = match self.now {
                            _ if is_greedy || stays => (DndAction::Copy, DndAction::Copy),
                            Some(_) => (DndAction::Move, DndAction::Move),
                            None => (DndAction::Copy | DndAction::Move, DndAction::Move),
                        };
                        offer.set_actions(can, best);
                    }
                }
                let at = (*x as f32, *y as f32);
                let Some((layer, way)) = layer.zip(way) else {
                    self.passes.clone_from(id);
                    return None;
                };
                self.over = Some(Over { layer, at, offer: id.clone(), way });
                Some((layer, CarryEvent::Over(at.0, at.1)))
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                let over = self.over.as_mut()?;
                over.at = (*x as f32, *y as f32);
                Some((over.layer, CarryEvent::Over(over.at.0, over.at.1)))
            }
            wl_data_device::Event::Leave => {
                let Over { layer, offer, .. } = self.over.take()?;
                offer.inspect(WlDataOffer::destroy);
                Some((layer, CarryEvent::Left))
            }
            wl_data_device::Event::Drop => {
                let Over { layer, at: (x, y), offer, way } = self.over.take()?;
                if let (None, Some(offer)) = (&self.now, &offer) {
                    let (coming, end) = Coming::new(MOST).ok()?;
                    offer.receive(way.way.clone(), end.as_fd());
                    let (offer, moves) = (offer.clone(), self.moves);
                    self.names = Some(Names { to: layer, way, coming, offer, at: (x, y), moves });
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
        let Names { to, way, offer, at, moves, .. } = self.names.take()?;
        let is_done = matches!(read, Reading::Done(_));
        if let Reading::Done(bytes) = read {
            let (files, thing) = sorted(bytes, &way, self.greedy.contains(&to));
            self.brought = Some(Brought { files, thing, at, moves });
            if offer.version() >= 3 {
                offer.finish();
            }
        }
        offer.destroy();
        is_done.then_some(to)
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
    use super::{Chosen, Ways, mixed, sorted};
    use crate::contents::{FILES, Thing};

    #[test]
    fn the_best_way_is_chosen() {
        let picture = Some(("image/png".to_string(), "png"));
        let all = Ways { has_files: true, text: Some("text/plain"), picture };
        let best = |ways: &Ways, everything| ways.clone().best(everything).map(|chosen| (chosen.way, chosen.picture));
        let is = |way: &str, end| Some((way.to_string(), end));
        assert_eq!((best(&all, false), best(&all, true)), (is(FILES, None), is("image/png", Some("png"))));
        let without = Ways { picture: None, ..all };
        assert_eq!((best(&without, false), best(&without, true)), (is(FILES, None), is(FILES, None)));
        let only = Ways { has_files: false, ..without };
        assert_eq!((best(&only, false), best(&only, true)), (None, is("text/plain", None)));
    }

    #[test]
    fn files_texts_and_pictures_are_told_apart() {
        let (files, text) = (&Chosen::plain(FILES), &Chosen::plain("text/plain"));
        assert_eq!(sorted(b"file:///a\r\n".to_vec(), files, true), (vec!["/a".into()], None));
        let page = b"https://a.b/c\r\n".to_vec();
        assert_eq!(sorted(page.clone(), files, true).1, Some(Thing::Text("https://a.b/c".into())));
        assert_eq!(sorted(page, files, false), (Vec::new(), None));
        assert_eq!(sorted(b" \n".to_vec(), text, true), (Vec::new(), None));
        let picture = &Chosen { way: "image/jpeg".into(), picture: Some("jpg") };
        assert_eq!(sorted(vec![7], picture, true).1, Some(Thing::Picture([7].into(), "jpg")));
        assert_eq!(sorted(Vec::new(), picture, true).1, None);
    }

    #[test]
    fn colors_are_mixed_with_their_opacity() {
        assert_eq!(
            mixed(&[255, 100, 0, 255, 200, 100, 50, 128, 9, 9, 9, 0]),
            [0, 100, 255, 255, 25, 50, 100, 128, 0, 0, 0, 0]
        );
    }
}
