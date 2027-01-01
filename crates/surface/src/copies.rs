//! Everything that people copy in all programs, for a history of it. It needs a connection of its own.

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::{self, ExtDataControlDeviceV1};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_offer_v1::{self, ExtDataControlOfferV1};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_source_v1::{self, ExtDataControlSourceV1};

use crate::coming::{Coming, Reading};
use crate::contents::TEXTS;
use crate::error::Error;
use crate::waiting::wait;

const PICTURE: &str = "image/png";
/// Programs that keep passwords say so with it, and Firefox does for the fields of passwords.
pub(crate) const SECRET: &str = "x-kde-passwordManagerHint";
/// Says that something comes from here.
const OURS: &str = "application/x-plumora-kept";
/// More is not kept: a text of so many bytes, and a picture.
const LONGEST: u64 = 1 << 20;
const LARGEST: u64 = 16 << 20;
/// How long nobody reads any more before somebody else has it all.
const QUIET: Duration = Duration::from_millis(400);

/// What somebody has copied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Text(Arc<str>),
    /// As PNG.
    Picture(Arc<[u8]>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happened {
    Copied(Copied),
    /// Something that nobody else may know, such as a password. It has not been read.
    Secret,
    /// Something else, or too much of it. It has not been read either.
    Other,
    /// Nothing can be pasted any more, such as when the program from which it was has ended.
    Gone,
}

pub struct Copies {
    connection: Connection,
    queue: EventQueue<Heard>,
    manager: ExtDataControlManagerV1,
    device: ExtDataControlDeviceV1,
    heard: Heard,
}

#[derive(Default)]
struct Heard {
    /// With each, the names of all the ways in which it can be had.
    offers: Vec<(ExtDataControlOfferV1, Vec<String>)>,
    coming: Option<(Kind, Coming)>,
    own: Option<(ExtDataControlSourceV1, Copied)>,
    /// Nothing for something that comes from now on: then there is one more pipe to wait for.
    events: Vec<Option<Happened>>,
    has_ended: bool,
    /// Only gives something away, and does not look at what others copy.
    is_giver: bool,
    /// How many read what is from here now, and how many ever did.
    reading: Arc<AtomicU32>,
    read: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text(&'static str),
    Picture,
}

/// What to do with something of which these ways are known.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Read(Kind),
    Say(Happened),
    /// It was put there from here.
    Nothing,
}

fn plan(ways: &[String]) -> Plan {
    let has = |way: &str| ways.iter().any(|it| it == way);
    if has(OURS) {
        Plan::Nothing
    } else if has(SECRET) {
        Plan::Say(Happened::Secret)
    } else if let Some(text) = TEXTS.into_iter().find(|text| has(text)) {
        Plan::Read(Kind::Text(text))
    } else if has(PICTURE) {
        Plan::Read(Kind::Picture)
    } else {
        Plan::Say(Happened::Other)
    }
}

fn made(kind: Kind, bytes: Vec<u8>) -> Happened {
    let most = if kind == Kind::Picture { LARGEST } else { LONGEST };
    if bytes.len() as u64 > most {
        return Happened::Other;
    }
    match kind {
        Kind::Picture if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Happened::Copied(Copied::Picture(bytes.into())),
        Kind::Picture => Happened::Other,
        Kind::Text(_) if bytes.is_empty() => Happened::Other,
        Kind::Text(_) => Happened::Copied(Copied::Text(String::from_utf8_lossy(&bytes).into())),
    }
}

impl Copies {
    pub fn new() -> Result<Self, Error> {
        let connection = Connection::connect_to_env()?;
        let (list, queue) = registry_queue_init(&connection)?;
        let unable = |error: wayland_client::globals::BindError| Error::Unable(error.to_string());
        let handle = queue.handle();
        let manager: ExtDataControlManagerV1 = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let seat: WlSeat = list.bind(&handle, 1..=1, ()).map_err(unable)?;
        let device = manager.get_data_device(&seat, &handle, ());
        Ok(Self { connection, queue, manager, device, heard: Heard::default() })
    }

    /// Waits until something happens, or until the file has something to read.
    pub fn wait(&mut self, file: BorrowedFd<'_>) -> Result<Vec<Happened>, Error> {
        let coming = self.heard.coming.as_ref().map(|(_, coming)| coming);
        let until = coming.map(Coming::due);
        let pipe = coming.and_then(|coming| coming.pipe().try_clone_to_owned().ok());
        let files: Vec<_> = [file].into_iter().chain(pipe.as_ref().map(AsFd::as_fd)).collect();
        let events =
            wait(&self.connection, &mut self.queue, &mut self.heard, |heard| &mut heard.events, until, &files)?;
        if self.heard.has_ended {
            return Err(Error::Unable("the window manager gives nothing that is copied any more".into()));
        }
        Ok(events.into_iter().flatten().chain(self.heard.read()).collect())
    }

    /// The same as if somebody had copied this in a window, for a program that has none any more. [`hold`](Self::hold) has
    /// to follow.
    pub fn give(copied: Copied) -> Result<Self, Error> {
        let mut copies = Self::new()?;
        copies.heard.is_giver = true;
        copies.set(copied, &[])?;
        copies.queue.roundtrip(&mut copies.heard)?;
        Ok(copies)
    }

    /// Stays until something else is copied. If somebody `keeps` what is copied, it is enough that it has been read.
    pub fn hold(mut self, keeps: bool) -> Result<(), Error> {
        while self.heard.own.is_some() && !self.heard.has_ended {
            let is_read = self.heard.read > 0 && self.heard.reading.load(Ordering::Acquire) == 0;
            let before = self.heard.read;
            let until = keeps.then(|| Instant::now() + QUIET);
            wait(&self.connection, &mut self.queue, &mut self.heard, |heard| &mut heard.events, until, &[])?;
            if keeps && is_read && before == self.heard.read {
                break;
            }
        }
        Ok(())
    }

    /// From now on this is what gets pasted.
    pub fn put(&mut self, copied: Copied) -> Result<(), Error> {
        self.set(copied, &[OURS])
    }

    fn set(&mut self, copied: Copied, marks: &[&str]) -> Result<(), Error> {
        let source = self.manager.create_data_source(&self.queue.handle(), ());
        let ways: &[&str] = if matches!(copied, Copied::Text(_)) { &TEXTS } else { &[PICTURE] };
        ways.iter().chain(marks).for_each(|way| source.offer((*way).into()));
        self.device.set_selection(Some(&source));
        if let Some((old, _)) = self.heard.own.replace((source, copied)) {
            old.destroy();
        }
        self.connection.flush()?;
        Ok(())
    }

    /// From now on nothing gets pasted.
    pub fn clear(&mut self) -> Result<(), Error> {
        self.device.set_selection(None);
        if let Some((old, _)) = self.heard.own.take() {
            old.destroy();
        }
        self.connection.flush()?;
        Ok(())
    }
}

impl Heard {
    fn read(&mut self) -> Option<Happened> {
        let (kind, coming) = self.coming.as_mut()?;
        let (kind, read) = (*kind, coming.read(Instant::now()));
        if read == Reading::Waiting {
            return None;
        }
        self.coming = None;
        Some(match read {
            Reading::Done(bytes) => made(kind, bytes),
            _ => Happened::Other,
        })
    }

    fn chosen(&mut self, offer: Option<ExtDataControlOfferV1>) {
        self.coming = None;
        if self.is_giver {
            return self.offers.drain(..).for_each(|(offer, _)| offer.destroy());
        }
        let Some(offer) = offer else {
            // It is also empty for a moment while what is ours takes its place.
            if self.own.is_none() {
                self.events.push(Some(Happened::Gone));
            }
            return;
        };
        let ways = self.offers.iter().find(|(known, _)| *known == offer).map(|(_, ways)| plan(ways));
        match ways {
            Some(Plan::Read(kind)) => {
                let (way, most) = match kind {
                    Kind::Text(way) => (way, LONGEST),
                    Kind::Picture => (PICTURE, LARGEST),
                };
                // One more than is taken, to see that it is too much.
                if let Ok((coming, end)) = Coming::new(most + 1) {
                    offer.receive(way.into(), end.as_fd());
                    self.coming = Some((kind, coming));
                    self.events.push(None);
                }
            }
            Some(Plan::Say(happened)) => self.events.push(Some(happened)),
            Some(Plan::Nothing) | None => {}
        }
        // Whatever was offered before is over.
        self.offers.retain(|(known, _)| {
            let is_this = *known == offer;
            if !is_this {
                known.destroy();
            }
            is_this
        });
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
            ext_data_control_device_v1::Event::Selection { id } => heard.chosen(id),
            // What is only marked is not copied.
            ext_data_control_device_v1::Event::PrimarySelection { id: Some(offer) } => {
                heard.offers.retain(|(known, _)| *known != offer);
                offer.destroy();
            }
            ext_data_control_device_v1::Event::Finished => {
                heard.has_ended = true;
                heard.events.push(Some(Happened::Gone));
            }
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

impl Dispatch<ExtDataControlSourceV1, ()> for Heard {
    fn event(
        heard: &mut Self,
        source: &ExtDataControlSourceV1,
        event: ext_data_control_source_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some((_, copied)) = heard.own.as_ref().filter(|(own, _)| own == source) else { return };
        match event {
            ext_data_control_source_v1::Event::Send { fd, mime_type } => {
                let (copied, reading) = (copied.clone(), Arc::clone(&heard.reading));
                reading.fetch_add(1, Ordering::AcqRel);
                heard.read += 1;
                // Whoever reads it may take its time.
                thread::spawn(move || {
                    // One that stops before the end has what it wants.
                    let _ = match copied {
                        _ if mime_type == OURS => Ok(()),
                        Copied::Text(text) => File::from(fd).write_all(text.as_bytes()),
                        Copied::Picture(bytes) => File::from(fd).write_all(&bytes),
                    };
                    reading.fetch_sub(1, Ordering::AcqRel);
                });
            }
            ext_data_control_source_v1::Event::Cancelled => {
                source.destroy();
                heard.own = None;
                heard.events.push(None);
            }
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
    use super::{Copied, Happened, Kind, LARGEST, LONGEST, OURS, Plan, SECRET, made, plan};

    fn of(ways: &[&str]) -> Plan {
        plan(&ways.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn a_password_is_not_even_read() {
        assert_eq!(of(&["text/plain", SECRET, "UTF8_STRING"]), Plan::Say(Happened::Secret));
        assert_eq!(of(&["text/plain", OURS]), Plan::Nothing);
        assert_eq!(of(&["text/uri-list"]), Plan::Say(Happened::Other));
        assert_eq!(of(&["TEXT", "text/html", "UTF8_STRING", "image/png"]), Plan::Read(Kind::Text("UTF8_STRING")));
        assert_eq!(of(&["text/html", "image/bmp", "image/png"]), Plan::Read(Kind::Picture));
    }

    #[test]
    fn too_much_and_nonsense_are_not_kept() {
        let text = |long: u64| made(Kind::Text("TEXT"), vec![b'a'; long as usize]);
        assert!(matches!(text(LONGEST), Happened::Copied(Copied::Text(_))));
        assert_eq!((text(LONGEST + 1), text(0)), (Happened::Other, Happened::Other));
        let mut picture = b"\x89PNG\r\n\x1a\nand so on".to_vec();
        assert!(matches!(made(Kind::Picture, picture.clone()), Happened::Copied(Copied::Picture(_))));
        picture.resize(LARGEST as usize + 1, 0);
        assert_eq!(made(Kind::Picture, picture), Happened::Other);
        assert_eq!(made(Kind::Picture, b"<html>".to_vec()), Happened::Other);
    }
}
