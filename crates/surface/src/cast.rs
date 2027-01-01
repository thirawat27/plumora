//! Moving pictures of a screen or a window, for other programs or to keep them. A thread of their own takes them, so that
//! the program can ask something meanwhile.

mod feed;
mod library;
mod pod;
mod sink;
mod stream;

use std::os::fd::{AsFd, OwnedFd};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};

use rustix::event::{EventfdFlags, eventfd};
use wayland_client::Connection;
use wayland_client::globals::GlobalList;
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1;

use self::feed::{Feed, Happened};
pub use self::sink::{CastPicture, Keeps};
use self::sink::{News, Sink, To};
use crate::error::Error;
use crate::screens::ScreenId;
use crate::windows::WindowId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CastOf {
    Screen(ScreenId),
    Window(WindowId),
}

/// Where the pictures go.
pub enum CastTo {
    /// Every program that is told its number can look at it in PipeWire.
    Others { title: String },
    /// Not more than so many in a second, and only those that are new.
    Keeper { rate: u32, keeps: Keeps },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CastSaid {
    /// Others find it in PipeWire with this number.
    Ready(u32),
    /// The pictures have this size from now on.
    Size((u32, u32)),
    /// What was shown has gone, such as a window that was closed. It can show something else.
    Gone,
    Failed(String),
}

/// It ends when it is dropped.
#[derive(Debug)]
pub struct Cast {
    orders: Sender<ExtImageCaptureSourceV1>,
    bell: Arc<OwnedFd>,
    thread: Option<JoinHandle<()>>,
}

impl Cast {
    /// `tell` hears what becomes of it, from another thread.
    pub(crate) fn begin(
        connection: &Connection,
        list: &GlobalList,
        source: ExtImageCaptureSourceV1,
        with_pointer: bool,
        to: CastTo,
        tell: impl Fn(CastSaid) + Send + 'static,
    ) -> Result<Self, Error> {
        let sink = match to {
            // The stream says how many somebody wants.
            CastTo::Others { title } => Sink::new(To::Others(title), 30),
            CastTo::Keeper { rate, keeps } => Sink::new(To::Keeper(keeps), rate),
        };
        let mut feed = Feed::new(connection, list, source, with_pointer, sink)?;
        let bell = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK).map_err(std::io::Error::from)?;
        let (bell, (orders, wanted)) = (Arc::new(bell), channel());
        let rings = Arc::clone(&bell);
        let run = move || {
            loop {
                let happened = match feed.wait(rings.as_fd()) {
                    Ok(happened) => happened,
                    Err(error) => return tell(CastSaid::Failed(error.to_string())),
                };
                for one in happened {
                    match one {
                        Happened::Moved => {}
                        Happened::Size(size) => tell(CastSaid::Size(size)),
                        Happened::Gone => tell(CastSaid::Gone),
                        Happened::Failed(why) => return tell(CastSaid::Failed(why)),
                    }
                }
                for news in feed.sink().news() {
                    match news {
                        News::Ready(number) => tell(CastSaid::Ready(number)),
                        News::Failed(why) => return tell(CastSaid::Failed(why)),
                    }
                }
                let _ = rustix::io::read(&*rings, &mut [0; 8]);
                loop {
                    match wanted.try_recv() {
                        Ok(source) => feed.show(source),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                    }
                }
            }
        };
        Ok(Self { orders, bell, thread: Some(thread::spawn(run)) })
    }

    /// Shows something else, and whoever looks does not have to do anything.
    pub(crate) fn show(&self, source: ExtImageCaptureSourceV1) {
        // If it has ended, it has said so.
        let _ = self.orders.send(source);
        self.ring();
    }

    fn ring(&self) {
        let _ = rustix::io::write(&*self.bell, &1u64.to_ne_bytes());
    }
}

impl Drop for Cast {
    fn drop(&mut self) {
        // Nobody can give an order any more, and it ends when it sees that.
        self.orders = channel().0;
        self.ring();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
