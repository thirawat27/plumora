//! The few words of `libpipewire-0.3` that a stream needs. It is looked for when somebody shares a screen, so that the
//! desktop also works on computers without it.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;

/// What only PipeWire looks into.
pub(super) type Thing = *mut c_void;

/// As in `pipewire/stream.h`, from its first version on.
#[repr(C)]
pub(super) struct Events {
    pub(super) version: u32,
    pub(super) destroy: Option<unsafe extern "C" fn(Thing)>,
    pub(super) state: Option<unsafe extern "C" fn(Thing, c_int, c_int, *const c_char)>,
    pub(super) control: Option<unsafe extern "C" fn(Thing, u32, *const c_void)>,
    pub(super) io: Option<unsafe extern "C" fn(Thing, u32, Thing, u32)>,
    pub(super) param: Option<unsafe extern "C" fn(Thing, u32, *const u32)>,
    pub(super) add: Option<unsafe extern "C" fn(Thing, *mut Buffer)>,
    pub(super) remove: Option<unsafe extern "C" fn(Thing, *mut Buffer)>,
    pub(super) process: Option<unsafe extern "C" fn(Thing)>,
    pub(super) drained: Option<unsafe extern "C" fn(Thing)>,
}

#[repr(C)]
pub(super) struct Buffer {
    pub(super) inside: *mut Inside,
    pub(super) own: Thing,
    size: u64,
}

/// As in `spa/buffer/buffer.h`.
#[repr(C)]
pub(super) struct Inside {
    pub(super) metas: u32,
    pub(super) datas: u32,
    pub(super) meta: *mut Meta,
    pub(super) data: *mut Data,
}

#[repr(C)]
pub(super) struct Meta {
    pub(super) kind: u32,
    pub(super) size: u32,
    pub(super) data: *mut Header,
}

#[repr(C)]
pub(super) struct Header {
    pub(super) flags: u32,
    pub(super) offset: u32,
    /// When it was taken, in billionths of a second.
    pub(super) time: i64,
    pub(super) later: i64,
    pub(super) number: u64,
}

#[repr(C)]
pub(super) struct Data {
    pub(super) kind: u32,
    pub(super) flags: u32,
    pub(super) file: i64,
    pub(super) from: u32,
    pub(super) most: u32,
    pub(super) memory: Thing,
    pub(super) chunk: *mut Chunk,
}

#[repr(C)]
pub(super) struct Chunk {
    pub(super) offset: u32,
    pub(super) size: u32,
    pub(super) row: i32,
    pub(super) flags: i32,
}

/// The place for a listener, of which only PipeWire knows the parts. It has six.
pub(super) type Hook = [*mut c_void; 8];

macro_rules! library {
    ($($name:ident = $symbol:literal: fn($($of:ty),*) $(-> $back:ty)?;)*) => {
        pub(super) struct Library { $(pub(super) $name: unsafe extern "C" fn($($of),*) $(-> $back)?,)* }

        impl Library {
            fn find(library: Thing) -> Result<Self, String> {
                // SAFETY: the library is loaded and stays so, and these are the types that its headers have for these
                // names, the same in all versions of 0.3 and 1.
                unsafe { Ok(Self { $($name: std::mem::transmute::<Thing, unsafe extern "C" fn($($of),*) $(-> $back)?>(
                        symbol(library, $symbol)?,
                    ),)* }) }
            }
        }
    };
}

library! {
    init = c"pw_init": fn(*mut c_int, *mut c_void);
    loop_new = c"pw_thread_loop_new": fn(*const c_char, *const c_void) -> Thing;
    loop_start = c"pw_thread_loop_start": fn(Thing) -> c_int;
    loop_stop = c"pw_thread_loop_stop": fn(Thing);
    loop_destroy = c"pw_thread_loop_destroy": fn(Thing);
    loop_lock = c"pw_thread_loop_lock": fn(Thing);
    loop_unlock = c"pw_thread_loop_unlock": fn(Thing);
    loop_inside = c"pw_thread_loop_get_loop": fn(Thing) -> Thing;
    context_new = c"pw_context_new": fn(Thing, Thing, usize) -> Thing;
    context_destroy = c"pw_context_destroy": fn(Thing);
    context_connect = c"pw_context_connect": fn(Thing, Thing, usize) -> Thing;
    properties = c"pw_properties_new_string": fn(*const c_char) -> Thing;
    stream_new = c"pw_stream_new": fn(Thing, *const c_char, Thing) -> Thing;
    stream_listen = c"pw_stream_add_listener": fn(Thing, *mut Hook, *const Events, Thing);
    stream_connect = c"pw_stream_connect": fn(Thing, c_int, u32, c_int, *const *const u64, u32) -> c_int;
    stream_update = c"pw_stream_update_params": fn(Thing, *const *const u64, u32) -> c_int;
    stream_number = c"pw_stream_get_node_id": fn(Thing) -> u32;
    stream_take = c"pw_stream_dequeue_buffer": fn(Thing) -> *mut Buffer;
    stream_give = c"pw_stream_queue_buffer": fn(Thing, *mut Buffer) -> c_int;
    stream_destroy = c"pw_stream_destroy": fn(Thing);
}

unsafe fn symbol(library: Thing, name: &CStr) -> Result<Thing, String> {
    // SAFETY: the caller has loaded the library, and the name ends with a zero.
    let place = unsafe { libc::dlsym(library, name.as_ptr()) };
    if place.is_null() { Err(format!("PipeWire has no {}", name.to_string_lossy())) } else { Ok(place) }
}

/// It stays loaded as long as the process.
pub(super) fn library() -> Result<&'static Library, String> {
    static ONE: OnceLock<Result<Library, String>> = OnceLock::new();
    let load = || {
        // SAFETY: the name ends with a zero, and nothing is called here but what libraries do as they are loaded.
        let found = unsafe { libc::dlopen(c"libpipewire-0.3.so.0".as_ptr(), libc::RTLD_NOW) };
        if found.is_null() {
            return Err("this computer has no PipeWire".to_string());
        }
        let library = Library::find(found)?;
        // SAFETY: it may be called without the words of the command line.
        unsafe { (library.init)(null_mut(), null_mut()) };
        Ok(library)
    };
    ONE.get_or_init(load).as_ref().map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use std::mem::{offset_of, size_of};

    use super::{Chunk, Data, Header, Inside, Meta};

    #[test]
    fn everything_lies_where_the_headers_say() {
        let pointer = size_of::<usize>();
        assert_eq!((size_of::<Chunk>(), size_of::<Header>()), (16, 32));
        assert_eq!((offset_of!(Data, file), offset_of!(Data, most), offset_of!(Data, memory)), (8, 20, 24));
        assert_eq!(size_of::<Data>(), 24 + 2 * pointer.max(4));
        assert_eq!((size_of::<Inside>(), size_of::<Meta>()), (8 + 2 * pointer, 8 + pointer));
    }
}
