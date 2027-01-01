//! A stream of pictures that other programs get from PipeWire. It gives its memory to the window manager, which draws
//! right into it.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int};
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::ptr::{null, null_mut};
use std::slice;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rustix::event::{EventfdFlags, eventfd};
use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use wayland_client::protocol::wl_shm::Format;

use super::library::{Buffer, Events, Hook, Library, Thing, library};
use super::pod::{self, Pod};

/// It gives pictures when there are some, and not when somebody asks.
const DRIVES: c_int = 1 << 3;
/// The memory comes from here.
const GIVES_MEMORY: c_int = 1 << 8;
const OUTPUT: c_int = 1;
const ANYBODY: u32 = u32::MAX;
/// What `state` can say.
const FAILED: c_int = -1;
const WAITS: c_int = 2;
const STREAMS: c_int = 3;
/// Memory of a file, which somebody else may read.
const MEMORY: u32 = 2;
const READABLE: u32 = 1 | 1 << 3;
const MOST_RATE: u32 = 60;

/// What the thread of PipeWire tells.
pub(super) enum Said {
    /// Others can find it with [`Stream::number`] from now on.
    Ready,
    /// Whether anybody looks.
    Streams(bool),
    Failed(String),
    /// Not more pictures than this in a second.
    Rate(u32),
    /// Memory for pictures of this size.
    More(Room),
    Less(usize),
}

pub(super) struct Room {
    /// What PipeWire calls it.
    pub(super) name: usize,
    pub(super) file: File,
    pub(super) size: (u32, u32),
}

/// What the calls of PipeWire get. It stays where it is.
struct Ears {
    library: &'static Library,
    stream: Thing,
    say: Sender<Said>,
    bell: OwnedFd,
    size: (u32, u32),
    is_ready: bool,
}

pub(super) struct Stream {
    library: &'static Library,
    lane: Thing,
    context: Thing,
    stream: Thing,
    ears: *mut Ears,
    hook: *mut Hook,
    hears: Receiver<Said>,
    bell: OwnedFd,
    count: u64,
}

// SAFETY: every call of it happens while its loop is locked, and then it does not matter from which thread it comes.
unsafe impl Send for Stream {}

static EVENTS: Events = Events {
    version: 0,
    destroy: None,
    state: Some(on_state),
    control: None,
    io: None,
    param: Some(on_param),
    add: Some(on_add),
    remove: Some(on_remove),
    process: None,
    drained: None,
};

/// Its calls may only happen while it is locked.
struct Locked<'a>(&'a Library, Thing);

impl<'a> Locked<'a> {
    fn new(library: &'a Library, lane: Thing) -> Self {
        // SAFETY: the loop lives longer than this.
        unsafe { (library.loop_lock)(lane) };
        Self(library, lane)
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // SAFETY: as in `new`, on the same thread.
        unsafe { (self.0.loop_unlock)(self.1) };
    }
}

impl Stream {
    pub(super) fn new(title: &str, size: (u32, u32), format: Format) -> Result<Self, String> {
        let library = library()?;
        let offer = pod::offer(size, format, MOST_RATE).ok_or("the pictures have unknown colors")?;
        let (say, hears) = channel();
        let bell = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK).map_err(|error| error.to_string())?;
        let rings = bell.try_clone().map_err(|error| error.to_string())?;
        // SAFETY: every word ends with a zero, and every thing is looked at before the next call uses it. What has been
        // made already goes with `all` when something fails.
        unsafe {
            let lane = (library.loop_new)(c"plumora-cast".as_ptr(), null());
            if lane.is_null() {
                return Err("PipeWire has no loop".into());
            }
            let ears = Ears { library, stream: null_mut(), say, bell: rings, size, is_ready: false };
            let mut all = Self {
                library,
                lane,
                context: (library.context_new)((library.loop_inside)(lane), null_mut(), 0),
                stream: null_mut(),
                ears: Box::into_raw(Box::new(ears)),
                hook: Box::into_raw(Box::new([null_mut(); 8])),
                hears,
                bell,
                count: 0,
            };
            if all.context.is_null() || (library.loop_start)(lane) < 0 {
                return Err("PipeWire does not begin".into());
            }
            let locked = Locked::new(library, lane);
            let core = (library.context_connect)(all.context, null_mut(), 0);
            if core.is_null() {
                return Err("PipeWire does not run".into());
            }
            let about = c"{ media.class = Video/Source, media.category = Capture, media.role = Screen }";
            let title = CString::new(title.replace('\0', " ")).unwrap_or_default();
            all.stream = (library.stream_new)(core, title.as_ptr(), (library.properties)(about.as_ptr()));
            if all.stream.is_null() {
                return Err("PipeWire has no stream".into());
            }
            (*all.ears).stream = all.stream;
            (library.stream_listen)(all.stream, all.hook, &raw const EVENTS, all.ears.cast());
            let params = [offer.place()];
            let flags = DRIVES | GIVES_MEMORY;
            let done = (library.stream_connect)(all.stream, OUTPUT, ANYBODY, flags, params.as_ptr(), 1);
            drop(locked);
            if done < 0 { Err("PipeWire does not take the stream".into()) } else { Ok(all) }
        }
    }

    /// Rings when [`said`](Self::said) has something.
    pub(super) fn bell(&self) -> &OwnedFd {
        &self.bell
    }

    pub(super) fn said(&self) -> Vec<Said> {
        let _ = rustix::io::read(&self.bell, &mut [0; 8]);
        self.hears.try_iter().collect()
    }

    /// By which others find it.
    pub(super) fn number(&self) -> u32 {
        let _locked = Locked::new(self.library, self.lane);
        // SAFETY: the stream lives as long as this.
        unsafe { (self.library.stream_number)(self.stream) }
    }

    /// The pictures have another size from now on. All that was there goes, and new memory comes.
    pub(super) fn resize(&mut self, size: (u32, u32), format: Format) {
        let Some(offer) = pod::offer(size, format, MOST_RATE) else { return };
        let _locked = Locked::new(self.library, self.lane);
        // SAFETY: nobody else looks at the ears while the loop is locked, and the offer is copied in the call.
        unsafe {
            (*self.ears).size = size;
            (self.library.stream_update)(self.stream, [offer.place()].as_ptr(), 1);
        }
    }

    /// Free memory for the next picture. Nothing if whoever looks still has all of it.
    pub(super) fn take(&mut self) -> Option<usize> {
        let _locked = Locked::new(self.library, self.lane);
        // SAFETY: the stream lives as long as this.
        let buffer = unsafe { (self.library.stream_take)(self.stream) };
        (!buffer.is_null()).then_some(buffer as usize)
    }

    /// The picture that was drawn into it, or nothing new if there is none. `name` comes from [`take`](Self::take), and
    /// has to be there: [`Said::Less`] tells when it is not.
    pub(super) fn give(&mut self, name: usize, time: Option<Duration>) {
        let _locked = Locked::new(self.library, self.lane);
        let buffer = name as *mut Buffer;
        // It may have gone while nobody had heard it yet.
        if self.hears_of_end(name) {
            return;
        }
        // SAFETY: nothing goes away while the loop is locked, and it was there before. The parts of it are as PipeWire
        // has told them.
        unsafe {
            let inside = &*(*buffer).inside;
            let data = &*inside.data;
            let size = (*self.ears).size;
            let chunk = &mut *data.chunk;
            chunk.offset = 0;
            chunk.row = (size.0 * 4).cast_signed();
            chunk.size = if time.is_some() { size.0 * 4 * size.1 } else { 0 };
            chunk.flags = i32::from(time.is_none());
            for meta in slice::from_raw_parts(inside.meta, inside.metas as usize) {
                if meta.kind == pod::HEADER && meta.size >= pod::HEADER_SIZE && !meta.data.is_null() {
                    let header = &mut *meta.data;
                    (header.flags, header.offset, header.later) = (0, 0, 0);
                    header.time = time.map_or(-1, |time| i64::try_from(time.as_nanos()).unwrap_or(-1));
                    self.count += 1;
                    header.number = self.count;
                }
            }
            (self.library.stream_give)(self.stream, buffer);
        }
    }

    /// What is heard here is heard again by [`said`](Self::said).
    fn hears_of_end(&self, name: usize) -> bool {
        let waiting: Vec<Said> = self.hears.try_iter().collect();
        let has_gone = waiting.iter().any(|said| matches!(said, Said::Less(gone) if *gone == name));
        // SAFETY: the loop is locked, so nobody else looks at the ears.
        let ears = unsafe { &*self.ears };
        waiting.into_iter().for_each(|said| ears.tell(said));
        has_gone
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: the loop stops before anything goes that it uses, and nothing is used after it.
        unsafe {
            (self.library.loop_stop)(self.lane);
            if !self.stream.is_null() {
                (self.library.stream_destroy)(self.stream);
            }
            if !self.context.is_null() {
                (self.library.context_destroy)(self.context);
            }
            (self.library.loop_destroy)(self.lane);
            drop(Box::from_raw(self.ears));
            drop(Box::from_raw(self.hook));
        }
    }
}

impl Ears {
    fn tell(&self, said: Said) {
        // Without anybody who hears it, it ends soon.
        let _ = self.say.send(said);
        let _ = rustix::io::write(&self.bell, &1u64.to_ne_bytes());
    }

    fn update(&self, all: &[Pod]) {
        let places: Vec<*const u64> = all.iter().map(Pod::place).collect();
        // SAFETY: it is called from the loop itself, and the words are copied in the call.
        unsafe { (self.library.stream_update)(self.stream, places.as_ptr(), places.len() as u32) };
    }

    /// Memory that PipeWire and the window manager both see.
    fn room(&self) -> std::io::Result<File> {
        let file = memfd_create("plumora-cast", MemfdFlags::CLOEXEC)?;
        ftruncate(&file, u64::from(self.size.0) * 4 * u64::from(self.size.1))?;
        Ok(file.into())
    }
}

/// The ears of a stream, for as long as one call.
///
/// # Safety
/// `data` is what `stream_listen` got.
unsafe fn ears<'a>(data: Thing) -> &'a mut Ears {
    // SAFETY: the calls come one after the other from the loop, and everybody else locks it.
    unsafe { &mut *data.cast::<Ears>() }
}

unsafe extern "C" fn on_state(data: Thing, _: c_int, now: c_int, why: *const c_char) {
    // SAFETY: as PipeWire calls it, with a text or nothing.
    let (ears, why) = unsafe {
        let why = (!why.is_null()).then(|| CStr::from_ptr(why).to_string_lossy().into_owned());
        (ears(data), why)
    };
    match now {
        FAILED => ears.tell(Said::Failed(why.unwrap_or_else(|| "the stream has ended".into()))),
        WAITS | STREAMS => {
            if !std::mem::replace(&mut ears.is_ready, true) {
                ears.tell(Said::Ready);
            }
            ears.tell(Said::Streams(now == STREAMS));
        }
        _ => {}
    }
}

unsafe extern "C" fn on_param(data: Thing, about: u32, param: *const u32) {
    if about != pod::THE_FORMAT || param.is_null() {
        return;
    }
    // SAFETY: the first word of every parameter is how many bytes follow after the first eight.
    let (ears, all) = unsafe { (ears(data), slice::from_raw_parts(param.add(2), *param as usize / 4)) };
    let Some((size, rate)) = pod::agreed(all) else { return };
    ears.size = size;
    ears.tell(Said::Rate(rate.unwrap_or(MOST_RATE).min(MOST_RATE)));
    ears.update(&[pod::buffers(size), pod::header()]);
}

unsafe extern "C" fn on_add(data: Thing, buffer: *mut Buffer) {
    // SAFETY: as PipeWire calls it, with one part of data, as it was told.
    let (ears, part) = unsafe { (ears(data), &mut *(*(*buffer).inside).data) };
    let room = ears.room().and_then(|file| Ok((file.try_clone()?, file)));
    match room {
        Ok((file, kept)) if pod::takes_memory(part.kind) => {
            part.kind = MEMORY;
            part.flags = READABLE;
            part.file = i64::from(file.as_raw_fd());
            part.from = 0;
            part.most = ears.size.0 * 4 * ears.size.1;
            part.memory = null_mut();
            // SAFETY: nobody else uses this word, and `on_remove` takes it back.
            unsafe { (*buffer).own = Box::into_raw(Box::new(file)).cast() };
            ears.tell(Said::More(Room { name: buffer as usize, file: kept, size: ears.size }));
        }
        Ok(_) => ears.tell(Said::Failed("whoever looks takes no memory".into())),
        Err(error) => ears.tell(Said::Failed(error.to_string())),
    }
}

unsafe extern "C" fn on_remove(data: Thing, buffer: *mut Buffer) {
    // SAFETY: as PipeWire calls it. What lies there comes from `on_add`, and is taken only once.
    unsafe {
        let file = std::mem::replace(&mut (*buffer).own, null_mut());
        if !file.is_null() {
            drop(Box::from_raw(file.cast::<File>()));
        }
        ears(data).tell(Said::Less(buffer as usize));
    }
}
