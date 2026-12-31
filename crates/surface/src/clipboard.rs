//! The text that somebody has copied, here or in another program.

use std::os::fd::{AsFd, BorrowedFd};
use std::time::Instant;

use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Dispatch, QueueHandle};

use crate::coming::{Coming, Reading};
use crate::contents::{Contents, TEXTS};
use crate::layer::LayerId;

/// A field takes no more, whatever another program sends.
const MOST: u64 = 1 << 20;

#[derive(Debug, Default)]
pub(crate) struct Clipboard {
    manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    /// As long as nobody has copied something else.
    own: Option<(WlDataSource, Contents)>,
    /// With each, the best way in which it is a text.
    offers: Vec<(WlDataOffer, Option<usize>)>,
    chosen: Option<WlDataOffer>,
    /// With the layer that wants it.
    coming: Option<(LayerId, Coming)>,
    come: Option<String>,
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
        let kind = |offer: &&WlDataOffer| self.offers.iter().find(|(known, _)| known == *offer)?.1;
        let Some((offer, kind)) = self.chosen.as_ref().and_then(|offer| Some((offer, kind(&offer)?))) else {
            return false;
        };
        if let Ok((coming, end)) = Coming::new(MOST) {
            offer.receive(TEXTS[kind].into(), end.as_fd());
            self.coming = Some((to, coming));
        }
        false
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

    /// Reads what has come, and says for whom it is when that was all.
    pub(crate) fn read(&mut self, now: Instant) -> Option<LayerId> {
        let (to, coming) = self.coming.as_mut()?;
        let (to, read) = (*to, coming.read(now));
        if read == Reading::Waiting {
            return None;
        }
        self.coming = None;
        let Reading::Done(bytes) = read else { return None };
        self.come = Some(String::from_utf8_lossy(&bytes).into_owned());
        Some(to)
    }

    pub(crate) fn device_told(&mut self, event: wl_data_device::Event) {
        match event {
            wl_data_device::Event::DataOffer { id } => self.offers.push((id, None)),
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(&mut self.chosen, id) {
                    self.drop_offer(&old);
                }
            }
            // Nothing from other programs can be dropped here.
            wl_data_device::Event::Enter { id: Some(offer), .. } => self.drop_offer(&offer),
            _ => {}
        }
    }

    pub(crate) fn offer_told(&mut self, offer: &WlDataOffer, event: wl_data_offer::Event) {
        if let wl_data_offer::Event::Offer { mime_type } = event
            && let Some(kind) = TEXTS.iter().position(|kind| *kind == mime_type)
            && let Some((_, best)) = self.offers.iter_mut().find(|(known, _)| known == offer)
        {
            *best = Some(best.map_or(kind, |best| best.min(kind)));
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
        self.offers.retain(|(known, _)| known != offer);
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

    use super::{Clipboard, MOST};
    use crate::coming::Coming;
    use crate::layer::LayerId;

    #[test]
    fn a_text_is_for_the_layer_that_wants_it() {
        let (coming, end) = Coming::new(MOST).unwrap();
        let mut clipboard = Clipboard { coming: Some((LayerId::default(), coming)), ..Clipboard::default() };
        assert_eq!(clipboard.read(Instant::now()), None);
        File::from(end).write_all("สวัสดี".as_bytes()).unwrap();
        assert_eq!(clipboard.read(Instant::now()), Some(LayerId::default()));
        assert_eq!((clipboard.take().as_deref(), clipboard.take()), (Some("สวัสดี"), None));
        assert!(clipboard.pipe().is_none() && clipboard.due().is_none());
    }
}
