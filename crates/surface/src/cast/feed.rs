//! Pictures of a screen or a window, one after the other, for as long as somebody wants them. They come from a thread of
//! their own, so that a window can ask something meanwhile.

use std::os::fd::{AsFd, BorrowedFd};
use std::time::{Duration, Instant};

use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_output::Transform;
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1 as Source;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{
    self as frame, ExtImageCopyCaptureFrameV1 as Frame,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::{
    ExtImageCopyCaptureManagerV1 as Copies, Options,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{
    self as session, ExtImageCopyCaptureSessionV1 as Session,
};

use super::sink::{Given, Sink};
use crate::captures::Order;
use crate::error::Error;
use crate::waiting::wait;

pub(super) struct Feed {
    connection: Connection,
    queue: EventQueue<Inside>,
    inside: Inside,
}

struct Inside {
    shm: WlShm,
    copies: Copies,
    options: Options,
    source: Option<Source>,
    session: Option<Session>,
    /// As the window manager has told it last.
    size: (u32, u32),
    format: Option<Format>,
    /// How the screen is turned.
    turn: Transform,
    frame: Option<(Frame, Given)>,
    sink: Sink,
    /// When the next picture may be taken.
    next: Instant,
    events: Vec<Happened>,
}

pub(super) enum Happened {
    /// Something that only counts here.
    Moved,
    Size((u32, u32)),
    Gone,
    Failed(String),
}

impl Feed {
    pub(super) fn new(
        connection: &Connection,
        list: &GlobalList,
        source: Source,
        with_pointer: bool,
        sink: Sink,
    ) -> Result<Self, Error> {
        let queue = connection.new_event_queue::<Inside>();
        let handle = queue.handle();
        let unable = |error: wayland_client::globals::BindError| Error::Unable(format!("no pictures: {error}"));
        let inside = Inside {
            shm: list.bind(&handle, 1..=1, ()).map_err(unable)?,
            copies: list.bind(&handle, 1..=1, ()).map_err(unable)?,
            options: if with_pointer { Options::PaintCursors } else { Options::empty() },
            source: None,
            session: None,
            size: (0, 0),
            format: None,
            turn: Transform::Normal,
            frame: None,
            sink,
            next: Instant::now(),
            events: Vec::new(),
        };
        let mut feed = Self { connection: connection.clone(), queue, inside };
        feed.show(source);
        Ok(feed)
    }

    /// From now on the pictures are of this.
    pub(super) fn show(&mut self, source: Source) {
        let handle = self.queue.handle();
        if let Some(old) = self.inside.source.replace(source) {
            old.destroy();
        }
        self.inside.turn = Transform::Normal;
        self.inside.begin(&handle);
    }

    pub(super) fn sink(&mut self) -> &mut Sink {
        &mut self.inside.sink
    }

    /// Until something happens, or this file has something to read.
    pub(super) fn wait(&mut self, file: BorrowedFd<'_>) -> Result<Vec<Happened>, Error> {
        let handle = self.queue.handle();
        let until = self.inside.take(&handle);
        let bell = self.inside.sink.bell().and_then(|bell| bell.try_clone_to_owned().ok());
        let files: Vec<_> = [file].into_iter().chain(bell.as_ref().map(AsFd::as_fd)).collect();
        let inside = &mut self.inside;
        let events = wait(&self.connection, &mut self.queue, inside, |inside| &mut inside.events, until, &files)?;
        // Whoever has just begun to look sees nothing until something changes, unless everything begins anew.
        if self.inside.sink.hear(&self.inside.shm, &handle)? {
            self.inside.begin(&handle);
        }
        Ok(events)
    }
}

impl Inside {
    fn begin(&mut self, handle: &QueueHandle<Self>) {
        self.end();
        if let Some(source) = &self.source {
            self.session = Some(self.copies.create_session(source, self.options, handle, ()));
        }
    }

    fn end(&mut self) {
        if let Some((frame, given)) = self.frame.take() {
            frame.destroy();
            self.sink.leave(given);
        }
        if let Some(session) = self.session.take() {
            session.destroy();
        }
        self.format = None;
    }

    /// Asks for the next picture, if somebody wants one and there is a place for it. Says when to try again.
    fn take(&mut self, handle: &QueueHandle<Self>) -> Option<Instant> {
        let (Some(session), Some(_), None) = (&self.session, self.format, &self.frame) else { return None };
        if !self.sink.is_wanted() {
            return None;
        }
        let now = Instant::now();
        if now < self.next {
            return Some(self.next);
        }
        let Some((buffer, given)) = self.sink.place(self.size, self.turn) else {
            return Some(now + self.sink.pause());
        };
        let frame = session.create_frame(handle, ());
        frame.attach_buffer(buffer);
        frame.damage_buffer(0, 0, self.size.0.cast_signed(), self.size.1.cast_signed());
        frame.capture();
        self.frame = Some((frame, given));
        self.next = now + self.sink.pause();
        None
    }
}

/// As people see it.
pub(super) fn upright(size: (u32, u32), turn: Transform) -> (u32, u32) {
    match turn {
        Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270 => (size.1, size.0),
        _ => size,
    }
}

impl Dispatch<Session, ()> for Inside {
    fn event(
        inside: &mut Self,
        session: &Session,
        event: session::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if inside.session.as_ref() != Some(session) {
            return;
        }
        match event {
            session::Event::BufferSize { width, height } => (inside.size, inside.format) = ((width, height), None),
            session::Event::ShmFormat { format: WEnum::Value(format) }
                if inside.format.is_none() && Order::of(format).is_some() =>
            {
                inside.format = Some(format);
            }
            session::Event::Done => {
                let Some(format) = inside.format else {
                    return inside.events.push(Happened::Failed("the pictures have unknown colors".into()));
                };
                // One that is under way would have the size from before.
                if let Some((frame, given)) = inside.frame.take() {
                    frame.destroy();
                    inside.sink.leave(given);
                }
                let (size, seen) = (inside.size, upright(inside.size, inside.turn));
                let happened = match inside.sink.fit((size, seen), format, &inside.shm, handle) {
                    Ok(true) => Happened::Size(seen),
                    Ok(false) => Happened::Moved,
                    Err(why) => Happened::Failed(why),
                };
                inside.events.push(happened);
            }
            session::Event::Stopped => {
                inside.end();
                inside.events.push(Happened::Gone);
            }
            _ => {}
        }
    }
}

impl Dispatch<Frame, ()> for Inside {
    fn event(
        inside: &mut Self,
        frame: &Frame,
        event: frame::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if inside.frame.as_ref().is_none_or(|(known, _)| known != frame) {
            return;
        }
        match event {
            frame::Event::Transform { transform: WEnum::Value(turn) } if turn != inside.turn => {
                // Everything has other sides from now on.
                inside.turn = turn;
                inside.begin(handle);
            }
            frame::Event::PresentationTime { tv_sec_hi, tv_sec_lo, tv_nsec } => {
                let seconds = u64::from(tv_sec_hi) << 32 | u64::from(tv_sec_lo);
                inside.sink.is_from(Duration::new(seconds, tv_nsec));
            }
            frame::Event::Ready => {
                if let Some((frame, given)) = inside.frame.take() {
                    frame.destroy();
                    inside.sink.give(given, inside.size, inside.turn);
                }
                inside.events.push(Happened::Moved);
            }
            frame::Event::Failed { .. } => {
                if let Some((frame, given)) = inside.frame.take() {
                    frame.destroy();
                    inside.sink.leave(given);
                }
                inside.events.push(Happened::Moved);
            }
            _ => {}
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.inside.end();
        if let Some(source) = self.inside.source.take() {
            source.destroy();
        }
        // The window manager hears of it at the latest when the program ends.
        let _ = self.connection.flush();
    }
}

delegate_noop!(Inside: Source);
delegate_noop!(Inside: Copies);
delegate_noop!(Inside: ignore WlShm);
delegate_noop!(Inside: WlShmPool);
delegate_noop!(Inside: ignore WlBuffer);
