//! The text that somebody has copied, here or in another program.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use rustix::io::ioctl_fionbio;
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Dispatch, QueueHandle};

use crate::layer::LayerId;

/// How programs call a text, with the best first. The others are from programs for X11.
const TEXTS: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
/// A field takes no more, whatever another program sends.
const MOST: u64 = 1 << 20;
/// For another program to send all of it.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub(crate) struct Clipboard {
    manager: Option<WlDataDeviceManager>,
    device: Option<WlDataDevice>,
    /// As long as nobody has copied something else.
    own: Option<(WlDataSource, Arc<str>)>,
    /// With each, the best way in which it is a text.
    offers: Vec<(WlDataOffer, Option<usize>)>,
    chosen: Option<WlDataOffer>,
    coming: Option<Coming>,
    come: Option<String>,
}

#[derive(Debug)]
struct Coming {
    to: LayerId,
    pipe: File,
    bytes: Vec<u8>,
    until: Instant,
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
    pub(crate) fn copy<S>(&mut self, text: &str, last: Option<u32>, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlDataSource, ()> + 'static,
    {
        let (Some(manager), Some(device), Some(last)) = (&self.manager, &self.device, last) else { return };
        let source = manager.create_data_source(handle, ());
        TEXTS.iter().for_each(|kind| source.offer((*kind).into()));
        device.set_selection(Some(&source), last);
        if let Some((old, _)) = self.own.replace((source, text.into())) {
            old.destroy();
        }
    }

    /// Whether what is copied goes when this program ends.
    pub(crate) fn is_own(&self) -> bool {
        self.own.is_some()
    }

    /// Says whether it is already there. Otherwise it comes later, if there is any.
    pub(crate) fn paste(&mut self, to: LayerId) -> bool {
        if let Some((_, text)) = &self.own {
            self.come = Some(text.to_string());
            return true;
        }
        let kind = |offer: &&WlDataOffer| self.offers.iter().find(|(known, _)| known == *offer)?.1;
        let Some((offer, kind)) = self.chosen.as_ref().and_then(|offer| Some((offer, kind(&offer)?))) else {
            return false;
        };
        if let Ok((pipe, end)) = io::pipe()
            && ioctl_fionbio(&pipe, true).is_ok()
        {
            offer.receive(TEXTS[kind].into(), end.as_fd());
            let until = Instant::now() + PATIENCE;
            self.coming = Some(Coming { to, pipe: OwnedFd::from(pipe).into(), bytes: Vec::new(), until });
        }
        false
    }

    pub(crate) fn take(&mut self) -> Option<String> {
        self.come.take()
    }

    /// Has something to read when more of the text has come.
    pub(crate) fn pipe(&self) -> Option<BorrowedFd<'_>> {
        Some(self.coming.as_ref()?.pipe.as_fd())
    }

    pub(crate) fn due(&self) -> Option<Instant> {
        Some(self.coming.as_ref()?.until)
    }

    /// Reads what has come, and says for whom it is when that was all.
    pub(crate) fn read(&mut self, now: Instant) -> Option<LayerId> {
        let coming = self.coming.as_mut()?;
        let left = MOST.saturating_sub(coming.bytes.len() as u64);
        match (&coming.pipe).take(left).read_to_end(&mut coming.bytes) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock && now < coming.until => return None,
            // Half of a text would be worse than none.
            Err(_) => {
                self.coming = None;
                return None;
            }
            Ok(_) => {}
        }
        let Coming { to, bytes, .. } = self.coming.take()?;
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
            // Nothing can be dropped here.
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

    pub(crate) fn source_told(&mut self, source: &WlDataSource, event: wl_data_source::Event) {
        let Some((_, text)) = self.own.as_ref().filter(|(own, _)| own == source) else { return };
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                let text = Arc::clone(text);
                // Whoever reads it may take its time.
                thread::spawn(move || File::from(fd).write_all(text.as_bytes()));
            }
            wl_data_source::Event::Cancelled => {
                source.destroy();
                self.own = None;
            }
            _ => {}
        }
    }

    fn drop_offer(&mut self, offer: &WlDataOffer) {
        self.offers.retain(|(known, _)| known != offer);
        offer.destroy();
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::os::fd::OwnedFd;
    use std::time::{Duration, Instant};

    use rustix::io::ioctl_fionbio;

    use super::{Clipboard, Coming, MOST};
    use crate::layer::LayerId;

    /// A text on its way, and the end where the other program writes it.
    fn coming(until: Instant) -> (Clipboard, io::PipeWriter) {
        let (pipe, end) = io::pipe().unwrap();
        ioctl_fionbio(&pipe, true).unwrap();
        let pipe = OwnedFd::from(pipe).into();
        let coming = Some(Coming { to: LayerId::default(), pipe, bytes: Vec::new(), until });
        (Clipboard { coming, ..Clipboard::default() }, end)
    }

    #[test]
    fn a_text_comes_in_parts() {
        let now = Instant::now();
        let (mut clipboard, mut end) = coming(now + Duration::from_secs(60));
        assert_eq!(clipboard.read(now), None);
        end.write_all("สวัส".as_bytes()).unwrap();
        assert_eq!((clipboard.read(now), clipboard.take()), (None, None), "there may be more");
        end.write_all("ดี".as_bytes()).unwrap();
        drop(end);
        assert_eq!(clipboard.read(now), Some(LayerId::default()));
        assert_eq!((clipboard.take().as_deref(), clipboard.take()), (Some("สวัสดี"), None));
        assert!(clipboard.pipe().is_none() && clipboard.due().is_none());
    }

    #[test]
    fn a_program_that_never_ends_its_text_is_left_alone() {
        let now = Instant::now();
        let (mut clipboard, mut end) = coming(now);
        end.write_all(b"half").unwrap();
        assert_eq!((clipboard.read(now), clipboard.take()), (None, None));
        assert!(clipboard.pipe().is_none());
        let (mut clipboard, mut end) = coming(now + Duration::from_secs(60));
        let writer = std::thread::spawn(move || while end.write_all(&[b'a'; 1 << 16]).is_ok() {});
        while clipboard.read(now).is_none() {}
        assert_eq!(clipboard.take().unwrap().len() as u64, MOST);
        writer.join().unwrap();
    }
}
