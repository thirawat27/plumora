//! Where the pictures go: to a stream that others look at, or to whoever keeps them.

use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::FileExt;
use std::time::Duration;

use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_output::Transform;
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Dispatch, QueueHandle};

use super::feed::upright;
use super::stream::{Said, Stream};
use crate::captures::Memory;
use crate::error::Error;
use crate::shots::from;

/// A picture as the window manager gives it, for whoever keeps it.
#[derive(Debug)]
pub struct CastPicture<'a> {
    /// Row by row, without anything between the rows. Each pixel has four bytes.
    pub pixels: &'a [u8],
    pub size: (u32, u32),
    /// Whether blue is the first byte, and not red.
    pub blue_first: bool,
}

pub type Keeps = Box<dyn FnMut(CastPicture<'_>) + Send>;

pub(super) enum To {
    /// With this name, for people who look at the streams.
    Others(String),
    Keeper(Keeps),
}

pub(super) struct Sink {
    to: To,
    stream: Option<Stream>,
    /// Those of the stream, by their names.
    rooms: Vec<(usize, Memory)>,
    own: Option<Memory>,
    format: Format,
    /// Whether anybody looks.
    is_seen: bool,
    rate: u32,
    time: Option<Duration>,
    news: Vec<News>,
}

pub(super) enum News {
    Ready(u32),
    Failed(String),
}

/// Where the next picture is drawn.
pub(super) enum Given {
    /// Into the memory of the stream that has this name.
    Room(usize),
    Own,
}

impl Sink {
    /// `rate` is how many pictures there are in a second, at most.
    pub(super) fn new(to: To, rate: u32) -> Self {
        let is_seen = matches!(to, To::Keeper(_));
        let (stream, rooms, own, format) = (None, Vec::new(), None, Format::Xrgb8888);
        Self { to, stream, rooms, own, format, is_seen, rate: rate.max(1), time: None, news: Vec::new() }
    }

    pub(super) fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.stream.as_ref().map(|stream| stream.bell().as_fd())
    }

    pub(super) fn news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    pub(super) fn is_wanted(&self) -> bool {
        self.is_seen
    }

    pub(super) fn pause(&self) -> Duration {
        Duration::from_secs(1) / self.rate
    }

    pub(super) fn is_from(&mut self, time: Duration) {
        self.time = Some(time);
    }

    /// The window manager draws pictures of the first size, and people see them in the second. Says whether that is new.
    pub(super) fn fit<S>(
        &mut self,
        (size, seen): ((u32, u32), (u32, u32)),
        format: Format,
        shm: &WlShm,
        handle: &QueueHandle<S>,
    ) -> Result<bool, String>
    where
        S: Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
    {
        let is_new = self.own.as_ref().is_none_or(|own| own.size() != size || self.format != format);
        if is_new {
            self.own = Some(Memory::new(shm, size, format, handle).ok_or("there is no memory for a picture")?);
        }
        self.format = format;
        if let To::Others(title) = &self.to {
            match &mut self.stream {
                Some(stream) if is_new => stream.resize(seen, format),
                Some(_) => {}
                None => self.stream = Some(Stream::new(title, seen, format)?),
            }
        }
        Ok(is_new)
    }

    /// Takes what the stream tells. Says whether somebody begins to look.
    pub(super) fn hear<S>(&mut self, shm: &WlShm, handle: &QueueHandle<S>) -> Result<bool, Error>
    where
        S: Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
    {
        let Some(stream) = &self.stream else { return Ok(false) };
        let mut begins = false;
        for said in stream.said() {
            match said {
                Said::Ready => self.news.push(News::Ready(stream.number())),
                Said::Streams(is) => {
                    begins |= is && !self.is_seen;
                    self.is_seen = is;
                }
                Said::Failed(why) => self.news.push(News::Failed(why)),
                Said::Rate(rate) => self.rate = rate.max(1),
                Said::More(room) => {
                    let memory = Memory::of(room.file, shm, room.size, self.format, handle);
                    let memory = memory.ok_or_else(|| Error::Unable("the picture is too large".into()))?;
                    self.rooms.push((room.name, memory));
                }
                Said::Less(gone) => self.rooms.retain(|(name, _)| *name != gone),
            }
        }
        Ok(begins)
    }

    /// Where the window manager can draw the next one.
    pub(super) fn place(&mut self, size: (u32, u32), turn: Transform) -> Option<(&WlBuffer, Given)> {
        if turn != Transform::Normal || self.stream.is_none() {
            let own = self.own.as_ref().filter(|own| own.size() == size)?;
            return Some((own.buffer(), Given::Own));
        }
        let name = self.free(size)?;
        let (_, memory) = self.rooms.iter().find(|(known, _)| *known == name)?;
        Some((memory.buffer(), Given::Room(name)))
    }

    /// One of the stream that nobody uses.
    fn free(&mut self, size: (u32, u32)) -> Option<usize> {
        let stream = self.stream.as_mut()?;
        let name = stream.take()?;
        if self.rooms.iter().any(|(known, memory)| *known == name && memory.size() == size) {
            return Some(name);
        }
        stream.give(name, None);
        None
    }

    /// Nothing was drawn.
    pub(super) fn leave(&mut self, given: Given) {
        if let (Given::Room(name), Some(stream)) = (given, &mut self.stream) {
            stream.give(name, None);
        }
    }

    pub(super) fn give(&mut self, given: Given, size: (u32, u32), turn: Transform) {
        let time = self.time.take().or(Some(Duration::ZERO));
        let Given::Own = given else {
            if let (Given::Room(name), Some(stream)) = (given, &mut self.stream) {
                stream.give(name, time);
            }
            return;
        };
        let seen = upright(size, turn);
        let Some(pixels) = self.own.as_ref().and_then(|own| own.bytes().ok()) else { return };
        let pixels = if turn == Transform::Normal { pixels } else { turned(&pixels, size, turn) };
        match &mut self.to {
            To::Keeper(keeps) => {
                let blue_first = matches!(self.format, Format::Xrgb8888 | Format::Argb8888);
                keeps(CastPicture { pixels: &pixels, size: seen, blue_first });
            }
            To::Others(_) => {
                let Some(name) = self.free(seen) else { return };
                let room = self.rooms.iter().find(|(known, _)| *known == name);
                let is_written = room.is_some_and(|(_, memory)| memory.file().write_all_at(&pixels, 0).is_ok());
                if let Some(stream) = &mut self.stream {
                    stream.give(name, time.filter(|_| is_written));
                }
            }
        }
    }
}

/// As people see them, from how the rows of a screen lie that somebody has turned.
fn turned(pixels: &[u8], size: (u32, u32), turn: Transform) -> Vec<u8> {
    let old = pixels.as_chunks::<4>().0;
    let seen = upright(size, turn);
    let (wide, high) = (size.0 as usize, size.1 as usize);
    let mut all = Vec::with_capacity(pixels.len());
    for y in 0..seen.1 as usize {
        for x in 0..seen.0 as usize {
            let (x, y) = from((wide, high), turn, (x, y));
            all.extend(old[y * wide + x]);
        }
    }
    all
}
