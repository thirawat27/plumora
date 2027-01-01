//! The text or the files that somebody has copied, here or in another program.

use std::os::fd::{AsFd, BorrowedFd};
use std::path::PathBuf;
use std::time::Instant;

use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Dispatch, QueueHandle};

use crate::carrying::Ways;
use crate::coming::{Coming, Reading};
use crate::contents::{COPIED, Contents, FILES, TEXTS, files_in, picture_in};
use crate::layer::LayerId;

/// A field takes no more, whatever another program sends.
const MOST: u64 = 1 << 20;
/// Nobody copies more files than such a list has.
const MOST_FILES: u64 = 64 << 20;
/// How files come, the best first.
const WAYS: [&str; 2] = [COPIED, FILES];

/// What another program has, and the best way in which it is a text, files and a picture.
#[derive(Debug)]
struct Offer {
    of: WlDataOffer,
    text: Option<usize>,
    files: Option<usize>,
    /// With how good the way is, and the end of its name.
    picture: Option<(usize, String, &'static str)>,
}

#[derive(Debug, Default)]
pub(crate) struct Clipboard {
    manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    /// As long as nobody has copied something else.
    own: Option<(WlDataSource, Contents)>,
    offers: Vec<Offer>,
    chosen: Option<WlDataOffer>,
    /// With the layer that wants it, and the way in which files come.
    coming: Option<(LayerId, Coming, Option<&'static str>)>,
    come: Option<String>,
    files: Option<(Vec<PathBuf>, bool)>,
}

impl Clipboard {
    pub(crate) fn new<S>(list: &GlobalList, seat: Option<&WlSeat>, handle: &QueueHandle<S>) -> Self
    where
        S: Dispatch<WlDataDeviceManager, ()> + Dispatch<WlDataDevice, ()> + 'static,
    {
        let manager: Option<WlDataDeviceManager> = list.bind(handle, 1..=3, ()).ok();
        let device = manager.as_ref().zip(seat).map(|(manager, seat)| manager.get_data_device(seat, handle, ()));
        Self { manager, device, ..Self::default() }
    }

    /// `last` is the number of the last click or key: without one nobody has asked for it.
    pub(crate) fn copy<S>(&mut self, contents: Contents, last: Option<u32>, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlDataSource, ()> + 'static,
    {
        let (Some(manager), Some(device), Some(last)) = (&self.manager, &self.device, last) else { return };
        let source = manager.create_data_source(handle, ());
        contents.ways().for_each(|way| source.offer(way.into()));
        device.set_selection(Some(&source), last);
        if let Some((old, _)) = self.own.replace((source, contents)) {
            old.destroy();
        }
    }

    /// Whether what is copied goes when this program ends.
    pub(crate) fn is_own(&self) -> bool {
        self.own.is_some()
    }

    /// Says whether it is already there. Otherwise it comes later, if there is any.
    pub(crate) fn paste(&mut self, to: LayerId) -> bool {
        if let Some((_, contents)) = &self.own {
            self.come = Some(contents.text());
            return true;
        }
        if let Some(kind) = self.chosen().and_then(|offer| offer.text) {
            self.ask(to, TEXTS[kind], MOST, None);
        }
        false
    }

    /// The same for files.
    pub(crate) fn paste_files(&mut self, to: LayerId) -> bool {
        if let Some((_, contents)) = &self.own {
            let Contents::Files(files, is_cut) = contents else { return false };
            self.files = Some((files.to_vec(), *is_cut));
            return true;
        }
        if let Some(way) = self.chosen().and_then(|offer| offer.files) {
            self.ask(to, WAYS[way], MOST_FILES, Some(WAYS[way]));
        }
        false
    }

    fn chosen(&self) -> Option<&Offer> {
        let chosen = self.chosen.as_ref()?;
        self.offers.iter().find(|offer| offer.of == *chosen)
    }

    fn ask(&mut self, to: LayerId, kind: &str, most: u64, files: Option<&'static str>) {
        if let (Some(offer), Ok((coming, end))) = (&self.chosen, Coming::new(most)) {
            offer.receive(kind.into(), end.as_fd());
            self.coming = Some((to, coming, files));
        }
    }

    /// Files that were cut have gone to their new place, so nobody can have them from the old one again.
    pub(crate) fn clear(&mut self, last: Option<u32>) {
        if let (Some(device), Some(last), Some((source, Contents::Files(_, true)))) = (&self.device, last, &self.own) {
            device.set_selection(None, last);
            source.destroy();
            self.own = None;
        }
    }

    pub(crate) fn has_files(&self) -> bool {
        match &self.own {
            Some((_, contents)) => matches!(contents, Contents::Files(..)),
            None => self.chosen().is_some_and(|offer| offer.files.is_some()),
        }
    }

    /// How this one, which lies over a layer, brings something.
    pub(crate) fn ways_of(&self, offer: &WlDataOffer) -> Ways {
        let known = self.offers.iter().find(|known| known.of == *offer);
        known.map_or_else(Ways::default, |known| Ways {
            has_files: known.files.is_some(),
            text: known.text.map(|way| TEXTS[way]),
            picture: known.picture.as_ref().map(|(_, way, end)| (way.clone(), *end)),
        })
    }

    pub(crate) fn take_files(&mut self) -> Option<(Vec<PathBuf>, bool)> {
        self.files.take()
    }

    pub(crate) fn take(&mut self) -> Option<String> {
        self.come.take()
    }

    /// Has something to read when more of the text has come.
    pub(crate) fn pipe(&self) -> Option<BorrowedFd<'_>> {
        Some(self.coming.as_ref()?.1.pipe())
    }

    pub(crate) fn due(&self) -> Option<Instant> {
        Some(self.coming.as_ref()?.1.due())
    }

    /// Reads what has come, and says for whom it is when that was all, and whether it is files.
    pub(crate) fn read(&mut self, now: Instant) -> Option<(LayerId, bool)> {
        let (to, coming, files) = self.coming.as_mut()?;
        let (to, files, read) = (*to, *files, coming.read(now));
        if read == Reading::Waiting {
            return None;
        }
        self.coming = None;
        let Reading::Done(bytes) = read else { return None };
        match files {
            Some(way) => self.files = Some(files_in(&bytes, way)),
            None => self.come = Some(String::from_utf8_lossy(&bytes).into_owned()),
        }
        Some((to, files.is_some()))
    }

    pub(crate) fn device_told(&mut self, event: wl_data_device::Event) {
        match event {
            wl_data_device::Event::DataOffer { id } => {
                self.offers.push(Offer { of: id, text: None, files: None, picture: None });
            }
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(&mut self.chosen, id) {
                    self.drop_offer(&old);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn offer_told(&mut self, offer: &WlDataOffer, event: wl_data_offer::Event) {
        let wl_data_offer::Event::Offer { mime_type } = event else { return };
        let Some(known) = self.offers.iter_mut().find(|known| known.of == *offer) else { return };
        if let Some((rank, end)) = picture_in(&mime_type)
            && known.picture.as_ref().is_none_or(|(best, ..)| rank < *best)
        {
            known.picture = Some((rank, mime_type.clone(), end));
        }
        for (best, all) in [(&mut known.text, &TEXTS[..]), (&mut known.files, &WAYS)] {
            if let Some(way) = all.iter().position(|way| *way == mime_type) {
                *best = Some(best.map_or(way, |best| best.min(way)));
            }
        }
    }

    /// Whether this is what was copied here.
    pub(crate) fn has(&self, source: &WlDataSource) -> bool {
        self.own.as_ref().is_some_and(|(own, _)| own == source)
    }

    /// With them something can be pulled to other programs.
    pub(crate) fn device(&self) -> Option<(&WlDataDeviceManager, &WlDataDevice)> {
        self.manager.as_ref().zip(self.device.as_ref())
    }

    pub(crate) fn source_told(&mut self, source: &WlDataSource, event: wl_data_source::Event) {
        let Some((_, contents)) = self.own.as_ref().filter(|(own, _)| own == source) else { return };
        match event {
            wl_data_source::Event::Send { mime_type, fd } => contents.send(mime_type, fd),
            wl_data_source::Event::Cancelled => {
                source.destroy();
                self.own = None;
            }
            _ => {}
        }
    }

    /// Somebody else has it now, who gives it back to the window manager.
    pub(crate) fn forget(&mut self, offer: &WlDataOffer) {
        self.offers.retain(|known| known.of != *offer);
    }

    fn drop_offer(&mut self, offer: &WlDataOffer) {
        self.forget(offer);
        offer.destroy();
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;
    use std::time::Instant;

    use super::{Clipboard, MOST, MOST_FILES, WAYS};
    use crate::coming::Coming;
    use crate::layer::LayerId;

    #[test]
    fn a_text_is_for_the_layer_that_wants_it() {
        let (coming, end) = Coming::new(MOST).unwrap();
        let mut clipboard = Clipboard { coming: Some((LayerId::default(), coming, None)), ..Clipboard::default() };
        assert_eq!(clipboard.read(Instant::now()), None);
        File::from(end).write_all("สวัสดี".as_bytes()).unwrap();
        assert_eq!(clipboard.read(Instant::now()), Some((LayerId::default(), false)));
        assert_eq!((clipboard.take().as_deref(), clipboard.take()), (Some("สวัสดี"), None));
        assert!(clipboard.pipe().is_none() && clipboard.due().is_none());
    }

    #[test]
    fn files_say_whether_they_were_cut() {
        let (coming, end) = Coming::new(MOST_FILES).unwrap();
        let coming = Some((LayerId::default(), coming, Some(WAYS[0])));
        let mut clipboard = Clipboard { coming, ..Clipboard::default() };
        File::from(end).write_all(b"cut\nfile:///a").unwrap();
        assert_eq!(clipboard.read(Instant::now()), Some((LayerId::default(), true)));
        assert_eq!((clipboard.take_files(), clipboard.take()), (Some((vec!["/a".into()], true)), None));
    }
}
