//! Presses keys for other programs, and knows whether somebody writes in one of them.

use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::time::Instant;

use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_keyboard::{KeyState, KeymapFormat};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Dispatch, QueueHandle};

use crate::board::{Board, Stroke};
use crate::error::Error;
use crate::protocol::typing::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use crate::protocol::typing::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use crate::protocol::writing::zwp_input_method_manager_v2::ZwpInputMethodManagerV2;
use crate::protocol::writing::zwp_input_method_v2::{self, ZwpInputMethodV2};

#[derive(Debug, Default)]
pub(crate) struct Writer {
    keyboard: Option<(ZwpVirtualKeyboardV1, Instant)>,
    /// What is held for the last key.
    held: Option<(u32, u32)>,
    place: Option<ZwpInputMethodV2>,
    /// It counts only when the window manager has said all of it.
    is_writing: bool,
}

impl Writer {
    pub(crate) fn take<S>(
        &mut self,
        board: &Board,
        (list, seat): (&GlobalList, &WlSeat),
        handle: &QueueHandle<S>,
    ) -> Result<(), Error>
    where
        S: Dispatch<ZwpVirtualKeyboardManagerV1, ()> + Dispatch<ZwpVirtualKeyboardV1, ()> + 'static,
    {
        let unable = |error: &dyn ToString| Error::Unable(error.to_string());
        self.let_go();
        let all: ZwpVirtualKeyboardManagerV1 = list.bind(handle, 1..=1, ()).map_err(|error| unable(&error))?;
        let mut file = File::from(memfd_create("plumora-keys", MemfdFlags::CLOEXEC).map_err(|error| unable(&error))?);
        file.write_all(board.text.as_bytes()).and_then(|()| file.write_all(&[0])).map_err(|error| unable(&error))?;
        let size = u32::try_from(board.text.len() + 1).map_err(|error| unable(&error))?;
        let keyboard = all.create_virtual_keyboard(seat, handle, ());
        keyboard.keymap(KeymapFormat::XkbV1.into(), file.as_fd(), size);
        self.keyboard = Some((keyboard, Instant::now()));
        Ok(())
    }

    /// Nobody presses keys any more.
    pub(crate) fn let_go(&mut self) {
        if let Some((keyboard, _)) = self.keyboard.take() {
            keyboard.destroy();
        }
        self.held = None;
    }

    pub(crate) fn press(&mut self, stroke: Stroke, down: bool) {
        let Some((keyboard, began)) = &self.keyboard else { return };
        let mut hold = |held: u32, layout: u32| {
            if self.held.replace((held, layout)) != Some((held, layout)) {
                keyboard.modifiers(held, 0, 0, layout);
            }
        };
        let now = u32::try_from(began.elapsed().as_millis()).unwrap_or(u32::MAX);
        if down {
            hold(stroke.held, stroke.layout);
        }
        let state = if down { KeyState::Pressed } else { KeyState::Released };
        keyboard.key(now, stroke.key, state.into());
        if !down {
            hold(0, stroke.layout);
        }
    }

    /// Whether somebody writes now, as soon as an event has said all of it.
    pub(crate) fn told(&mut self, event: &zwp_input_method_v2::Event) -> Option<bool> {
        match event {
            zwp_input_method_v2::Event::Activate => self.is_writing = true,
            zwp_input_method_v2::Event::Deactivate => self.is_writing = false,
            zwp_input_method_v2::Event::Done => return Some(self.is_writing),
            zwp_input_method_v2::Event::Unavailable => {
                if let Some(place) = self.place.take() {
                    place.destroy();
                }
            }
            _ => {}
        }
        None
    }

    /// From now on [`Event::Writes`](crate::Event::Writes) comes. Only one program can know it: an input method that is there keeps it.
    pub(crate) fn follow<S>(&mut self, is: bool, (list, seat): (&GlobalList, &WlSeat), handle: &QueueHandle<S>)
    where
        S: Dispatch<ZwpInputMethodManagerV2, ()> + Dispatch<ZwpInputMethodV2, ()> + 'static,
    {
        if !is {
            if let Some(place) = self.place.take() {
                place.destroy();
            }
            self.is_writing = false;
        } else if self.place.is_none() {
            let all: Option<ZwpInputMethodManagerV2> = list.bind(handle, 1..=1, ()).ok();
            self.place = all.map(|all| all.get_input_method(seat, handle, ()));
        }
    }
}
