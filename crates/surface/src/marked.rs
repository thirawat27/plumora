//! What somebody has marked in a program now, without copying it.

use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::{self, ExtDataControlDeviceV1};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_offer_v1::{self, ExtDataControlOfferV1};

use crate::coming::{Coming, Reading};
use crate::contents::TEXTS;
use crate::error::Error;
use crate::waiting::wait;

/// A program that takes longer does not answer.
const LONGEST: Duration = Duration::from_millis(400);

#[derive(Default)]
struct Heard {
    offers: Vec<(ExtDataControlOfferV1, Vec<String>)>,
    marked: Option<ExtDataControlOfferV1>,
    /// Nothing is ever put in here: only the pipe has news.
    events: Vec<()>,
}

/// Up to so many bytes of it. Nothing if nothing is marked, if that is no text, or if it is longer.
pub fn marked(most: u64) -> Result<Option<String>, Error> {
    let connection = Connection::connect_to_env()?;
    let (list, mut queue) = registry_queue_init::<Heard>(&connection)?;
    let unable = |error: wayland_client::globals::BindError| Error::Unable(error.to_string());
    let handle = queue.handle();
    let manager: ExtDataControlManagerV1 = list.bind(&handle, 1..=1, ()).map_err(unable)?;
    let seat: WlSeat = list.bind(&handle, 1..=1, ()).map_err(unable)?;
    let _device = manager.get_data_device(&seat, &handle, ());
    let mut heard = Heard::default();
    queue.roundtrip(&mut heard)?;
    let Some(offer) = heard.marked.take() else { return Ok(None) };
    let ways = heard.offers.iter().find(|(known, _)| *known == offer).map_or(&[][..], |(_, ways)| ways);
    let Some(way) = TEXTS.into_iter().find(|text| ways.iter().any(|way| way == text)) else { return Ok(None) };
    let failed = |error: std::io::Error| Error::Unable(error.to_string());
    let (mut coming, end) = Coming::new(most + 1).map_err(failed)?;
    offer.receive(way.into(), end.as_fd());
    connection.flush()?;
    drop(end);
    let until = Instant::now() + LONGEST;
    loop {
        match coming.read(Instant::now()) {
            Reading::Done(bytes) if bytes.len() as u64 <= most => return Ok(String::from_utf8(bytes).ok()),
            Reading::Waiting if Instant::now() < until => {}
            _ => return Ok(None),
        }
        let pipe = coming.pipe().try_clone_to_owned().map_err(failed)?;
        wait(&connection, &mut queue, &mut heard, |heard| &mut heard.events, Some(until), &[pipe.as_fd()])?;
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
            ext_data_control_device_v1::Event::DataOffer { id } => heard.offers.push((id, Vec::new())),
            ext_data_control_device_v1::Event::PrimarySelection { id } => heard.marked = id,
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
            && let Some((_, ways)) = heard.offers.iter_mut().find(|(known, _)| known == offer)
        {
            ways.push(mime_type);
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
