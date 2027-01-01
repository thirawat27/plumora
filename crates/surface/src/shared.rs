//! What is copied, for somebody far away: what there is, all of it in every way, and what comes from there. It needs a
//! connection of its own.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rustix::pipe::{PipeFlags, pipe_with};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::{self, ExtDataControlDeviceV1};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_offer_v1::{self, ExtDataControlOfferV1};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_source_v1::{self, ExtDataControlSourceV1};

use crate::copies::SECRET;
use crate::error::Error;
use crate::waiting::wait;

/// Says that something comes from far away.
const FAR: &str = "application/x-plumora-far";

#[derive(Debug)]
pub enum Shares {
    /// There is something else now, which can be had in these ways. Without any there is nothing, or a secret.
    Changed { ways: Vec<String>, is_far: bool },
    /// Somebody here pastes what comes from far away, and it goes in there.
    Wanted { way: String, to: OwnedFd },
}

/// Asks for it and gives it, from any thread.
#[derive(Clone)]
pub struct Shared {
    connection: Connection,
    handle: QueueHandle<Heard>,
    manager: ExtDataControlManagerV1,
    device: ExtDataControlDeviceV1,
    /// What can be pasted now.
    chosen: Arc<Mutex<Option<Offer>>>,
}

/// Tells what happens.
pub struct Sharing {
    connection: Connection,
    queue: EventQueue<Heard>,
    heard: Heard,
}

struct Offer {
    of: ExtDataControlOfferV1,
    ways: Vec<String>,
}

struct Heard {
    /// Those of which nothing else is known yet.
    offers: Vec<Offer>,
    chosen: Arc<Mutex<Option<Offer>>>,
    events: Vec<Shares>,
    has_ended: bool,
}

fn locked(chosen: &Mutex<Option<Offer>>) -> MutexGuard<'_, Option<Offer>> {
    chosen.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    pub fn new() -> Result<(Self, Sharing), Error> {
        let connection = Connection::connect_to_env()?;
        let (list, queue) = registry_queue_init(&connection)?;
        let unable = |error: wayland_client::globals::BindError| Error::Unable(error.to_string());
        let handle = queue.handle();
        let manager: ExtDataControlManagerV1 = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let seat: WlSeat = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let device = manager.get_data_device(&seat, &handle, ());
        let chosen = Arc::default();
        let heard = Heard { offers: Vec::new(), chosen: Arc::clone(&chosen), events: Vec::new(), has_ended: false };
        let sharing = Sharing { connection: connection.clone(), queue, heard };
        Ok((Self { connection, handle, manager, device, chosen }, sharing))
    }

    /// From now on this is what gets pasted here, and it comes from far away in one of these ways.
    pub fn give(&self, ways: &[String]) -> Result<(), Error> {
        let source = self.manager.create_data_source(&self.handle, ());
        ways.iter().map(String::as_str).chain([FAR]).for_each(|way| source.offer(way.into()));
        self.device.set_selection(Some(&source));
        Ok(self.connection.flush()?)
    }

    /// What can be pasted now comes out of it.
    pub fn read(&self, way: &str) -> Result<OwnedFd, Error> {
        let (from, to) = pipe_with(PipeFlags::CLOEXEC).map_err(io::Error::from)?;
        let chosen = locked(&self.chosen);
        let offer = chosen.as_ref().filter(|offer| offer.ways.iter().any(|it| it == way));
        offer.ok_or_else(|| Error::Unable("nothing like this is copied".into()))?.of.receive(way.into(), to.as_fd());
        drop(chosen);
        self.connection.flush()?;
        Ok(from)
    }
}

impl Sharing {
    /// Waits until something happens, or until the file has something to read.
    pub fn wait(&mut self, file: BorrowedFd<'_>) -> Result<Vec<Shares>, Error> {
        let events =
            wait(&self.connection, &mut self.queue, &mut self.heard, |heard| &mut heard.events, None, &[file])?;
        if self.heard.has_ended {
            return Err(Error::Unable("the window manager gives nothing that is copied any more".into()));
        }
        Ok(events)
    }
}

/// What somebody far away may know of it, and whether it comes from there.
fn told(ways: &[String]) -> (Vec<String>, bool) {
    if ways.iter().any(|way| way == SECRET) {
        return (Vec::new(), false);
    }
    let is_far = ways.iter().any(|way| way == FAR);
    (ways.iter().filter(|way| *way != FAR).cloned().collect(), is_far)
}

impl Heard {
    fn choose(&mut self, offer: Option<&ExtDataControlOfferV1>) {
        let mut next = None;
        // Whatever was offered before is over.
        for known in self.offers.drain(..) {
            if Some(&known.of) == offer {
                next = Some(known);
            } else {
                known.of.destroy();
            }
        }
        let (ways, is_far) = next.as_ref().map(|offer| told(&offer.ways)).unwrap_or_default();
        if let Some(next) = &mut next {
            // What nobody may know cannot be read either.
            next.ways.clone_from(&ways);
        }
        if let Some(old) = std::mem::replace(&mut *locked(&self.chosen), next) {
            old.of.destroy();
        }
        self.events.push(Shares::Changed { ways, is_far });
    }
}

impl Dispatch<ExtDataControlDeviceV1, ()> for Heard {
    fn event(
        heard: &mut Self,
        _: &ExtDataControlDeviceV1,
        event: ext_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_device_v1::Event::DataOffer { id } => {
                heard.offers.push(Offer { of: id, ways: Vec::new() });
            }
            ext_data_control_device_v1::Event::Selection { id } => heard.choose(id.as_ref()),
            // What is only marked is not copied.
            ext_data_control_device_v1::Event::PrimarySelection { id: Some(offer) } => {
                heard.offers.retain(|known| known.of != offer);
                offer.destroy();
            }
            ext_data_control_device_v1::Event::Finished => heard.has_ended = true,
            _ => {}
        }
    }

    event_created_child!(Heard, ExtDataControlDeviceV1, [
        ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, ())
    ]);
}

impl Dispatch<ExtDataControlOfferV1, ()> for Heard {
    fn event(
        heard: &mut Self,
        offer: &ExtDataControlOfferV1,
        event: ext_data_control_offer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_data_control_offer_v1::Event::Offer { mime_type } = event
            && let Some(known) = heard.offers.iter_mut().find(|known| known.of == *offer)
        {
            known.ways.push(mime_type);
        }
    }
}

impl Dispatch<ExtDataControlSourceV1, ()> for Heard {
    fn event(
        heard: &mut Self,
        source: &ExtDataControlSourceV1,
        event: ext_data_control_source_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_source_v1::Event::Send { fd, mime_type } if mime_type != FAR => {
                heard.events.push(Shares::Wanted { way: mime_type, to: fd });
            }
            ext_data_control_source_v1::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Heard {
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

delegate_noop!(Heard: ignore WlSeat);
delegate_noop!(Heard: ExtDataControlManagerV1);

#[cfg(test)]
mod tests {
    use super::{FAR, SECRET, told};

    #[test]
    fn a_secret_does_not_go_far_away() {
        let of = |ways: &[&str]| told(&ways.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(of(&["text/plain", SECRET]), (Vec::new(), false));
        assert_eq!(of(&["text/plain"]), (vec!["text/plain".into()], false));
        assert_eq!(of(&["text/html", FAR]), (vec!["text/html".into()], true));
    }
}
